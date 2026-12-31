/* Encuentra marcas impresas en una foto y calcula dónde están. */
#include <math.h>
#include <stdbool.h>
#include <stdint.h>
#include <stdlib.h>
#include <string.h>

enum { SIDE = 5, IDS = 100, MOST = 64 };
typedef struct { double x, y; } P2;
typedef struct { int id; P2 corner[4]; double pose[12]; } Found;
static Found found[MOST];
static int found_count;

/* ---- Las cien marcas: 25 cuadros cada una, tan distintas entre sí como se pueda ---- */

static uint32_t turned(uint32_t c) {
    uint32_t out = 0;
    for (int y = 0; y < SIDE; y++)
        for (int x = 0; x < SIDE; x++)
            if (c >> (y * SIDE + x) & 1) out |= 1u << (x * SIDE + SIDE - 1 - y);
    return out;
}
static int apart(uint32_t a, uint32_t b) { return __builtin_popcount(a ^ b); }
static const uint32_t *codes(void) {
    static uint32_t all[IDS];
    static bool ready;
    if (ready) return all;
    uint64_t dice = 0x9E3779B97F4A7C15u;
    int n = 0;
    for (int least = 8; n < IDS; least--)
        for (int tries = 0; tries < 60000 && n < IDS; tries++) {
            dice ^= dice << 13, dice ^= dice >> 7, dice ^= dice << 17;
            uint32_t c = (uint32_t)(dice >> 20) & 0x1FFFFFF, t = c;
            int ones = __builtin_popcount(c);
            bool good = ones > 8 && ones < 18;
            /* Girada no puede parecerse ni a sí misma. */
            for (int r = 0; good && r < 4; r++, t = turned(t)) {
                if (r && apart(c, t) < least) good = false;
                for (int k = 0; good && k < n; k++) if (apart(all[k], t) < least) good = false;
            }
            if (good) all[n++] = c;
        }
    return ready = true, all;
}
int64_t mk_code(int64_t id) { return id < 0 || id >= IDS ? -1 : codes()[id]; }

/* ---- Geometría ---- */

static bool solve(double *a, double *b, int n) {
    for (int i = 0; i < n; i++) {
        int best = i;
        for (int r = i + 1; r < n; r++) if (fabs(a[r * n + i]) > fabs(a[best * n + i])) best = r;
        if (fabs(a[best * n + i]) < 1e-12) return false;
        for (int c = 0; c < n; c++) { double t = a[i * n + c]; a[i * n + c] = a[best * n + c], a[best * n + c] = t; }
        double t = b[i];
        b[i] = b[best], b[best] = t;
        for (int r = 0; r < n; r++) {
            if (r == i) continue;
            double k = a[r * n + i] / a[i * n + i];
            for (int c = i; c < n; c++) a[r * n + c] -= k * a[i * n + c];
            b[r] -= k * b[i];
        }
    }
    for (int i = 0; i < n; i++) b[i] /= a[i * n + i];
    return true;
}
/* La transformación que lleva cuatro puntos de una hoja a cuatro de la foto. */
static bool plane(const P2 *from, const P2 *to, double *h) {
    double a[64] = {0};
    for (int i = 0; i < 4; i++) {
        double *r = a + i * 16, x = from[i].x, y = from[i].y, u = to[i].x, v = to[i].y;
        r[0] = x, r[1] = y, r[2] = 1, r[6] = -u * x, r[7] = -u * y;
        r[11] = x, r[12] = y, r[13] = 1, r[14] = -v * x, r[15] = -v * y;
        h[i * 2] = u, h[i * 2 + 1] = v;
    }
    return h[8] = 1, solve(a, h, 8);
}
static P2 at(const double *h, double x, double y) {
    double w = h[6] * x + h[7] * y + h[8];
    return (P2){(h[0] * x + h[1] * y + h[2]) / w, (h[3] * x + h[4] * y + h[5]) / w};
}

