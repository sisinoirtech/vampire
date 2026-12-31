
/* ---- Cambios con el programa abierto ----
 *
 * `vampire live` deja aquí las funciones nuevas, compiladas como biblioteca.
 * Un hilo mira si hay una, y el programa la toma la próxima vez que un `while`
 * da una vuelta. Las funciones que están a medio ejecutar no se pueden
 * reemplazar: en ese caso se avisa, y `vampire live` abre el programa otra vez. */

typedef void VpCode(void);
typedef struct { const char *name; VpCode *code; VpCode **slot; } VpEntry;
extern VpEntry vp_table[];

volatile int vp_live_ready;
static VpEntry **vp_tables;
static int vp_table_count;

#ifdef _WIN32
typedef wchar_t VpPath;
#define VP_PATH(s) L##s
#define vp_getenv _wgetenv
#define vp_fopen _wfopen
#define vp_rename _wrename
#define vp_remove _wremove
#define vp_exists(p) (_waccess(p, 0) == 0)
#define vp_path(out, dir, name) _snwprintf(out, 1000, L"%ls/" L##name, dir)
#else
#include <dlfcn.h>
#include <pthread.h>
typedef char VpPath;
#define VP_PATH(s) s
#define vp_getenv getenv
#define vp_fopen fopen
#define vp_rename rename
#define vp_remove remove
#define vp_exists(p) (access(p, F_OK) == 0)
#define vp_path(out, dir, name) snprintf(out, 1000, "%s/" name, dir)
#endif

/* Las líneas van aparte del código, para no compilar de nuevo cuando solo se
 * mueven. Cada renglón del archivo dice `@parte:lugar archivo:línea`. */
const char *vp_where(const char *at) {
    static char line[4096];
    const VpPath *path = vp_getenv(VP_PATH("VAMPIRE_LINES"));
    FILE *f = *at == '@' && path ? vp_fopen(path, VP_PATH("rb")) : NULL;
    if (!f) return at;
    size_t n = strlen(at);
    while (fgets(line, sizeof line, f)) {
        if (strncmp(line, at, n) || line[n] != ' ') continue;
        line[strcspn(line, "\n")] = 0;
        at = line + n + 1;
        break;
    }
    fclose(f);
    return at;
}

static VpPath vp_live_file[3][1024]; /* aviso, respuesta y respuesta a medias */

#ifdef _WIN32
static DWORD WINAPI vp_live_watch(void *unused) {
#else
static void *vp_live_watch(void *unused) {
#endif
    (void)unused;
    for (;;) {
        if (!vp_live_ready && vp_exists(vp_live_file[0])) vp_live_ready = 1;
        vp_time_wait(0.002);
    }
    return 0;
}

static void vp_live_start(void) {
    const VpPath *dir = vp_getenv(VP_PATH("VAMPIRE_LIVE"));
    if (!dir) return;
    vp_path(vp_live_file[0], dir, "cambio");
    vp_path(vp_live_file[1], dir, "respuesta");
    vp_path(vp_live_file[2], dir, "respuesta.tmp");
#ifdef _WIN32
    CloseHandle(CreateThread(NULL, 0, vp_live_watch, NULL, 0, NULL));
#else
    pthread_t thread;
    if (pthread_create(&thread, NULL, vp_live_watch, NULL) == 0) pthread_detach(thread);
#endif
}

/* La función que contiene una dirección del código. */
static const char *vp_function_at(uintptr_t address) {
    const char *name = NULL;
    uintptr_t best = 0;
    for (int i = -1; i < vp_table_count; i++)
        for (VpEntry *e = i < 0 ? vp_table : vp_tables[i]; e->name; e++) {
            uintptr_t start = (uintptr_t)e->code;
            if (start < address && start > best) best = start, name = e->name;
        }
    return name;
}

static bool vp_has(VpEntry *entries, const char *name) {
    for (VpEntry *e = entries; name && e->name; e++)
        if (strcmp(e->name, name) == 0) return true;
    return false;
}

/* Si alguna de estas funciones está a medio ejecutar. */
__attribute__((noinline)) static bool vp_running(VpEntry *entries) {
#ifdef _WIN32
    void *calls[62];
    int n = CaptureStackBackTrace(0, 62, calls, NULL);
    for (int i = 0; i < n; i++) {
        const char *name = vp_function_at((uintptr_t)calls[i]);
        if (name && strcmp(name, "main") == 0) break;
        if (vp_has(entries, name)) return true;
    }
    return false;
#elif defined(__x86_64__) || defined(__aarch64__)
    /* Cada llamada guarda dónde está la anterior y a dónde vuelve. */
    void **frame = __builtin_frame_address(0);
    while ((void *)frame < vp_stack_top) {
        const char *name = vp_function_at((uintptr_t)frame[1]);
        if (name && strcmp(name, "main") == 0) break;
        if (vp_has(entries, name)) return true;
        void **next = frame[0];
        if (next <= frame || (uintptr_t)next % sizeof(void *)) break;
        frame = next;
    }
    return false;
#else
    return true;
#endif
}

static const char *vp_live_change(void) {
    char name[4096];
    FILE *f = vp_fopen(vp_live_file[0], VP_PATH("rb"));
    if (!f) return "no se pudo leer el cambio";
    size_t n = fread(name, 1, sizeof name - 1, f);
    fclose(f);
    name[n] = 0;
#ifdef _WIN32
    wchar_t wide[4096];
    MultiByteToWideChar(CP_UTF8, 0, name, -1, wide, 4096);
    HMODULE library = LoadLibraryW(wide);
    VpEntry *entries = library ? (VpEntry *)(void *)GetProcAddress(library, "vp_patch") : NULL;
    static char why[64];
    snprintf(why, sizeof why, "Windows no abrió la biblioteca (%lu)", GetLastError());
#else
    void *library = dlopen(name, RTLD_NOW | RTLD_GLOBAL);
    VpEntry *entries = library ? dlsym(library, "vp_patch") : NULL;
    const char *why = entries ? NULL : dlerror();
#endif
    if (!entries) return why;
    if (vp_running(entries)) return "en uso";
    vp_tables = realloc(vp_tables, (size_t)(vp_table_count + 1) * sizeof *vp_tables);
    if (!vp_tables) vp_no_memory();
    vp_tables[vp_table_count++] = entries;
    for (VpEntry *e = entries; e->name; e++) *e->slot = e->code;
    return "listo";
}

void vp_live_apply(void) {
    /* Los cambios los recibe el programa principal. */
    if (vp_in_task) return;
    const char *answer = vp_live_change();
    vp_remove(vp_live_file[0]);
    FILE *f = vp_fopen(vp_live_file[2], VP_PATH("wb"));
    if (f) {
        fputs(answer, f);
        fclose(f);
        vp_rename(vp_live_file[2], vp_live_file[1]);
    }
    vp_live_ready = 0;
}
