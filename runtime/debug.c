
/* ---- Depurar ----
 *
 * `vampire debug` compila el programa con una pregunta antes de cada instrucción:
 * ¿hay que parar aquí? La conversación va por archivos en la carpeta VAMPIRE_DEBUG:
 * aquí se lee `orden` y se escribe `parada`. */

typedef struct VdFrame {
    struct VdFrame *up;
    const char *name, *file;
    int line, depth;
} VdFrame;
static VP_LOCAL VdFrame *vd_top;

typedef struct { char file[1024]; int line; } VdPoint;
static VdPoint *vd_points;
static int vd_point_count;
/* Los renglones con alguna parada, para descartar rápido. */
static uint8_t vd_lines[8192];
enum { VD_RUN, VD_STEP, VD_NEXT, VD_OUT, VD_PAUSE };
static int vd_mode = VD_PAUSE, vd_depth;
static volatile int vd_news;
static char vd_dir[1024];

static VdFrame *vd_enter(VdFrame *f, const char *name, const char *file, int line) {
    f->up = vd_top, f->name = name, f->file = file, f->line = line, f->depth = vd_top ? vd_top->depth + 1 : 1;
    return vd_top = f;
}
static void vd_leave(VdFrame **f) { vd_top = (*f)->up; }

/* Lee la orden: las paradas y qué hacer. `false` si no hay ninguna. */
static bool vd_order(void) {
    char path[1100], line[1200];
    snprintf(path, sizeof path, "%s/orden", vd_dir);
    FILE *f = fopen(path, "rb");
    if (!f) return false;
    bool act = false;
    vd_point_count = 0, memset(vd_lines, 0, sizeof vd_lines);
    while (fgets(line, sizeof line, f)) {
        line[strcspn(line, "\n")] = 0;
        char *n = strrchr(line, ':');
        if (line[0] == 'b' && n) {
            vd_points = realloc(vd_points, (size_t)(vd_point_count + 1) * sizeof *vd_points);
            if (!vd_points) vp_no_memory();
            *n = 0;
            VdPoint *p = &vd_points[vd_point_count++];
            snprintf(p->file, sizeof p->file, "%s", line + 2), p->line = atoi(n + 1);
            vd_lines[(p->line & 65535) / 8] |= (uint8_t)(1 << (p->line & 7));
        } else {
            static const char *const names[] = {"run", "step", "next", "out", "pause"};
            for (int i = 0; i < 5; i++) if (!strcmp(line, names[i])) vd_mode = i, act = true;
            if (!strcmp(line, "quit")) _exit(0);
            if (!strcmp(line, "same")) act = true;
        }
    }
    fclose(f);
    remove(path);
    vd_depth = vd_top ? vd_top->depth : 0;
    return act;
}
static void vd_wait(void) { while (!vd_order()) vp_time_wait(0.003); }

#ifdef _WIN32
static DWORD WINAPI vd_watch(void *unused) {
#else
#include <pthread.h>
static void *vd_watch(void *unused) {
#endif
    (void)unused;
    char path[1100];
    snprintf(path, sizeof path, "%s/orden", vd_dir);
    for (;;) {
        if (!vd_news) {
#ifdef _WIN32
            if (_access(path, 0) == 0) vd_news = 1;
#else
            if (access(path, F_OK) == 0) vd_news = 1;
#endif
        }
        vp_time_wait(0.02);
    }
    return 0;
}

/* Si hay que parar antes de esta instrucción. */
static bool vd_here(int line) {
    /* Las tareas siguen de largo. */
    if (vp_in_task) return false;
    vd_top->line = line;
    if (vd_news) {
        int before = vd_mode;
        if (!vd_order()) vd_mode = before;
        vd_news = 0;
    }
    if (vd_mode == VD_PAUSE || vd_mode == VD_STEP) return true;
    if (vd_mode == VD_NEXT && vd_top->depth <= vd_depth) return true;
    if (vd_mode == VD_OUT && vd_top->depth < vd_depth) return true;
    if (!(vd_lines[(line & 65535) / 8] >> (line & 7) & 1)) return false;
    for (int i = 0; i < vd_point_count; i++) if (vd_points[i].line == line && !strcmp(vd_points[i].file, vd_top->file)) return true;
    return false;
}

/* Cuenta dónde quedó y espera. `vars` trae una variable por renglón. */
static void vd_stop(const char *why, const char *vars) {
    char path[1100], ready[1100];
    vp_flush();
    snprintf(path, sizeof path, "%s/parada.tmp", vd_dir), snprintf(ready, sizeof ready, "%s/parada", vd_dir);
    FILE *f = fopen(path, "wb");
    if (!f) return;
    fprintf(f, "%s\n", why);
    int n = 0;
    for (VdFrame *t = vd_top; t && n < 200; t = t->up, n++) fprintf(f, "f %s\t%s:%d\n", t->name, t->file, t->line);
    fputs(vars, f);
    fclose(f);
    rename(path, ready);
    vd_wait();
    vd_news = 0;
}

/* Agrega `v nombre <tab> tipo <tab> valor`, sin saltos de línea adentro. */
static int64_t vd_variable(VpText **t, const char *name, const char *type) {
    vp_put(t, "v ", 2), vp_put(t, name, (int64_t)strlen(name)), vp_put(t, "\t", 1), vp_put(t, type, (int64_t)strlen(type)), vp_put(t, "\t", 1);
    return (*t)->len;
}
static void vd_value_end(VpText **t, int64_t from) {
    if ((*t)->len > from + 4000) {
        /* Sin cortar una letra por la mitad. */
        int64_t n = from + 4000;
        while (((*t)->data[n] & 0xC0) == 0x80) n--;
        (*t)->len = n, vp_put(t, "...", 3);
    }
    for (int64_t i = from; i < (*t)->len; i++) if ((*t)->data[i] == '\n' || (*t)->data[i] == '\t') (*t)->data[i] = ' ';
    vp_put(t, "\n", 1);
}
static void vd_done(VpText *t) {
    vp_put(&t, "", 1);
    vd_stop(vd_mode == VD_RUN ? "breakpoint" : "step", t->data);
    drop_t(t);
}
static void vd_crash(const char *text) {
    static bool again;
    if (again || !vd_top) return;
    again = true;
    char why[2100];
    snprintf(why, sizeof why, "error %s", text);
    vd_stop(why, "");
}
static void vd_start(void) {
    const char *dir = getenv("VAMPIRE_DEBUG");
    if (!dir) return;
    snprintf(vd_dir, sizeof vd_dir, "%s", dir);
    vp_crash = vd_crash;
    vd_wait();
#ifdef _WIN32
    CloseHandle(CreateThread(NULL, 0, vd_watch, NULL, 0, NULL));
#else
    pthread_t thread;
    if (!pthread_create(&thread, NULL, vd_watch, NULL)) pthread_detach(thread);
#endif
}
