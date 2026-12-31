/* Letras de cualquier tipografía TTF u OTF. Cada letra se dibuja una vez y queda
 * en una imagen grande. */
#include "asset.h"
#include <math.h>
#define STBTT_STATIC
#define STB_TRUETYPE_IMPLEMENTATION
#include "third_party/stb_truetype.h"

enum { SIDE = 1024, TABLE = 4096 };

typedef struct { int code, x, y, w, h; float left, top, step; } Glyph;

typedef struct Font {
    struct Font *next;
    uint8_t *file;
    stbtt_fontinfo info;
    float scale, ascent, height;
    Glyph glyphs[TABLE]; /* tabla de dispersión, por el número de la letra */
    int count, x, y, row;
    uint8_t *pixels;
    bool dirty, full;
    int64_t image;
} Font;

static char problem[512];
/* Todas las cargadas; duran lo que dura el programa. */
static Font *fonts;

int64_t vw_image(void *pixels, int64_t width, int64_t height);
void vw_smooth(int64_t id, bool on);
bool vw_replace(int64_t id, const void *pixels, int64_t width);

const char *fnt_error(void) { return problem; }

Font *fnt_load(const char *path, double size) {
    size_t len;
    uint8_t *file = asset_read(path, &len);
    if (!file) return snprintf(problem, sizeof problem, "no se pudo leer `%s`", path), NULL;
    Font *f = calloc(1, sizeof *f);
    /* El archivo dice dónde está cada cosa: se revisa que empiece como debe y que
     * sus tablas caigan adentro. */
    bool ok = f && len > 12 && stbtt_GetNumberOfFonts(file) > 0;
    int at = ok ? stbtt_GetFontOffsetForIndex(file, 0) : -1;
    ok = ok && at >= 0 && (size_t)at + 12 <= len;
    int tables = ok ? file[at + 4] << 8 | file[at + 5] : 0;
    ok = ok && (size_t)at + 12 + (size_t)tables * 16 <= len;
    for (int i = 0; ok && i < tables; i++) {
        const uint8_t *t = file + at + 12 + i * 16;
        uint64_t from = (uint32_t)t[8] << 24 | (uint32_t)t[9] << 16 | (uint32_t)t[10] << 8 | t[11];
        uint64_t size_of = (uint32_t)t[12] << 24 | (uint32_t)t[13] << 16 | (uint32_t)t[14] << 8 | t[15];
        ok = from + size_of <= len;
    }
    ok = ok && stbtt_InitFont(&f->info, file, at);
    if (ok) f->pixels = calloc(SIDE * SIDE, 4);
    if (!ok || !f->pixels) {
        snprintf(problem, sizeof problem, "`%s` no es una tipografía que se pueda usar", path);
        free(file), free(f);
        return NULL;
    }
    f->file = file, f->next = fonts, fonts = f;
    int ascent, descent, gap;
    stbtt_GetFontVMetrics(&f->info, &ascent, &descent, &gap);
    f->scale = stbtt_ScaleForPixelHeight(&f->info, (float)size);
    f->ascent = (float)ascent * f->scale, f->height = (float)(ascent - descent + gap) * f->scale;
    return f;
}

static Glyph *glyph(Font *f, int code) {
    int slot = code % TABLE;
    while (f->glyphs[slot].code && f->glyphs[slot].code != code + 1) slot = (slot + 1) % TABLE;
    Glyph *g = &f->glyphs[slot];
    if (g->code) return g;
    if (f->count >= TABLE - 8) return &f->glyphs[('?') % TABLE];
    int step, left, x0, y0, x1, y1;
    stbtt_GetCodepointHMetrics(&f->info, code, &step, &left);
    stbtt_GetCodepointBitmapBox(&f->info, code, f->scale, f->scale, &x0, &y0, &x1, &y1);
    int w = x1 - x0, h = y1 - y0;
    if (f->x + w + 2 > SIDE) f->x = 0, f->y += f->row + 2, f->row = 0;
    if (w > 0 && h > 0 && w < SIDE && f->y + h + 2 <= SIDE) {
        uint8_t *soft = calloc((size_t)w, (size_t)h);
        if (soft) stbtt_MakeCodepointBitmap(&f->info, soft, w, h, w, f->scale, f->scale, code);
        for (int y = 0; soft && y < h; y++)
            for (int x = 0; x < w; x++) {
                uint8_t *p = f->pixels + ((size_t)(f->y + y) * SIDE + (size_t)(f->x + x)) * 4;
                p[0] = p[1] = p[2] = 255, p[3] = soft[y * w + x];
            }
        free(soft);
        f->dirty = true;
    } else {
        w = h = 0;
    }
    *g = (Glyph){code + 1, f->x, f->y, w, h, (float)x0, (float)y0, (float)step * f->scale};
    f->count++;
    if (w) f->x += w + 2;
    if (h > f->row) f->row = h;
    return g;
}

double fnt_height(Font *f) { return f->height; }
double fnt_ascent(Font *f) { return f->ascent; }
double fnt_kern(Font *f, int64_t a, int64_t b) { return stbtt_GetCodepointKernAdvance(&f->info, (int)a, (int)b) * f->scale; }

/* 0 a 3: lugar en la imagen; 4 y 5: desde dónde se dibuja; 6: cuánto avanza. */
double fnt_glyph(Font *f, int64_t code, int64_t what) {
    Glyph *g = glyph(f, (int)code);
    const double v[7] = {g->x, g->y, g->w, g->h, g->left, g->top, g->step};
    return what >= 0 && what < 7 ? v[what] : 0;
}

/* La imagen con todas las letras pedidas hasta ahora. */
int64_t fnt_image(Font *f) {
    if (!f->image || (f->dirty && !vw_replace(f->image, f->pixels, SIDE))) {
        f->image = vw_image(f->pixels, SIDE, SIDE);
        if (f->image) vw_smooth(f->image, true);
    }
    f->dirty = false;
    return f->image;
}