/* Dónde está la hoja: giro (tres columnas) y lugar. `f` es el largo del lente en puntos. */
static void turn_of(const double *w, double *r) {
    double a = sqrt(w[0] * w[0] + w[1] * w[1] + w[2] * w[2]), x = 0, y = 0, z = 0, s = sin(a), c = cos(a), k = 1 - c;
    if (a > 1e-12) x = w[0] / a, y = w[1] / a, z = w[2] / a;
    double m[9] = {c + x * x * k, x * y * k - z * s, x * z * k + y * s, y * x * k + z * s, c + y * y * k, y * z * k - x * s, z * x * k - y * s, z * y * k + x * s, c + z * z * k};
    memcpy(r, m, sizeof m);
}
static double miss(const double *r, const double *t, const P2 *sheet, const P2 *seen, double f, double *gap) {
    double sum = 0;
    for (int i = 0; i < 4; i++) {
        double p[3];
        for (int k = 0; k < 3; k++) p[k] = r[k * 3] * sheet[i].x + r[k * 3 + 1] * sheet[i].y + t[k];
        double dx = f * p[0] / p[2] - seen[i].x, dy = f * p[1] / p[2] - seen[i].y;
        if (gap) gap[i * 2] = dx, gap[i * 2 + 1] = dy;
        sum += dx * dx + dy * dy;
    }
    return sum;
}
static bool pose(const P2 *seen, double size, double f, double *out) {
    double s = size / 2, h[9];
    /* Ejes de la foto: x a la derecha, y hacia abajo y z hacia adelante. */
    P2 sheet[4] = {{-s, -s}, {s, -s}, {s, s}, {-s, s}};
    if (!plane(sheet, seen, h)) return false;
    double a[3] = {h[0] / f, h[3] / f, h[6]}, b[3] = {h[1] / f, h[4] / f, h[7]}, t[3] = {h[2] / f, h[5] / f, h[8]};
    double la = sqrt(a[0] * a[0] + a[1] * a[1] + a[2] * a[2]), lb = sqrt(b[0] * b[0] + b[1] * b[1] + b[2] * b[2]), k = 2 / (la + lb);
    if (t[2] < 0) k = -k;
    for (int i = 0; i < 3; i++) a[i] *= k, b[i] *= k, t[i] *= k;
    /* Los dos lados, a escuadra. */
    double d = (a[0] * b[0] + a[1] * b[1] + a[2] * b[2]) / 2, x[3], y[3];
    for (int i = 0; i < 3; i++) x[i] = a[i] - d * b[i], y[i] = b[i] - d * a[i];
    la = sqrt(x[0] * x[0] + x[1] * x[1] + x[2] * x[2]), lb = sqrt(y[0] * y[0] + y[1] * y[1] + y[2] * y[2]);
    for (int i = 0; i < 3; i++) x[i] /= la, y[i] /= lb;
    double r[9] = {x[0], y[0], x[1] * y[2] - x[2] * y[1], x[1], y[1], x[2] * y[0] - x[0] * y[2], x[2], y[2], x[0] * y[1] - x[1] * y[0]};
    /* Se afina probando giros y pasos chicos. */
    double gap[8], best = miss(r, t, sheet, seen, f, gap);
    for (int turn = 0; turn < 12; turn++) {
        double j[48], m[36] = {0}, v[6] = {0};
        for (int c = 0; c < 6; c++) {
            double w[3] = {0}, q[9], n[9], u[3] = {t[0], t[1], t[2]}, g[8], step = c < 3 ? 1e-5 : 1e-5 * size;
            if (c < 3) w[c] = step;
            else u[c - 3] += step;
            turn_of(w, q);
            for (int e = 0; e < 9; e++) n[e] = q[e / 3 * 3] * r[e % 3] + q[e / 3 * 3 + 1] * r[e % 3 + 3] + q[e / 3 * 3 + 2] * r[e % 3 + 6];
            miss(n, u, sheet, seen, f, g);
            for (int e = 0; e < 8; e++) j[e * 6 + c] = (g[e] - gap[e]) / step;
        }
        for (int e = 0; e < 8; e++)
            for (int c = 0; c < 6; c++) {
                v[c] -= j[e * 6 + c] * gap[e];
                for (int d2 = 0; d2 < 6; d2++) m[c * 6 + d2] += j[e * 6 + c] * j[e * 6 + d2];
            }
        for (int c = 0; c < 6; c++) m[c * 7] *= 1.0001;
        if (!solve(m, v, 6)) break;
        double q[9], n[9], u[3] = {t[0] + v[3], t[1] + v[4], t[2] + v[5]}, g[8];
        turn_of(v, q);
        for (int e = 0; e < 9; e++) n[e] = q[e / 3 * 3] * r[e % 3] + q[e / 3 * 3 + 1] * r[e % 3 + 3] + q[e / 3 * 3 + 2] * r[e % 3 + 6];
        double now = miss(n, u, sheet, seen, f, g);
        if (!(now < best)) break;
        best = now, memcpy(r, n, sizeof n), memcpy(t, u, sizeof u), memcpy(gap, g, sizeof g);
    }
    /* A los ejes de `render3d`: y hacia arriba y z hacia atrás, y la marca de pie en su hoja. */
    double e[12] = {r[0], -r[1], -r[2], t[0], -r[3], r[4], r[5], -t[1], -r[6], r[7], r[8], -t[2]};
    memcpy(out, e, sizeof e);
    return t[2] > 0;
}

