/* Biblioteca de ejecución de Vampire: lo que todo programa puede necesitar.
 *
 * Memoria: los textos y las listas llevan un contador de cuántos los usan y se
 * liberan cuando llega a cero. Como todo se copia al modificarse, no se pueden
 * formar ciclos y no hace falta un recolector de basura.
 *
 * Convenio: cada valor que entrega una expresión tiene un solo dueño, que debe
 * usarlo o liberarlo. Las funciones `vp_...` consumen sus argumentos, salvo que
 * digan lo contrario.
 */
#ifndef _GNU_SOURCE
#define _GNU_SOURCE
#endif
#include <errno.h>
#include <math.h>
#include <signal.h>
#include <stdarg.h>
#include <stdbool.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>
#ifdef _WIN32
#include <fcntl.h>
#include <io.h>
#include <windows.h>
#include <shellapi.h>
#define write _write
#define isatty _isatty
#else
#include <unistd.h>
#endif

typedef struct {
    int64_t rc; /* negativo: texto fijo del programa, nunca se libera */
    int64_t len, cap;
    char data[];
} VpText;

/* Salida con búfer propio: se puede vaciar incluso cuando se agota la pila. */
static char vp_out[65536];
static size_t vp_out_len;
static bool vp_out_line, vp_out_failed;

static void vp_flush(void) {
    size_t done = 0;
    while (done < vp_out_len) {
        long n = (long)write(1, vp_out + done, vp_out_len - done);
        if (n < 0 && errno == EINTR) continue;
        if (n <= 0) {
            vp_out_failed = true;
            break;
        }
        done += (size_t)n;
    }
    vp_out_len = 0;
}

static void vp_write(const char *data, size_t len) {
    while (len) {
        if (vp_out_len == sizeof vp_out) vp_flush();
        size_t n = sizeof vp_out - vp_out_len;
        if (n > len) n = len;
        memcpy(vp_out + vp_out_len, data, n);
        vp_out_len += n, data += n, len -= n;
    }
}

#ifdef VP_PARTS
/* Las partes que se compilan por separado; ver `live.c`. */
static void *vp_stack_top;
static void vp_live_start(void);
extern const char *vp_where(const char *at);
#else
#define vp_where(at) (at)
#endif

static void vp_fail(const char *at, const char *format, ...) {
    vp_flush();
    fprintf(stderr, "error en %s: ", vp_where(at));
    va_list args;
    va_start(args, format);
    vfprintf(stderr, format, args);
    va_end(args);
    fputc('\n', stderr);
    exit(101);
}

/* ---- Memoria ----
 *
 * Los trozos de hasta 512 bytes se reparten aquí mismo: cada tamaño tiene una
 * lista de los que quedaron libres, y pedir uno es sacar el primero. Funciona
 * porque siempre se sabe el tamaño de lo que se libera. Los grandes van a
 * `malloc`. Con los detectores de errores de memoria todo va a `malloc`, para
 * que puedan vigilarlo. */
#if defined(__SANITIZE_ADDRESS__)
#define VP_POOL 0
#elif defined(__has_feature)
#if __has_feature(address_sanitizer)
#define VP_POOL 0
#endif
#endif
#ifndef VP_POOL
#define VP_POOL 512
#endif

static void *vp_pool[33];

__attribute__((noinline)) static void vp_no_memory(void) {
    vp_flush();
    fputs("error: no queda memoria\n", stderr);
    exit(101);
}

static void *vp_malloc(size_t bytes) {
    void *p = malloc(bytes);
    if (!p) vp_no_memory();
    return p;
}

/* Llena la lista de un tamaño con trozos nuevos y entrega uno. */
__attribute__((noinline)) static void *vp_refill(size_t class) {
    size_t size = class * 16, count = 8192 / size;
    char *block = vp_malloc(size * count);
    for (size_t i = 1; i < count; i++) {
        void **p = (void **)(block + i * size);
        *p = vp_pool[class];
        vp_pool[class] = p;
    }
    return block;
}

static inline void *vp_get(size_t bytes) {
    if (bytes > VP_POOL) return vp_malloc(bytes);
    size_t class = (bytes + 15) / 16;
    void **p = vp_pool[class];
    if (__builtin_expect(!p, 0)) return vp_refill(class ? class : 1);
    vp_pool[class] = *p;
    return p;
}

