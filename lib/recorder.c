/* Graba lo que se ve: MP4 con H.264, o GIF. */
#include <math.h>
#include <stdbool.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
/* Corre números negativos hacia la izquierda, que aquí siempre da lo que espera. */
#ifdef __clang__
#pragma clang attribute push(__attribute__((no_sanitize("undefined"))), apply_to = function)
#endif
#define MINIH264_IMPLEMENTATION
#include "third_party/minih264e.h"
/* Las dos traen partes con el mismo nombre. */
#define bs_t mp4_bits
#define nal_put_esc mp4_put_esc
#define MINIMP4_IMPLEMENTATION
#include "third_party/minimp4.h"
#ifdef __clang__
#pragma clang attribute pop
#endif
#undef bs_t
#undef nal_put_esc

#ifdef _WIN32
#include <malloc.h>
#define aligned_alloc(by, size) _aligned_malloc(size, by)
#define aligned_free _aligned_free
#else
#define aligned_free free
#endif

int64_t vw_shot(void);
const uint8_t *vw_shot_data(int *w, int *h);

typedef struct {
    FILE *file;
    bool gif, failed;
    /* Lo que mide el video, y cada cuánto va un cuadro. */
    int width, height, most, quality;
    double rate, spent;
    int64_t frames;
    uint8_t *small;
    /* MP4. */
    H264E_persist_t *encoder;
    H264E_scratch_t *scratch;
    H264E_io_yuv_t planes;
    uint8_t *yuv;
    MP4E_mux_t *box;
    mp4_h26x_writer_t writer;
    /* GIF. */
    uint8_t *before, *picked;
} Recorder;

static char problem[300];
const char *rec_problem(void) { return problem; }

static int store(int64_t at, const void *data, size_t size, void *token) {
    Recorder *r = token;
    if (fseek(r->file, (long)at, SEEK_SET) || fwrite(data, 1, size, r->file) != size) r->failed = true;
    return r->failed;
}

void *rec_open(const char *path, bool gif, double rate, int64_t most, int64_t quality) {
    FILE *f = fopen(path, "wb");
    if (!f) return snprintf(problem, sizeof problem, "no se pudo crear `%s`", path), NULL;
    Recorder *r = calloc(1, sizeof *r);
    r->file = f, r->gif = gif, r->rate = rate, r->most = (int)most, r->quality = (int)quality;
    return r;
}

/* ---- GIF ---- */

static void two(FILE *f, int n) { fputc(n & 255, f), fputc(n >> 8 & 255, f); }

/* Achica los colores a 255: parte una y otra vez la caja que más varía. */
typedef struct { int from, count; } Box;
typedef struct { uint16_t color; uint32_t times; } Tone;
static int side;
static int by_side(const void *a, const void *b) { return ((const Tone *)a)->color >> side * 5 & 31 ? (int)(((const Tone *)a)->color >> side * 5 & 31) - (int)(((const Tone *)b)->color >> side * 5 & 31) : -(int)(((const Tone *)b)->color >> side * 5 & 31); }
static int palette_of(const uint8_t *p, const uint8_t *before, int count, uint8_t (*out)[3]) {
    uint32_t *times = calloc(32768, 4);
    Tone *tones = malloc(32768 * sizeof *tones);
    int n = 0, boxes = 1;
    for (int i = 0; i < count; i++)
        if (!before || memcmp(p + i * 4, before + i * 4, 3)) times[(p[i * 4] >> 3) << 10 | (p[i * 4 + 1] >> 3) << 5 | p[i * 4 + 2] >> 3]++;
    for (int i = 0; i < 32768; i++) if (times[i]) tones[n].color = (uint16_t)i, tones[n++].times = times[i];
    Box all[255] = {{0, n}};
    while (boxes < 255) {
        int best = -1, best_side = 0;
        double worst = 0;
        for (int b = 0; b < boxes; b++) {
            if (all[b].count < 2) continue;
            for (int s = 0; s < 3; s++) {
                int low = 31, high = 0;
                double whole = 0;
                for (int i = 0; i < all[b].count; i++) {
                    int v = tones[all[b].from + i].color >> s * 5 & 31;
                    low = v < low ? v : low, high = v > high ? v : high, whole += tones[all[b].from + i].times;
                }
                /* El verde se nota más, y lo que ocupa más pantalla también. */
                double score = (high - low) * (s == 1 ? 1.3 : s == 2 ? 1 : 0.8) * sqrt(sqrt(whole));
                if (high > low && score > worst) worst = score, best = b, best_side = s;
            }
        }
        if (best < 0) break;
        side = best_side;
        Tone *t = tones + all[best].from;
        qsort(t, (size_t)all[best].count, sizeof *t, by_side);
        double whole = 0, sum = 0;
        for (int i = 0; i < all[best].count; i++) whole += t[i].times;
        int cut = 1;
        for (int i = 0; i < all[best].count - 1; i++) {
            sum += t[i].times, cut = i + 1;
            if (sum >= whole / 2) break;
        }
        all[boxes].from = all[best].from + cut, all[boxes++].count = all[best].count - cut, all[best].count = cut;
    }
    for (int b = 0; b < boxes; b++) {
        double sum[3] = {0}, whole = 0;
        for (int i = 0; i < all[b].count; i++) {
            Tone t = tones[all[b].from + i];
            whole += t.times;
            for (int s = 0; s < 3; s++) sum[2 - s] += (double)t.times * (t.color >> s * 5 & 31);
        }
        for (int s = 0; s < 3; s++) out[b][s] = (uint8_t)(whole ? sum[s] / whole * 255 / 31 + 0.5 : 0);
    }
    free(times), free(tones);
    return boxes;
}

