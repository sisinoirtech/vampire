
/* ---- Medir ----
 *
 * `vampire profile` y `vampire memory` compilan el programa con esto. Al cerrar deja lo
 * que midió en el archivo que dice VAMPIRE_MEASURE. */

/* La función de Vampire donde está una dirección, o NULL si es de otra parte. */
static const char *vp_own_function(uintptr_t at) {
#ifdef _WIN32
    /* Aquí no se sabe dónde termina cada una; se toma la anterior más cercana. */
    return vp_function_at(at);
#else
    Dl_info i;
    if (!dladdr((void *)at, &i) || !i.dli_sname) return NULL;
    const char *n = i.dli_sname;
    if (*n == '_') n++; /* macOS agrega un guion */
    return strncmp(n, "impl$", 5) ? NULL : n + 5;
#endif
}

static FILE *vp_measure_file(void) {
    const VpPath *path = vp_getenv(VP_PATH("VAMPIRE_MEASURE"));
    return path ? vp_fopen(path, VP_PATH("wb")) : NULL;
}

#ifdef VP_PROFILE
/* Mil veces por segundo anota qué se está ejecutando: cada foto es una fila de
 * direcciones, de adentro hacia afuera, terminada en 0. */
enum { VP_SHOTS = 6 << 20 };
static uintptr_t vp_shots[VP_SHOTS];
static volatile size_t vp_shot_count;

static void vp_shoot(uintptr_t pc, void **frame, void *low) {
    size_t n = vp_shot_count;
    if (n + 130 > VP_SHOTS) return;
    vp_shots[n++] = pc;
    for (int i = 0; i < 126; i++) {
        /* El código en C de otros puede no guardar esta cadena: se corta ahí. */
        if ((void *)frame < low || (void *)frame >= vp_stack_top || (uintptr_t)frame % sizeof(void *)) break;
        vp_shots[n++] = (uintptr_t)frame[1];
        void **next = frame[0];
        if (next <= frame) break;
        frame = next;
    }
    vp_shots[n++] = 0, vp_shot_count = n;
}

#ifdef _WIN32
static HANDLE vp_measured;
static DWORD WINAPI vp_sampler(void *unused) {
    (void)unused;
    for (;;) {
        Sleep(1);
        CONTEXT c;
        c.ContextFlags = CONTEXT_CONTROL | CONTEXT_INTEGER;
        if (SuspendThread(vp_measured) == (DWORD)-1) return 0;
#ifdef __x86_64__
        if (GetThreadContext(vp_measured, &c)) vp_shoot(c.Rip, (void **)c.Rbp, (void *)c.Rsp);
#endif
        ResumeThread(vp_measured);
    }
}
static void vp_sample_start(void) {
    DuplicateHandle(GetCurrentProcess(), GetCurrentThread(), GetCurrentProcess(), &vp_measured, 0, FALSE, DUPLICATE_SAME_ACCESS);
    CloseHandle(CreateThread(NULL, 0, vp_sampler, NULL, 0, NULL));
}
static void vp_sample_stop(void) {}
#else
#include <sys/time.h>
#include <ucontext.h>
static pthread_t vp_measured;
static void vp_on_sample(int sig, siginfo_t *info, void *context) {
    (void)sig, (void)info;
    /* Lo que hacen las tareas en otros hilos no se mira. */
    if (!pthread_equal(pthread_self(), vp_measured)) return;
    ucontext_t *u = context;
#if defined(__linux__) && defined(__x86_64__)
    vp_shoot((uintptr_t)u->uc_mcontext.gregs[REG_RIP], (void **)u->uc_mcontext.gregs[REG_RBP], (void *)u->uc_mcontext.gregs[REG_RSP]);
#elif defined(__linux__) && defined(__aarch64__)
    vp_shoot(u->uc_mcontext.pc, (void **)u->uc_mcontext.regs[29], (void *)u->uc_mcontext.sp);
#elif defined(__APPLE__) && defined(__aarch64__)
    vp_shoot(u->uc_mcontext->__ss.__pc, (void **)u->uc_mcontext->__ss.__fp, (void *)u->uc_mcontext->__ss.__sp);
#elif defined(__APPLE__)
    vp_shoot(u->uc_mcontext->__ss.__rip, (void **)u->uc_mcontext->__ss.__rbp, (void *)u->uc_mcontext->__ss.__rsp);
#else
    (void)u;
#endif
}
static void vp_sample_every(int micros) {
    struct itimerval t = {{0, micros}, {0, micros}};
    setitimer(ITIMER_PROF, &t, NULL);
}
static void vp_sample_start(void) {
    vp_measured = pthread_self();
    struct sigaction a;
    memset(&a, 0, sizeof a);
    a.sa_sigaction = vp_on_sample, a.sa_flags = SA_RESTART | SA_SIGINFO | SA_ONSTACK;
    sigaction(SIGPROF, &a, NULL);
    vp_sample_every(1000);
}
static void vp_sample_stop(void) { vp_sample_every(0); }
#endif

/* Cada foto en una línea: la función de más adentro primero. `.nombre` es algo que
 * no está escrito en Vampire. */