static inline void vp_give(void *p, size_t bytes) {
    if (!p) return;
    if (bytes > VP_POOL) {
        free(p);
        return;
    }
    size_t class = (bytes + 15) / 16;
    *(void **)p = vp_pool[class];
    vp_pool[class] = p;
}

/* Cambia el tamaño de un trozo, conservando lo que cabe. */
static void *vp_resize(void *p, size_t old, size_t bytes) {
    if (old > VP_POOL && bytes > VP_POOL) {
        p = realloc(p, bytes);
        if (!p) vp_no_memory();
        return p;
    }
    void *q = vp_get(bytes);
    if (p) memcpy(q, p, old < bytes ? old : bytes);
    vp_give(p, old);
    return q;
}

/* Bytes de `count` elementos después de un encabezado. */
static inline size_t vp_bytes(int64_t count, size_t size, size_t header) {
    size_t bytes;
    if (__builtin_mul_overflow((size_t)count, size, &bytes) || __builtin_add_overflow(bytes, header, &bytes))
        vp_no_memory();
    return bytes;
}

/* ---- Textos ---- */

static VpText *vp_text_new(const char *data, int64_t len) {
    VpText *t = vp_get(vp_bytes(len, 1, sizeof(VpText)));
    t->rc = 1;
    t->len = t->cap = len;
    if (len) memcpy(t->data, data, len);
    return t;
}

static inline VpText *retain_t(VpText *t) {
    if (t->rc > 0) t->rc++;
    return t;
}

static inline void drop_t(VpText *t) {
    if (t->rc > 0 && --t->rc == 0) vp_give(t, sizeof(VpText) + t->cap);
}

/* Agrega al final de `*t`, que cambia en su lugar si nadie más lo usa. */
static void vp_put(VpText **t, const char *data, int64_t len) {
    VpText *a = *t;
    int64_t total = a->len + len;
    if (a->rc != 1 || total > a->cap) {
        int64_t cap = total < 16 ? 16 : total + total / 2;
        VpText *b;
        if (a->rc == 1) {
            b = vp_resize(a, sizeof(VpText) + a->cap, vp_bytes(cap, 1, sizeof(VpText)));
        } else {
            b = vp_get(vp_bytes(cap, 1, sizeof(VpText)));
            b->rc = 1;
            b->len = a->len;
            memcpy(b->data, a->data, a->len);
            drop_t(a);
        }
        b->cap = cap;
        *t = a = b;
    }
    if (len) memcpy(a->data + a->len, data, len);
    a->len = total;
}

static inline void vp_puts(VpText **t, const char *s) { vp_put(t, s, (int64_t)strlen(s)); }

static VpText *vp_text_add(VpText *a, VpText *b) {
    /* `a` y `b` pueden ser el mismo, pero entonces su contador es mayor que 1. */
    vp_put(&a, b->data, b->len);
    drop_t(b);
    return a;
}

/* No consumen sus argumentos. */
static inline bool eq_t(VpText *a, VpText *b) {
    return a == b || (a->len == b->len && memcmp(a->data, b->data, a->len) == 0);
}

static int cmp_t(VpText *a, VpText *b) {
    int64_t n = a->len < b->len ? a->len : b->len;
    int c = memcmp(a->data, b->data, n);
    return c ? c : (a->len > b->len) - (a->len < b->len);
}

/* Bytes de la letra que empieza en `i`, o 0 si no es UTF-8 válido. */
static int64_t vp_char_size(const char *s, int64_t len, int64_t i) {
    const unsigned char *p = (const unsigned char *)s + i;
    int64_t left = len - i;
#define VP_NEXT(k) ((p[k] & 0xC0) == 0x80)
    if (p[0] < 0x80) return 1;
    if (p[0] >= 0xC2 && p[0] <= 0xDF && left > 1 && VP_NEXT(1)) return 2;
    if ((p[0] & 0xF0) == 0xE0 && left > 2 && VP_NEXT(1) && VP_NEXT(2) &&
        !(p[0] == 0xE0 && p[1] < 0xA0) && !(p[0] == 0xED && p[1] > 0x9F))
        return 3;
    if (p[0] >= 0xF0 && p[0] <= 0xF4 && left > 3 && VP_NEXT(1) && VP_NEXT(2) && VP_NEXT(3) &&
        !(p[0] == 0xF0 && p[1] < 0x90) && !(p[0] == 0xF4 && p[1] > 0x8F))
        return 4;
#undef VP_NEXT
    return 0;
}