typedef struct { FILE *file; uint32_t bits; int count; uint8_t block[255]; int used; } Bits;
static void put_bits(Bits *b, int code, int size) {
    b->bits |= (uint32_t)code << b->count, b->count += size;
    while (b->count >= 8) {
        b->block[b->used++] = (uint8_t)b->bits, b->bits >>= 8, b->count -= 8;
        if (b->used == 255) fputc(255, b->file), fwrite(b->block, 1, 255, b->file), b->used = 0;
    }
}
static void squeeze(FILE *f, const uint8_t *p, int count) {
    static int16_t next[4096][256];
    Bits b = {.file = f};
    int size = 9, last = 257, now = p[0];
    fputc(8, f);
    memset(next, 0, sizeof next);
    put_bits(&b, 256, size);
    for (int i = 1; i < count; i++) {
        if (next[now][p[i]]) { now = next[now][p[i]]; continue; }
        put_bits(&b, now, size);
        if (last < 4095) {
            next[now][p[i]] = (int16_t)++last;
            if (last >= 1 << size && size < 12) size++;
        } else {
            put_bits(&b, 256, size);
            memset(next, 0, sizeof next), size = 9, last = 257;
        }
        now = p[i];
    }
    put_bits(&b, now, size), put_bits(&b, 257, size);
    if (b.count) put_bits(&b, 0, 8 - b.count);
    if (b.used) fputc(b.used, f), fwrite(b.block, 1, (size_t)b.used, f);
    fputc(0, f);
}
static void add_gif(Recorder *r, const uint8_t *p) {
    static const uint8_t bayer[16] = {0, 8, 2, 10, 12, 4, 14, 6, 3, 11, 1, 9, 15, 7, 13, 5};
    int count = r->width * r->height;
    uint8_t colors[256][3] = {{0}};
    if (!r->frames) {
        fwrite("GIF89a", 1, 6, r->file), two(r->file, r->width), two(r->file, r->height), fwrite("\x70\0\0", 1, 3, r->file);
        fwrite("\x21\xff\x0bNETSCAPE2.0\x03\x01\0\0\0", 1, 19, r->file);
        r->before = malloc((size_t)count * 4), r->picked = malloc((size_t)count);
    }
    int n = palette_of(p, r->frames ? r->before : NULL, count, colors);
    int16_t *near = malloc(32768 * sizeof *near);
    memset(near, -1, 32768 * sizeof *near);
    /* Lo que no cambió queda transparente: así pesa mucho menos. */
    for (int i = 0; i < count; i++) {
        const uint8_t *c = p + i * 4;
        if (r->frames && !memcmp(c, r->before + i * 4, 3)) { r->picked[i] = 255; continue; }
        /* Una trama suave disimula los escalones. */
        int push = n > 200 ? (bayer[(i % r->width & 3) + (i / r->width & 3) * 4] - 8) / 2 : 0, v[3];
        for (int s = 0; s < 3; s++) v[s] = c[s] + push < 0 ? 0 : c[s] + push > 255 ? 255 : c[s] + push;
        int key = (v[0] >> 3) << 10 | (v[1] >> 3) << 5 | v[2] >> 3;
        if (near[key] < 0) {
            int best = 1 << 30;
            for (int k = 0; k < n; k++) {
                int a = colors[k][0] - v[0], d = colors[k][1] - v[1], e = colors[k][2] - v[2], gap = a * a * 3 + d * d * 6 + e * e * 2;
                if (gap < best) best = gap, near[key] = (int16_t)k;
            }
        }
        r->picked[i] = (uint8_t)near[key];
    }
    free(near);
    /* El tiempo va en centésimas: lo que sobra pasa al que sigue. */
    r->spent += 100 / r->rate;
    int wait = (int)r->spent;
    r->spent -= wait;
    fwrite("\x21\xf9\x04\x05", 1, 4, r->file), two(r->file, wait), fwrite("\xff\0", 1, 2, r->file);
    fputc(0x2c, r->file), two(r->file, 0), two(r->file, 0), two(r->file, r->width), two(r->file, r->height), fputc(0x87, r->file);
    fwrite(colors, 1, 768, r->file);
    squeeze(r->file, r->picked, count);
    memcpy(r->before, p, (size_t)count * 4);
}