/* ---- Buscar en la foto ---- */

typedef struct { int width, height; const uint8_t *gray; } Photo;
static double light(const Photo *p, double x, double y) {
    int a = (int)floor(x), b = (int)floor(y);
    if (a < 0 || b < 0 || a >= p->width - 1 || b >= p->height - 1) return 255;
    const uint8_t *g = p->gray + b * p->width + a;
    double u = x - a, v = y - b;
    return (g[0] * (1 - u) + g[1] * u) * (1 - v) + (g[p->width] * (1 - u) + g[p->width + 1] * u) * v;
}
/* La recta que mejor pasa por el borde entre dos esquinas: nx·x + ny·y = d. */
static bool edge(const Photo *p, P2 a, P2 b, double *line) {
    double dx = b.x - a.x, dy = b.y - a.y, len = sqrt(dx * dx + dy * dy), nx = dy / len, ny = -dx / len;
    double sx = 0, sy = 0, xx = 0, xy = 0, yy = 0, n = 0;
    for (int i = 0; i < 24; i++) {
        double k = 0.12 + 0.76 * i / 23, x = a.x + dx * k, y = a.y + dy * k, best = 0, where = 0, sum = 0, weigh = 0;
        /* De un lado a otro del borde, dónde cambia más la luz. */
        for (double s = -3; s <= 3; s += 0.5) {
            double g = fabs(light(p, x + nx * (s + 0.75), y + ny * (s + 0.75)) - light(p, x + nx * (s - 0.75), y + ny * (s - 0.75)));
            if (g > best) best = g;
            sum += s * g * g * g, weigh += g * g * g;
        }
        if (best < 10) continue;
        where = sum / weigh, x += nx * where, y += ny * where;
        sx += x, sy += y, xx += x * x, xy += x * y, yy += y * y, n++;
    }
    if (n < 6) return false;
    sx /= n, sy /= n, xx = xx / n - sx * sx, xy = xy / n - sx * sy, yy = yy / n - sy * sy;
    double angle = 0.5 * atan2(2 * xy, xx - yy);
    line[0] = -sin(angle), line[1] = cos(angle), line[2] = line[0] * sx + line[1] * sy;
    return true;
}
static bool sharpen(const Photo *p, P2 *c) {
    double l[4][3];
    P2 out[4];
    for (int i = 0; i < 4; i++) if (!edge(p, c[i], c[(i + 1) % 4], l[i])) return false;
    for (int i = 0; i < 4; i++) {
        const double *a = l[(i + 3) % 4], *b = l[i];
        double d = a[0] * b[1] - a[1] * b[0];
        if (fabs(d) < 0.05) return false;
        out[i] = (P2){(a[2] * b[1] - a[1] * b[2]) / d, (a[0] * b[2] - a[2] * b[0]) / d};
        if (fabs(out[i].x - c[i].x) > 6 || fabs(out[i].y - c[i].y) > 6) return false;
    }
    return memcpy(c, out, sizeof out), true;
}
static double cross(P2 a, P2 b, P2 p) { return (b.x - a.x) * (p.y - a.y) - (b.y - a.y) * (p.x - a.x); }