/* Texto que viene de afuera: lo que no sea UTF-8 se reemplaza por U+FFFD. */
static VpText *vp_text_clean(const char *s, int64_t len) {
    VpText *t = vp_text_new("", 0);
    for (int64_t i = 0; i < len;) {
        int64_t n = vp_char_size(s, len, i);
        if (n) vp_put(&t, s + i, n);
        else vp_put(&t, "\xEF\xBF\xBD", 3);
        i += n ? n : 1;
    }
    return t;
}

static int64_t vp_text_len(VpText *t) {
    int64_t n = 0;
    for (int64_t i = 0; i < t->len; i++) n += (t->data[i] & 0xC0) != 0x80;
    drop_t(t);
    return n;
}

/* Posición de `b` dentro de `a` desde `from`, o -1. No consume. */
static int64_t vp_find(VpText *a, VpText *b, int64_t from) {
    for (int64_t i = from; i + b->len <= a->len; i++) {
        if (b->len == 0) return i;
        const char *p = memchr(a->data + i, b->data[0], a->len - b->len - i + 1);
        if (!p) return -1;
        i = p - a->data;
        if (memcmp(p, b->data, b->len) == 0) return i;
    }
    return -1;
}

static bool vp_text_contains(VpText *a, VpText *b) {
    bool r = vp_find(a, b, 0) >= 0;
    drop_t(a), drop_t(b);
    return r;
}

static bool vp_text_starts_with(VpText *a, VpText *b) {
    bool r = a->len >= b->len && memcmp(a->data, b->data, b->len) == 0;
    drop_t(a), drop_t(b);
    return r;
}

static bool vp_text_ends_with(VpText *a, VpText *b) {
    bool r = a->len >= b->len && memcmp(a->data + a->len - b->len, b->data, b->len) == 0;
    drop_t(a), drop_t(b);
    return r;
}

static inline bool vp_is_space(char c) { return c == ' ' || (c >= '\t' && c <= '\r'); }

static VpText *vp_text_trim(VpText *t) {
    int64_t a = 0, b = t->len;
    while (a < b && vp_is_space(t->data[a])) a++;
    while (b > a && vp_is_space(t->data[b - 1])) b--;
    if (a == 0 && b == t->len) return t;
    VpText *r = vp_text_new(t->data + a, b - a);
    drop_t(t);
    return r;
}

static VpText *vp_text_replace(VpText *t, VpText *old, VpText *new) {
    VpText *r = vp_text_new("", 0);
    int64_t i = 0, at;
    while (old->len && (at = vp_find(t, old, i)) >= 0) {
        vp_put(&r, t->data + i, at - i);
        vp_put(&r, new->data, new->len);
        i = at + old->len;
    }
    vp_put(&r, t->data + i, t->len - i);
    drop_t(t), drop_t(old), drop_t(new);
    return r;
}

/* ---- Paso de textos a C ---- */

/* Una copia terminada en cero. Quien la pide la libera al volver de C. */
static char *vp_to_c(VpText *t, const char *at) {
    if (memchr(t->data, 0, t->len)) vp_fail(at, "un texto con el carácter 0 no se puede pasar a C");
    char *s = vp_get((size_t)t->len + 1);
    memcpy(s, t->data, t->len);
    s[t->len] = 0;
    return s;
}

/* ---- Funciones como valores ---- */

/* Después de esto vienen las variables que la función copió de afuera. */
typedef struct VpFn {
    int64_t rc; /* negativo: no guarda nada y nunca se libera */
    void (*release)(struct VpFn *); /* suelta lo que copió, y la función misma */
    void (*code)(void);
} VpFn;

static inline VpFn *vp_fn_retain(VpFn *f) {
    if (f->rc > 0) f->rc++;
    return f;
}

static inline void vp_fn_drop(VpFn *f) {
    if (f->rc > 0 && --f->rc == 0) f->release(f);
}

