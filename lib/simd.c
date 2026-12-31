/* Listas largas de números, de a cuatro cuentas por vez (u ocho, si el procesador
 * sabe y el compilador lo decide). */
#include <math.h>
#include <stdbool.h>
#include <stdint.h>
#include <stdlib.h>
#include <string.h>

typedef float four __attribute__((vector_size(16)));
typedef int32_t mask __attribute__((vector_size(16)));
typedef struct {
    int64_t len, room;
    float *at;
} Buffer;
#define FOURS(b) (((b)->len + 3) / 4)

void *smd_new(int64_t len) {
    Buffer *b = malloc(sizeof *b);
    if (!b || len < 0) return free(b), NULL;
    /* Alineado, y con aire al final para completar el último grupo. */
    b->len = len, b->room = (len + 3) / 4 * 16 + 64;
    void *raw = NULL;
#ifdef _WIN32
    raw = _aligned_malloc((size_t)b->room, 32);
#else
    if (posix_memalign(&raw, 32, (size_t)b->room)) raw = NULL;
#endif
    if (!raw) return free(b), NULL;
    return b->at = memset(raw, 0, (size_t)b->room), b;
}
void smd_free(void *p) {
    Buffer *b = p;
#ifdef _WIN32
    _aligned_free(b->at);
#else
    free(b->at);
#endif
    free(b);
}
void smd_fill(void *p, const double *x, int64_t len) { for (int64_t i = 0; i < len; i++) ((Buffer *)p)->at[i] = (float)x[i]; }
double smd_get(void *p, int64_t i) { return ((Buffer *)p)->at[i]; }
void smd_set(void *p, int64_t i, double x) { ((Buffer *)p)->at[i] = (float)x; }

static four all(double k) { float x = (float)k; return (four){x, x, x, x}; }
static four pick(mask m, four a, four b) { return (four)(((mask)a & m) | ((mask)b & ~m)); }
static four root(four x) { return (four){sqrtf(x[0]), sqrtf(x[1]), sqrtf(x[2]), sqrtf(x[3])}; }

/* Lo mismo para cada número: `a` queda con el resultado. */
void smd_pair(int64_t what, void *a, void *b, double k) {
    four *x = (four *)((Buffer *)a)->at, *y = (four *)((Buffer *)b)->at, by = all(k);
    int64_t n = FOURS((Buffer *)a);
#define EACH(e) for (int64_t i = 0; i < n; i++) x[i] = (e); break
    switch (what) {
        case 0: EACH(x[i] + y[i]);
        case 1: EACH(x[i] - y[i]);
        case 2: EACH(x[i] * y[i]);
        case 3: EACH(x[i] / y[i]);
        case 4: EACH(x[i] + y[i] * by);
        case 5: EACH(x[i] + (y[i] - x[i]) * by);
        case 6: EACH(pick(x[i] < y[i], x[i], y[i]));
        case 7: EACH(pick(x[i] > y[i], x[i], y[i]));
    }
}
void smd_one(int64_t what, void *a, double k, double j) {
    four *x = (four *)((Buffer *)a)->at, by = all(k), to = all(j);
    int64_t n = FOURS((Buffer *)a);
    switch (what) {
        case 0: EACH(by);
        case 1: EACH(x[i] + by);
        case 2: EACH(x[i] * by);
        case 3: EACH(pick(pick(x[i] < by, by, x[i]) > to, to, pick(x[i] < by, by, x[i])));
        case 4: EACH(root(x[i]));
        case 5: EACH((four)((mask)x[i] & 0x7fffffff));
    }
}
/* Una cuenta con todos: 0 suma, 1 suma de los productos, 2 el menor y 3 el mayor. */
double smd_all(int64_t what, void *a, void *b) {
    Buffer *p = a, *q = b;
    double out = what < 2 ? 0 : p->len ? p->at[0] : 0;
    if (what < 2) {
        /* Se suma por tramos: si no, se pierden las cifras chicas. */
        for (int64_t from = 0; from < p->len; from += 1024) {
            int64_t to = from + 1024 < p->len ? from + 1024 : p->len, i = from;
            four s = all(0);
            for (; i + 4 <= to; i += 4) s += what ? *(four *)(p->at + i) * *(four *)(q->at + i) : *(four *)(p->at + i);
            out += (double)s[0] + s[1] + s[2] + s[3];
            for (; i < to; i++) out += what ? (double)p->at[i] * q->at[i] : p->at[i];
        }
        return out;
    }
    for (int64_t i = 0; i < p->len; i++) if (what == 2 ? p->at[i] < out : p->at[i] > out) out = p->at[i];
    return out;
}
void smd_copy(void *a, void *b) { memcpy(((Buffer *)a)->at, ((Buffer *)b)->at, (size_t)((Buffer *)a)->len * 4); }
/* Mueve puntos: cuatro listas con lugar y velocidad, contra el borde de una caja. */
int64_t smd_near(void *px, void *py, double x, double y, double radius, int64_t from) {
    Buffer *a = px, *b = py;
    four cx = all(x), cy = all(y), r = all(radius * radius);
    int64_t i = from;
    while (i & 3 && i < a->len) {
        double dx = a->at[i] - x, dy = b->at[i] - y;
        if (dx * dx + dy * dy <= radius * radius) return i;
        i++;
    }
    for (; i < a->len; i += 4) {
        four dx = *(four *)(a->at + i) - cx, dy = *(four *)(b->at + i) - cy;
        mask m = dx * dx + dy * dy <= r;
        if (!(m[0] | m[1] | m[2] | m[3])) continue;
        for (int64_t k = 0; k < 4 && i + k < a->len; k++) if (m[k]) return i + k;
    }
    return -1;
}