static void vp_measure_end(void) {
    vp_sample_stop();
    FILE *f = vp_measure_file();
    if (!f) return;
    fprintf(f, "=%.3f\n", (double)clock() / CLOCKS_PER_SEC);
    bool first = true;
    for (size_t i = 0; i < vp_shot_count; i++) {
        uintptr_t at = vp_shots[i];
        if (!at) {
            fputc('\n', f), first = true;
            continue;
        }
        /* La dirección de vuelta es la de después de la llamada. */
        const char *own = vp_own_function(first ? at : at - 1);
        if (own) fprintf(f, "%s ", own);
#ifndef _WIN32
        else if (first) {
            Dl_info d;
            if (!dladdr((void *)at, &d)) memset(&d, 0, sizeof d);
            const char *file = d.dli_fname ? strrchr(d.dli_fname, '/') : NULL;
            fprintf(f, ".%s ", d.dli_sname ? d.dli_sname : file ? file + 1 : "?");
        }
#endif
        first = false;
    }
    fclose(f);
}
#endif

#ifdef VP_MEMORY
/* Cada trozo lleva adelante cuánto mide y qué función lo pidió. */
typedef struct { const char *name; int64_t now, pieces, total, asked, peak; } VpSite;
typedef struct { size_t bytes; VpSite *site; uint64_t mark, unused; } VpHead;
enum { VP_SITES = 4096, VP_MARK = 0x7661 };
static VpSite vp_sites[VP_SITES];
static int vp_site_count;
static struct { uintptr_t at; VpSite *site; } vp_seen[1 << 14];
static int64_t vp_now, vp_peak, vp_peak_seen;
static int vp_mem_lock;

static VpSite *vp_site_named(const char *name) {
    for (int i = 0; i < vp_site_count; i++) if (!strcmp(vp_sites[i].name, name)) return &vp_sites[i];
    if (vp_site_count == VP_SITES) return &vp_sites[0];
    vp_sites[vp_site_count].name = name;
    return &vp_sites[vp_site_count++];
}
__attribute__((noinline)) static VpSite *vp_site(void) {
    void **frame = __builtin_frame_address(0);
    for (int i = 0; i < 40 && (vp_in_task || (void *)frame < vp_stack_top); i++) {
        uintptr_t at = (uintptr_t)frame[1];
        size_t k = (at >> 1 ^ at >> 15) & ((1 << 14) - 1);
        if (vp_seen[k].at != at) {
            const char *name = vp_own_function(at - 1);
            vp_seen[k].at = at, vp_seen[k].site = name ? vp_site_named(name) : NULL;
        }
        if (vp_seen[k].site) return vp_seen[k].site;
        void **next = frame[0];
        if (next <= frame || (uintptr_t)next % sizeof(void *)) break;
        frame = next;
    }
    return vp_site_named("");
}
static void vp_count(VpSite *s, int64_t bytes, int pieces) {
    s->now += bytes, s->pieces += pieces, vp_now += bytes;
    if (bytes > 0) s->total += bytes, s->asked++;
    if (vp_now <= vp_peak) return;
    vp_peak = vp_now;
    /* Copiar todo en cada pequeño aumento sería lentísimo. */
    if (vp_peak < vp_peak_seen + vp_peak_seen / 64) return;
    vp_peak_seen = vp_peak;
    for (int i = 0; i < vp_site_count; i++) vp_sites[i].peak = vp_sites[i].now;
}
#define VP_LOCK() while (__atomic_exchange_n(&vp_mem_lock, 1, __ATOMIC_ACQUIRE)) {}
#define VP_UNLOCK() __atomic_store_n(&vp_mem_lock, 0, __ATOMIC_RELEASE)

__attribute__((noinline)) void *vp_mem_get(size_t bytes) {
    VpHead *h = malloc(bytes + sizeof *h);
    if (!h) vp_no_memory();
    VP_LOCK();
    h->bytes = bytes, h->site = vp_site(), h->mark = VP_MARK;
    vp_count(h->site, (int64_t)bytes, 1);
    VP_UNLOCK();
    return h + 1;
}
__attribute__((noinline)) void vp_mem_give(void *p) {
    if (!p) return;
    VpHead *h = (VpHead *)p - 1;
    VP_LOCK();
    vp_count(h->site, -(int64_t)h->bytes, -1);
    VP_UNLOCK();
    h->mark = 0, free(h);
}
__attribute__((noinline)) void *vp_mem_resize(void *p, size_t bytes) {
    if (!p) return vp_mem_get(bytes);
    VpHead *h = (VpHead *)p - 1;
    int64_t more = (int64_t)bytes - (int64_t)h->bytes;
    h = realloc(h, bytes + sizeof *h);
    if (!h) vp_no_memory();
    VP_LOCK();
    h->bytes = bytes, vp_count(h->site, more, 0);
    VP_UNLOCK();
    return h + 1;
}
static void vp_sample_start(void) {}
/* Primero el máximo; después, por función: lo que tiene, en cuántos trozos, lo que
 * pidió en total, en cuántas veces, y lo que tenía en el peor momento. */
static void vp_measure_end(void) {
    FILE *f = vp_measure_file();
    if (!f) return;
    fprintf(f, "%lld %lld\n", (long long)vp_peak, (long long)vp_now);
    for (int i = 0; i < vp_site_count; i++) {
        VpSite *s = &vp_sites[i];
        fprintf(f, "%lld %lld %lld %lld %lld %s\n", (long long)s->now, (long long)s->pieces, (long long)s->total, (long long)s->asked, (long long)s->peak, s->name);
    }
    fclose(f);
}
#endif

static void vp_measure_start(void) {
    atexit(vp_measure_end);
    vp_sample_start();
}