/* ---- Mostrar valores. No consumen. ---- */

static void show_i(VpText **out, int64_t v) {
    char b[24], *p = b + sizeof b;
    /* En positivo, porque el menor `int` no tiene opuesto. */
    uint64_t n = v < 0 ? -(uint64_t)v : (uint64_t)v;
    do *--p = (char)('0' + n % 10);
    while (n /= 10);
    if (v < 0) *--p = '-';
    vp_put(out, p, b + sizeof b - p);
}

static void show_f(VpText **out, double v) {
    char b[40];
    if (isnan(v)) {
        vp_puts(out, "nan");
        return;
    }
    if (isinf(v)) {
        vp_puts(out, v < 0 ? "-inf" : "inf");
        return;
    }
    /* La escritura más corta que vuelve a dar el mismo número. */
    for (int digits = 15; digits <= 17; digits++) {
        snprintf(b, sizeof b, "%.*g", digits, v);
        if (strtod(b, NULL) == v) break;
    }
    if (!strpbrk(b, ".e")) strcat(b, ".0");
    vp_puts(out, b);
}

static void show_b(VpText **out, bool v) { vp_puts(out, v ? "true" : "false"); }

/* Un texto dentro de una lista o ficha se muestra entre comillas. */
static void show_t(VpText **out, VpText *v) {
    vp_put(out, "\"", 1);
    for (int64_t i = 0; i < v->len; i++) {
        char c = v->data[i];
        if (c == '"' || c == '\\') vp_put(out, "\\", 1);
        if (c == '\n') vp_put(out, "\\n", 2);
        else if (c == '\t') vp_put(out, "\\t", 2);
        else if (c == '\r') vp_put(out, "\\r", 2);
        else vp_put(out, &c, 1);
    }
    vp_put(out, "\"", 1);
}

static void show_e(VpText **out, VpText *v) {
    vp_put(out, "Error(", 6);
    show_t(out, v);
    vp_put(out, ")", 1);
}

static void show_p(VpText **out, void *v) { (void)v, vp_puts(out, "pointer"); }

static void show_u(VpText **out, char v) { (void)v, vp_puts(out, "none"); }

/* ---- Tipos simples, con las mismas operaciones que los demás ---- */

static inline int64_t retain_i(int64_t v) { return v; }
static inline double retain_f(double v) { return v; }
static inline bool retain_b(bool v) { return v; }
static inline char retain_u(char v) { return v; }
static inline void *retain_p(void *v) { return v; }
static inline void drop_i(int64_t v) { (void)v; }
static inline void drop_f(double v) { (void)v; }
static inline void drop_b(bool v) { (void)v; }
static inline void drop_u(char v) { (void)v; }
static inline void drop_p(void *v) { (void)v; }
static inline bool eq_i(int64_t a, int64_t b) { return a == b; }
static inline bool eq_f(double a, double b) { return a == b; }
static inline bool eq_b(bool a, bool b) { return a == b; }
static inline bool eq_p(void *a, void *b) { return a == b; }
static inline bool eq_u(char a, char b) { return (void)a, (void)b, true; }
static inline VpText *retain_e(VpText *v) { return retain_t(v); }
static inline void drop_e(VpText *v) { drop_t(v); }
static inline bool eq_e(VpText *a, VpText *b) { return eq_t(a, b); }

static int vp_sort_i(const void *a, const void *b) {
    int64_t x = *(const int64_t *)a, y = *(const int64_t *)b;
    return (x > y) - (x < y);
}
static int vp_sort_f(const void *a, const void *b) {
    double x = *(const double *)a, y = *(const double *)b;
    /* `nan` va al final, para que el orden siempre esté definido. */
    if (isnan(x) || isnan(y)) return (isnan(x) != 0) - (isnan(y) != 0);
    return (x > y) - (x < y);
}
static int vp_sort_t(const void *a, const void *b) {
    return cmp_t(*(VpText *const *)a, *(VpText *const *)b);
}

/* ---- Dispersión, para las claves de los diccionarios. No consumen. ---- */

/* Cambia en cada ejecución, para que nadie pueda preparar claves que choquen.
 * No se nota en el programa: los diccionarios conservan su propio orden. */
