/* Bases de datos SQLite. Usa la que trae el sistema: Windows la incluye con otro
 * nombre, y macOS y casi todos los Linux también la tienen. */
#include <stdbool.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#ifdef _WIN32
#include <windows.h>
#define FIND(lib, name) (void *)GetProcAddress((HMODULE)(lib), name)
static void *open_library(void) {
    void *l = LoadLibraryA("sqlite3.dll");
    return l ? l : LoadLibraryA("winsqlite3.dll");
}
#else
#include <dlfcn.h>
#define FIND(lib, name) dlsym(lib, name)
static void *open_library(void) {
    static const char *const names[] = {"libsqlite3.so.0", "libsqlite3.so", "libsqlite3.dylib", "/usr/lib/libsqlite3.dylib"};
    for (int i = 0; i < 4; i++) {
        void *l = dlopen(names[i], RTLD_NOW);
        if (l) return l;
    }
    return NULL;
}
#endif
#ifdef _WIN32
#define API __cdecl
#else
#define API
#endif

typedef struct Db Db;
typedef struct Row Row;
#define FUNCTIONS(F) \
    F(int, open_v2, (const char *, Db **, int, const char *)) F(int, close_v2, (Db *)) F(const char *, errmsg, (Db *)) \
    F(int, prepare_v2, (Db *, const char *, int, Row **, const char **)) F(int, step, (Row *)) F(int, finalize, (Row *)) \
    F(int, bind_int64, (Row *, int, int64_t)) F(int, bind_double, (Row *, int, double)) F(int, bind_null, (Row *, int)) \
    F(int, bind_text, (Row *, int, const char *, int, void (*)(void *))) F(int, bind_parameter_count, (Row *)) \
    F(int, column_count, (Row *)) F(const char *, column_name, (Row *, int)) F(int, column_type, (Row *, int)) \
    F(int64_t, column_int64, (Row *, int)) F(double, column_double, (Row *, int)) F(const unsigned char *, column_text, (Row *, int)) \
    F(int64_t, last_insert_rowid, (Db *)) F(int, changes, (Db *)) F(int, busy_timeout, (Db *, int))
#define F(ret, name, params) ret (API *name) params;
static struct { FUNCTIONS(F) } sq;
#undef F
static char problem[1024];

const char *db_problem(void) { return problem; }
static bool ready(void) {
    static void *library;
    if (library) return true;
    void *l = open_library();
    if (!l) return snprintf(problem, sizeof problem, "este equipo no tiene SQLite; en Linux instala `libsqlite3-0`"), false;
#define F(ret, name, params) if (!(*(void **)&sq.name = FIND(l, "sqlite3_" #name))) return snprintf(problem, sizeof problem, "a la SQLite de este equipo le falta `%s`", #name), false;
    FUNCTIONS(F)
#undef F
    /* La de Windows no se enciende sola. */
    int (API *start)(void);
    *(void **)&start = FIND(l, "sqlite3_initialize");
    if (start && start()) return snprintf(problem, sizeof problem, "SQLite no pudo empezar"), false;
    library = l;
    return true;
}

void *db_open(const char *path) {
    Db *d = NULL;
    if (!ready()) return NULL;
    if (sq.open_v2(path, &d, 2 | 4 /* leer, escribir y crear */, NULL)) {
        snprintf(problem, sizeof problem, "no se pudo abrir `%s`: %s", path, d ? sq.errmsg(d) : "falta memoria");
        if (d) sq.close_v2(d);
        return NULL;
    }
    sq.busy_timeout(d, 3000);
    return d;
}
void db_close(void *d) { sq.close_v2(d); }

/* Prepara una orden. Los valores van aparte y nunca dentro del texto: así nadie
 * puede colar otra orden en un nombre. */
void *db_prepare(void *d, const char *order) {
    Row *r = NULL;
    const char *rest = "";
    if (sq.prepare_v2(d, order, -1, &r, &rest)) return snprintf(problem, sizeof problem, "%s", sq.errmsg(d)), NULL;
    while (*rest == ' ' || *rest == '\n' || *rest == ';' || *rest == '\t') rest++;
    if (!r || *rest) return sq.finalize(r), snprintf(problem, sizeof problem, "%s", r ? "va una sola orden a la vez" : "la orden está vacía"), NULL;
    return r;
}
int64_t db_wants(void *r) { return sq.bind_parameter_count(r); }
void db_int(void *r, int64_t i, int64_t v) { sq.bind_int64(r, (int)i, v); }
void db_float(void *r, int64_t i, double v) { sq.bind_double(r, (int)i, v); }
void db_none(void *r, int64_t i) { sq.bind_null(r, (int)i); }
void db_text(void *r, int64_t i, const char *v) { sq.bind_text(r, (int)i, v, -1, (void (*)(void *))-1); }
/* 1 si hay otra fila, 0 si terminó y -1 si falló. */
int64_t db_step(void *d, void *r) {
    int s = sq.step(r);
    if (s == 100) return 1;
    if (s == 101) return 0;
    return snprintf(problem, sizeof problem, "%s", sq.errmsg(d)), -1;
}
void db_finish(void *r) { sq.finalize(r); }
int64_t db_columns(void *r) { return sq.column_count(r); }
const char *db_name(void *r, int64_t i) { const char *n = sq.column_name(r, (int)i); return n ? n : ""; }
/* 1 entero, 2 decimal, 3 texto, 4 bytes y 5 nada. */
int64_t db_kind(void *r, int64_t i) { return sq.column_type(r, (int)i); }
int64_t db_get_int(void *r, int64_t i) { return sq.column_int64(r, (int)i); }
double db_get_float(void *r, int64_t i) { return sq.column_double(r, (int)i); }
const char *db_get_text(void *r, int64_t i) { const char *t = (const char *)sq.column_text(r, (int)i); return t ? t : ""; }
int64_t db_last(void *d) { return sq.last_insert_rowid(d); }
int64_t db_changes(void *d) { return sq.changes(d); }