static void try_quad(const Photo *p, P2 *c, double size, double f) {
    /* En el sentido del reloj, como se ve. */
    if (cross(c[0], c[1], c[2]) < 0) { P2 t = c[1]; c[1] = c[3], c[3] = t; }
    double area = 0;
    for (int i = 0; i < 4; i++) {
        P2 a = c[i], b = c[(i + 1) % 4];
        if (cross(a, b, c[(i + 2) % 4]) <= 0 || (a.x - b.x) * (a.x - b.x) + (a.y - b.y) * (a.y - b.y) < 100) return;
        area += a.x * b.y - a.y * b.x;
    }
    if (area < 300 || !sharpen(p, c)) return;
    double h[9], cells[49], low = 255, high = 0;
    P2 sheet[4] = {{0, 0}, {7, 0}, {7, 7}, {0, 7}};
    if (!plane(sheet, c, h)) return;
    for (int i = 0; i < 49; i++) {
        double sum = 0;
        for (int k = 0; k < 9; k++) {
            P2 q = at(h, i % 7 + 0.3 + 0.2 * (k % 3), i / 7 + 0.3 + 0.2 * (k / 3));
            sum += light(p, q.x, q.y);
        }
        cells[i] = sum / 9, low = cells[i] < low ? cells[i] : low, high = cells[i] > high ? cells[i] : high;
    }
    if (high - low < 25) return;
    double cut = (low + high) / 2;
    uint32_t code = 0;
    for (int i = 0; i < 49; i++) {
        int x = i % 7, y = i / 7;
        if (x == 0 || y == 0 || x == 6 || y == 6) { if (cells[i] > cut) return; }
        else if (cells[i] > cut) code |= 1u << ((y - 1) * SIDE + x - 1);
    }
    const uint32_t *all = codes();
    for (int id = 0; id < IDS; id++) {
        uint32_t t = all[id];
        for (int r = 0; r < 4; r++, t = turned(t)) {
            if (apart(t, code) > 2) continue;
            Found *o = &found[found_count];
            o->id = id;
            for (int i = 0; i < 4; i++) o->corner[i] = c[(i + r) % 4];
            P2 seen[4];
            for (int i = 0; i < 4; i++) seen[i] = (P2){o->corner[i].x + 0.5 - p->width / 2.0, o->corner[i].y + 0.5 - p->height / 2.0};
            /* La misma marca vista dos veces, por dentro y por fuera del borde. */
            for (int k = 0; k < found_count; k++) if (found[k].id == id && fabs(found[k].corner[0].x - o->corner[0].x) < 12 && fabs(found[k].corner[0].y - o->corner[0].y) < 12) return;
            if (found_count < MOST - 1 && pose(seen, size, f, o->pose)) found_count++;
            return;
        }
    }
}