static uint64_t vp_seed;

static inline uint64_t vp_mix(uint64_t h, uint64_t v) {
    h = (h ^ v) * UINT64_C(0x9E3779B97F4A7C15);
    return h ^ (h >> 32);
}

static inline uint64_t hash_i(uint64_t h, int64_t v) { return vp_mix(h, (uint64_t)v); }
static inline uint64_t hash_b(uint64_t h, bool v) { return vp_mix(h, v); }

static uint64_t hash_t(uint64_t h, VpText *t) {
    int64_t i = 0;
    uint64_t part;
    for (; i + 8 <= t->len; i += 8) {
        memcpy(&part, t->data + i, 8);
        h = vp_mix(h, part);
    }
    part = 0;
    memcpy(&part, t->data + i, t->len - i);
    return vp_mix(vp_mix(h, part), (uint64_t)t->len);
}

/* ---- Números ---- */

#define VP_BIG "el resultado no cabe en un `int`"

static inline int64_t vp_add(int64_t a, int64_t b, const char *at) {
    int64_t r;
    if (__builtin_expect(__builtin_add_overflow(a, b, &r), 0)) vp_fail(at, VP_BIG);
    return r;
}
static inline int64_t vp_sub(int64_t a, int64_t b, const char *at) {
    int64_t r;
    if (__builtin_expect(__builtin_sub_overflow(a, b, &r), 0)) vp_fail(at, VP_BIG);
    return r;
}
static inline int64_t vp_mul(int64_t a, int64_t b, const char *at) {
    int64_t r;
    if (__builtin_expect(__builtin_mul_overflow(a, b, &r), 0)) vp_fail(at, VP_BIG);
    return r;
}
static inline int64_t vp_div(int64_t a, int64_t b, const char *at) {
    if (__builtin_expect(b == 0, 0)) vp_fail(at, "no se puede dividir por cero");
    if (__builtin_expect(b == -1, 0)) return vp_sub(0, a, at);
    return a / b;
}
static inline int64_t vp_rem(int64_t a, int64_t b, const char *at) {
    if (__builtin_expect(b == 0, 0)) vp_fail(at, "no se puede dividir por cero");
    return b == -1 ? 0 : a % b;
}

/* Los que siguen dejan el número en `*out` y dicen si se pudo. */
static bool vp_float_to_int(double v, int64_t *out) {
    if (!(v >= -9223372036854775808.0 && v < 9223372036854775808.0)) return false;
    *out = (int64_t)v;
    return true;
}

static bool vp_text_to_int(VpText *t, int64_t *out) {
    t = vp_text_trim(t);
    int64_t i = 0, v = 0;
    bool negative = t->len && t->data[0] == '-';
    if (t->len && (t->data[0] == '-' || t->data[0] == '+')) i++;
    bool ok = i < t->len;
    for (; ok && i < t->len; i++) {
        int d = t->data[i] - '0';
        ok = d >= 0 && d <= 9 && !__builtin_mul_overflow(v, 10, &v) &&
             !__builtin_add_overflow(v, negative ? -d : d, &v);
    }
    drop_t(t);
    *out = v;
    return ok;
}

static bool vp_text_to_float(VpText *t, double *out) {
    t = vp_text_trim(t);
    bool digit = false, ok = true;
    for (int64_t i = 0; i < t->len; i++) {
        char c = t->data[i];
        if (c >= '0' && c <= '9') digit = true;
        else if (!strchr("+-.eE", c) || !c) ok = false;
    }
    ok = ok && digit;
    if (ok) {
        vp_put(&t, "", 1); /* strtod necesita un cero al final */
        char *end;
        *out = strtod(t->data, &end);
        ok = end == t->data + t->len - 1 && isfinite(*out);
    }
    drop_t(t);
    return ok;
}

/* ---- Consola ---- */

static void vp_print(VpText *t) {
    vp_write(t->data, t->len);
    vp_write("\n", 1);
    if (vp_out_line) vp_flush(); /* en una terminal, cada línea se ve al instante */
    drop_t(t);
}