/* ---- MP4 ---- */

static bool start_mp4(Recorder *r) {
    H264E_create_param_t c = {0};
    int keep = 0, work = 0;
    c.width = (r->width + 15) & ~15, c.height = (r->height + 15) & ~15, c.gop = (int)(r->rate * 2 + 0.5), c.max_threads = 0;
    c.const_input_flag = 1, c.enableNEON = 1, c.vbv_size_bytes = 0;
    if (H264E_sizeof(&c, &keep, &work)) return false;
    r->encoder = aligned_alloc(64, ((size_t)keep + 63) & ~(size_t)63), r->scratch = aligned_alloc(64, ((size_t)work + 63) & ~(size_t)63);
    size_t luma = (size_t)c.width * c.height;
    r->yuv = calloc(luma * 3 / 2 + 64, 1);
    if (!r->encoder || !r->scratch || !r->yuv || H264E_init(r->encoder, &c)) return false;
    r->planes.yuv[0] = r->yuv, r->planes.yuv[1] = r->yuv + luma, r->planes.yuv[2] = r->yuv + luma + luma / 4;
    r->planes.stride[0] = c.width, r->planes.stride[1] = r->planes.stride[2] = c.width / 2;
    r->box = MP4E_open(0, 0, r, store);
    return r->box && !mp4_h26x_write_init(&r->writer, r->box, r->width, r->height, 0);
}
static void add_mp4(Recorder *r, const uint8_t *p) {
    int w = r->planes.stride[0], h = (r->height + 15) & ~15;
    for (int y = 0; y < h; y++)
        for (int x = 0; x < w; x++) {
            const uint8_t *c = p + ((size_t)(y < r->height ? y : r->height - 1) * r->width + (x < r->width ? x : r->width - 1)) * 4;
            r->planes.yuv[0][y * w + x] = (uint8_t)((66 * c[0] + 129 * c[1] + 25 * c[2] + 4224) >> 8);
        }
    for (int y = 0; y < h / 2; y++)
        for (int x = 0; x < w / 2; x++) {
            int sum[3] = {0};
            for (int k = 0; k < 4; k++) {
                int px = x * 2 + (k & 1), py = y * 2 + (k >> 1);
                const uint8_t *c = p + ((size_t)(py < r->height ? py : r->height - 1) * r->width + (px < r->width ? px : r->width - 1)) * 4;
                for (int s = 0; s < 3; s++) sum[s] += c[s];
            }
            r->planes.yuv[1][y * (w / 2) + x] = (uint8_t)((-38 * sum[0] - 74 * sum[1] + 112 * sum[2] + 131584) >> 10);
            r->planes.yuv[2][y * (w / 2) + x] = (uint8_t)((112 * sum[0] - 94 * sum[1] - 18 * sum[2] + 131584) >> 10);
        }
    H264E_run_param_t run = {0};
    /* `quality` de 1 a 100: la escala de H.264 va al revés, de 51 a 10. */
    run.encode_speed = 6, run.qp_min = run.qp_max = 46 - r->quality * 34 / 100;
    uint8_t *data;
    int size;
    if (H264E_encode(r->encoder, r->scratch, &run, &r->planes, &data, &size)) { r->failed = true; return; }
    unsigned from = (unsigned)((double)r->frames * 90000 / r->rate + 0.5), to = (unsigned)((double)(r->frames + 1) * 90000 / r->rate + 0.5);
    if (mp4_h26x_write_nal(&r->writer, data, size, to - from)) r->failed = true;
}