/* `angle` es cuánto abre la cámara de arriba a abajo. Entrega cuántas marcas hay. */
static int64_t look(const uint8_t *rgba, int w, int h, double size, double angle) {
    found_count = 0;
    if (!rgba || w < 16 || h < 16) return 0;
    size_t count = (size_t)w * h;
    uint8_t *gray = malloc(count), *dark = calloc(count, 1);
    uint32_t *sums = calloc((size_t)(w + 1) * (h + 1), 4);
    int *todo = malloc(count * sizeof *todo);
    for (size_t i = 0; i < count; i++) gray[i] = (uint8_t)((rgba[i * 4] * 77 + rgba[i * 4 + 1] * 150 + rgba[i * 4 + 2] * 29) >> 8);
    for (int y = 0; y < h; y++)
        for (int x = 0, row = 0; x < w; x++) row += gray[y * w + x], sums[(y + 1) * (w + 1) + x + 1] = sums[y * (w + 1) + x + 1] + (uint32_t)row;
    /* Oscuro comparado con lo que lo rodea: así da igual la sombra de la pieza. */
    int by = (w > h ? w : h) / 24 + 4;
    for (int y = 0; y < h; y++)
        for (int x = 0; x < w; x++) {
            int a = x > by ? x - by : 0, b = y > by ? y - by : 0, c = x + by < w ? x + by : w, d = y + by < h ? y + by : h;
            uint32_t s = sums[d * (w + 1) + c] - sums[b * (w + 1) + c] - sums[d * (w + 1) + a] + sums[b * (w + 1) + a];
            dark[y * w + x] = (uint64_t)gray[y * w + x] * (uint64_t)((c - a) * (d - b)) + (uint64_t)((c - a) * (d - b)) * 7 < s;
        }
    Photo p = {w, h, gray};
    double f = h / 2.0 / tan(angle / 2);
    for (int start = 0; start < (int)count; start++) {
        if (dark[start] != 1) continue;
        /* Una mancha entera, y sus puntas más lejanas. */
        int n = 0, at_ = 0;
        todo[n++] = start, dark[start] = 2;
        double cx = 0, cy = 0;
        while (at_ < n) {
            int i = todo[at_++], x = i % w, y = i / w;
            cx += x, cy += y;
            if (x > 0 && dark[i - 1] == 1) dark[i - 1] = 2, todo[n++] = i - 1;
            if (x < w - 1 && dark[i + 1] == 1) dark[i + 1] = 2, todo[n++] = i + 1;
            if (y > 0 && dark[i - w] == 1) dark[i - w] = 2, todo[n++] = i - w;
            if (y < h - 1 && dark[i + w] == 1) dark[i + w] = 2, todo[n++] = i + w;
        }
        if (n < 120 || n > (int)count / 2) continue;
        cx /= n, cy /= n;
        P2 c[4] = {{cx, cy}, {0, 0}, {0, 0}, {0, 0}};
        for (int turn = 0; turn < 2; turn++) {
            P2 from = c[turn ? 0 : 0], far = from;
            double best = -1;
            if (turn == 1) from = c[0];
            for (int k = 0; k < n; k++) {
                P2 q = {todo[k] % w, todo[k] / w};
                double d = (q.x - from.x) * (q.x - from.x) + (q.y - from.y) * (q.y - from.y);
                if (d > best) best = d, far = q;
            }
            if (turn) c[2] = far;
            else c[0] = far;
        }
        double up = 0, down = 0;
        for (int k = 0; k < n; k++) {
            P2 q = {todo[k] % w, todo[k] / w};
            double d = cross(c[0], c[2], q);
            if (d > up) up = d, c[1] = q;
            if (d < down) down = d, c[3] = q;
        }
        if (up > 0 && down < 0) try_quad(&p, c, size, f);
    }
    free(gray), free(dark), free(sums), free(todo);
    return found_count;
}
int64_t mk_look(const int64_t *colors, int64_t len, int64_t w, int64_t h, double size, double angle) {
    if (w < 1 || h < 1 || len != w * h) return 0;
    uint8_t *p = malloc((size_t)len * 4);
    for (int64_t i = 0; i < len; i++) for (int c = 0; c < 4; c++) p[i * 4 + c] = (uint8_t)(colors[i] >> (24 - c * 8));
    int64_t n = look(p, (int)w, (int)h, size, angle);
    return free(p), n;
}
int64_t mk_look_at(const void *rgba, int64_t w, int64_t h, double size, double angle) { return look(rgba, (int)w, (int)h, size, angle); }
int64_t mk_id(int64_t i) { return found[i].id; }
/* 0 a 7 las esquinas, y de 8 a 19 la matriz por filas. */
double mk_at(int64_t i, int64_t k) { return k < 8 ? k & 1 ? found[i].corner[k / 2].y : found[i].corner[k / 2].x : found[i].pose[k - 8]; }