static VpText *vp_input(VpText *prompt) {
    vp_write(prompt->data, prompt->len);
    vp_flush();
    drop_t(prompt);
    VpText *line = vp_text_new("", 0);
    int c;
    while ((c = getchar()) != EOF && c != '\n') {
        char b = (char)c;
        vp_put(&line, &b, 1);
    }
    if (c == EOF && line->len == 0) {
        drop_t(line);
        return NULL;
    }
    int64_t len = line->len;
    if (len && line->data[len - 1] == '\r') len--;
    VpText *r = vp_text_clean(line->data, len);
    drop_t(line);
    return r;
}

static void vp_panic(VpText *t, const char *at) { vp_fail(at, "%.*s", (int)t->len, t->data); }

/* ---- Archivos ---- */

static FILE *vp_open(VpText *path, const char *mode) {
    if (memchr(path->data, 0, path->len)) {
        errno = ENOENT;
        return NULL;
    }
    VpText *p = retain_t(path);
    vp_put(&p, "", 1);
#ifdef _WIN32
    /* `fopen` no entiende UTF-8 en Windows. Una ruta nunca crece al convertirla. */
    wchar_t *wide = vp_malloc(vp_bytes(p->len, sizeof *wide, 0)), wide_mode[4] = {0};
    MultiByteToWideChar(CP_UTF8, 0, p->data, (int)p->len, wide, (int)p->len);
    for (int i = 0; mode[i]; i++) wide_mode[i] = (wchar_t)mode[i];
    FILE *f = _wfopen(wide, wide_mode);
    free(wide);
#else
    FILE *f = fopen(p->data, mode);
#endif
    int e = errno;
    drop_t(p);
    errno = e;
    return f;
}

static VpText *vp_file_error(const char *action, VpText *path, const char *why) {
    VpText *m = vp_text_new("", 0);
    vp_puts(&m, action);
    vp_puts(&m, " `");
    vp_put(&m, path->data, path->len);
    vp_puts(&m, "`: ");
    vp_puts(&m, why);
    drop_t(path);
    return m;
}

static const char *vp_errno(void) {
    switch (errno) {
        case ENOENT: return "no existe";
        case EACCES: case EPERM: return "no hay permiso para usarlo";
        case EISDIR: return "es una carpeta";
        case ENOSPC: return "no queda espacio en el disco";
        case ENOTDIR: return "la ruta pasa por algo que no es una carpeta";
        default: return strerror(errno);
    }
}

/* Entrega el contenido, o NULL y el error en `*error`. */
static VpText *vp_file_read(VpText *path, VpText **error) {
    const char *action = "no se pudo leer";
    FILE *f = vp_open(path, "rb");
    if (!f) {
        *error = vp_file_error(action, path, vp_errno());
        return NULL;
    }
    VpText *t = vp_text_new("", 0);
    char b[16384];
    size_t n;
    while ((n = fread(b, 1, sizeof b, f)) > 0) vp_put(&t, b, (int64_t)n);
    const char *why = ferror(f) ? vp_errno() : NULL;
    fclose(f);
    for (int64_t i = 0, k; !why && i < t->len; i += k)
        if (!(k = vp_char_size(t->data, t->len, i))) why = "su contenido no es texto UTF-8";
    if (why) {
        drop_t(t);
        *error = vp_file_error(action, path, why);
        return NULL;
    }
    drop_t(path);
    return t;
}

/* Entrega NULL si todo salió bien. */
static VpText *vp_file_write(VpText *path, VpText *t) {
    FILE *f = vp_open(path, "wb");
    bool ok = f && fwrite(t->data, 1, t->len, f) == (size_t)t->len;
    int e = errno;
    if (f && fclose(f) != 0 && ok) ok = false, e = errno;
    drop_t(t);
    errno = e;
    if (!ok) return vp_file_error("no se pudo escribir", path, vp_errno());
    drop_t(path);
    return NULL;
}

static bool vp_file_exists(VpText *path) {
    FILE *f = vp_open(path, "rb");
    if (f) fclose(f);
    drop_t(path);
    return f != NULL;
}

/* ---- Tiempo ---- */

/* Segundos desde 1970. */
static double vp_time_now(void) {
#ifdef _WIN32
    FILETIME t;
    GetSystemTimePreciseAsFileTime(&t);
    uint64_t n = (uint64_t)t.dwHighDateTime << 32 | t.dwLowDateTime;
    return (double)(n - UINT64_C(116444736000000000)) / 1e7;
#else
    struct timespec t;
    clock_gettime(CLOCK_REALTIME, &t);
    return (double)t.tv_sec + (double)t.tv_nsec / 1e9;
#endif
}