/* Un cuadro, en RGBA. Se achica si es más ancho que lo pedido. */
static bool add(Recorder *r, const uint8_t *p, int w, int h) {
    if (r->failed) return false;
    if (!r->frames) {
        int by = r->most > 0 && w > r->most ? (w + r->most - 1) / r->most : 1;
        r->width = w / by, r->height = h / by;
        /* H.264 guarda el color cada dos puntos. */
        if (!r->gif) r->width &= ~1, r->height &= ~1;
        if (r->width < 2 || r->height < 2) return r->failed = true, false;
        r->small = malloc((size_t)r->width * r->height * 4);
        if (!r->small || (!r->gif && !start_mp4(r))) return r->failed = true, snprintf(problem, sizeof problem, "no se pudo preparar el video de %d por %d", r->width, r->height), false;
    }
    /* La ventana cambió de tamaño: se estira al del comienzo. */
    for (int y = 0; y < r->height; y++)
        for (int x = 0; x < r->width; x++) {
            int x0 = (int)((int64_t)x * w / r->width), x1 = (int)((int64_t)(x + 1) * w / r->width), y0 = (int)((int64_t)y * h / r->height), y1 = (int)((int64_t)(y + 1) * h / r->height), n = 0, sum[3] = {0};
            if (x1 <= x0) x1 = x0 + 1;
            if (y1 <= y0) y1 = y0 + 1;
            for (int b = y0; b < y1; b++)
                for (int a = x0; a < x1; a++, n++)
                    for (int s = 0; s < 3; s++) sum[s] += p[((size_t)b * w + a) * 4 + s];
            uint8_t *o = r->small + ((size_t)y * r->width + x) * 4;
            for (int s = 0; s < 3; s++) o[s] = (uint8_t)(sum[s] / n);
            o[3] = 255;
        }
    r->gif ? add_gif(r, r->small) : add_mp4(r, r->small);
    if (r->gif && ferror(r->file)) r->failed = true;
    r->frames++;
    return !r->failed;
}
/* Lo que se ve en la ventana. */
bool rec_shot(void *recorder) {
    int w, h;
    if (!vw_shot()) return false;
    const uint8_t *p = vw_shot_data(&w, &h);
    return add(recorder, p, w, h);
}
/* Un dibujo: colores 0xRRGGBBAA. */
bool rec_picture(void *recorder, const int64_t *colors, int64_t len, int64_t w, int64_t h) {
    if (w < 1 || h < 1 || len != w * h) return false;
    uint8_t *p = malloc((size_t)len * 4);
    for (int64_t i = 0; i < len; i++) for (int c = 0; c < 4; c++) p[i * 4 + c] = (uint8_t)(colors[i] >> (24 - c * 8));
    bool ok = add(recorder, p, (int)w, (int)h);
    return free(p), ok;
}
bool rec_close(void *recorder) {
    Recorder *r = recorder;
    bool ok = !r->failed && r->frames;
    if (r->gif) fputc(0x3b, r->file);
    if (r->box) ok &= !MP4E_close(r->box), mp4_h26x_write_close(&r->writer);
    ok &= !ferror(r->file), ok &= !fclose(r->file);
    if (!ok && !*problem) snprintf(problem, sizeof problem, r->frames ? "no se pudo escribir el video: ¿queda espacio en el disco?" : "no se grabó ningún cuadro");
    free(r->small), aligned_free(r->encoder), aligned_free(r->scratch), free(r->yuv), free(r->before), free(r->picked), free(r);
    return ok;
}