static void vp_time_wait(double seconds) {
    vp_flush(); /* lo ya escrito se ve antes de esperar */
    if (!(seconds > 0)) return;
    if (seconds > 1e6) seconds = 1e6;
#ifdef _WIN32
    Sleep((DWORD)(seconds * 1000 + 0.5));
#else
    struct timespec t = { (time_t)seconds, (long)((seconds - floor(seconds)) * 1e9) };
    while (nanosleep(&t, &t) < 0 && errno == EINTR) {}
#endif
}

/* ---- Inicio y cierre ---- */

static int vp_argc;
static char **vp_argv;

static void vp_overflow(void) {
    vp_flush();
    static const char m[] = "error: demasiadas llamadas una dentro de otra; "
                            "¿hay una función que se llama a sí misma sin parar?\n";
    if (write(2, m, sizeof m - 1)) {}
    _exit(101);
}

#ifdef _WIN32
static LONG WINAPI vp_on_exception(EXCEPTION_POINTERS *e) {
    if (e->ExceptionRecord->ExceptionCode == EXCEPTION_STACK_OVERFLOW) vp_overflow();
    return EXCEPTION_CONTINUE_SEARCH;
}
#else
static void vp_on_signal(int sig) { (void)sig, vp_overflow(); }
#endif

#ifdef _WIN32
/* Los argumentos en UTF-8; los de `main` pierden las letras de otros idiomas. */
static void vp_wide_args(void) {
    int count;
    wchar_t **wide = CommandLineToArgvW(GetCommandLineW(), &count);
    if (!wide) return;
    char **args = vp_malloc(vp_bytes(count + 1, sizeof *args, 0));
    for (int i = 0; i < count; i++) {
        int size = WideCharToMultiByte(CP_UTF8, 0, wide[i], -1, NULL, 0, NULL, NULL);
        args[i] = vp_malloc((size_t)size + 1);
        args[i][0] = 0;
        WideCharToMultiByte(CP_UTF8, 0, wide[i], -1, args[i], size, NULL, NULL);
    }
    args[count] = NULL;
    LocalFree(wide);
    vp_argc = count, vp_argv = args;
}
#endif

static void vp_start(int argc, char **argv) {
    vp_argc = argc, vp_argv = argv;
#ifdef _WIN32
    /* La consola en UTF-8, y la salida sin cambiar los saltos de línea. */
    SetConsoleOutputCP(CP_UTF8);
    SetConsoleCP(CP_UTF8);
    _setmode(1, _O_BINARY);
    vp_wide_args();
    /* Pila reservada para poder avisar cuando la normal se agota. */
    ULONG reserve = 65536;
    SetThreadStackGuarantee(&reserve);
    AddVectoredExceptionHandler(1, vp_on_exception);
#endif
#ifdef VP_PARTS
    vp_stack_top = __builtin_frame_address(0);
    vp_live_start();
#endif
    vp_out_line = isatty(1);
    /* La dirección de la pila ya es distinta en cada ejecución. */
    vp_seed = vp_mix(vp_mix((uint64_t)time(NULL), (uint64_t)clock()), (uint64_t)(uintptr_t)&argc);
#ifndef _WIN32
    /* Un manejador con su propia pila, porque la normal ya se agotó. */
    static char stack[65536];
    stack_t s = {0};
    s.ss_sp = stack, s.ss_size = sizeof stack;
    struct sigaction a;
    memset(&a, 0, sizeof a);
    a.sa_handler = vp_on_signal, a.sa_flags = SA_ONSTACK;
    sigaltstack(&s, NULL);
    sigaction(SIGSEGV, &a, NULL);
    sigaction(SIGBUS, &a, NULL);
#endif
}

static int vp_end(void) {
    vp_flush();
    return vp_out_failed ? 1 : 0;
}

/* Un `try` que falla en `molly` o en una prueba. */
static void vp_uncaught(VpText *error, const char *at) {
    vp_fail(at, "%.*s", (int)error->len, error->data);
}
