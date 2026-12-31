/* Letras de cualquier tipografía TTF u OTF. Cada letra se dibuja una vez y queda
 * en una imagen grande. */
#include "asset.h"
#include <math.h>
#define STBTT_STATIC
#define STB_TRUETYPE_IMPLEMENTATION
#include "third_party/stb_truetype.h"

#define STBI_NO_STDIO
#define STBI_ONLY_PNG
#define STB_IMAGE_STATIC
#define STB_IMAGE_IMPLEMENTATION
#include "third_party/stb_image.h"

enum { SIDE = 1024, PAGES = 32, BACKUPS = 8 };

typedef struct { int code, x, y, w, h, page; float left, top, step, draw; bool colored; } Glyph;

/* Una hoja con letras ya dibujadas. */
typedef struct { uint8_t *pixels; int x, y, row; bool dirty; int64_t image; } Page;

/* Un archivo de letras, compartido por todos los tamaños que se usen de él. */
typedef struct {
    uint8_t *data;
    size_t len;
    stbtt_fontinfo info;
    /* Tablas de dibujos de colores: emojis. */
    uint32_t colr, cpal, cbdt, cblc, sbix;
    bool flat; /* solo tiene imágenes, sin contornos */
} Face;

typedef struct Font {
    struct Font *next;
    Face *face;
    /* Dónde buscar las letras que le faltan. */
    Face *backup[BACKUPS];
    int backups;
    double size;
    float scale, ascent, height;
    Glyph *glyphs; /* tabla de dispersión, por el número de la letra */
    int room, count;
    Page pages[PAGES];
    int used;
} Font;

static char problem[512];
/* Todas las cargadas; duran lo que dura el programa. */
static Font *fonts;

int64_t vw_image(void *pixels, int64_t width, int64_t height);
void vw_smooth(int64_t id, bool on);
bool vw_replace(int64_t id, const void *pixels, int64_t width);

const char *fnt_error(void) { return problem; }

static uint32_t be(const uint8_t *p, int n) {
    uint32_t v = 0;
    while (n--) v = v << 8 | *p++;
    return v;
}
static uint32_t table(Face *f, int at, const char *name) {
    int n = (int)be(f->data + at + 4, 2);
    for (int i = 0; i < n; i++) {
        const uint8_t *t = f->data + at + 12 + i * 16;
        if (!memcmp(t, name, 4)) return be(t + 8, 4);
    }
    return 0;
}

/* stb_truetype no abre las que solo traen imágenes: se completa lo que le falta. */
static bool only_pictures(Face *f, int at) {
    stbtt_fontinfo *n = &f->info;
    uint32_t map = table(f, at, "cmap"), max = table(f, at, "maxp");
    if (!(f->cbdt || f->sbix) || !map || !max || !n->hhea || !n->hmtx || map + 4 > f->len) return false;
    n->numGlyphs = (int)be(f->data + max + 4, 2);
    int count = (int)be(f->data + map + 2, 2);
    for (int i = 0; i < count && map + 4 + (uint32_t)(i + 1) * 8 <= f->len; i++) {
        const uint8_t *e = f->data + map + 4 + i * 8;
        uint32_t kind = be(e, 2), sort = be(e + 2, 2);
        if ((kind == 3 && (sort == 1 || sort == 10)) || kind == 0) n->index_map = (int)(map + be(e + 4, 4));
        if (kind == 3 && sort == 10) break;
    }
    return f->flat = n->index_map != 0;
}

static Face *face(const char *path) {
    size_t len;
    uint8_t *file = asset_read(path, &len);
    if (!file) return snprintf(problem, sizeof problem, "no se pudo leer `%s`", path), NULL;
    Face *f = calloc(1, sizeof *f);
    /* El archivo dice dónde está cada cosa: se revisa que empiece como debe y que
     * sus tablas caigan adentro. */
    bool ok = f && len > 12 && stbtt_GetNumberOfFonts(file) > 0;
    int at = ok ? stbtt_GetFontOffsetForIndex(file, 0) : -1;
    ok = ok && at >= 0 && (size_t)at + 12 <= len;
    int tables = ok ? file[at + 4] << 8 | file[at + 5] : 0;
    ok = ok && (size_t)at + 12 + (size_t)tables * 16 <= len;
    for (int i = 0; ok && i < tables; i++) {
        const uint8_t *t = file + at + 12 + i * 16;
        ok = (uint64_t)be(t + 8, 4) + be(t + 12, 4) <= len;
    }
    if (ok) f->data = file, f->len = len;
    if (ok) {
        f->colr = table(f, at, "COLR"), f->cpal = table(f, at, "CPAL");
        f->cbdt = table(f, at, "CBDT"), f->cblc = table(f, at, "CBLC"), f->sbix = table(f, at, "sbix");
    }
    ok = ok && (stbtt_InitFont(&f->info, file, at) || only_pictures(f, at));
    if (!ok) {
        snprintf(problem, sizeof problem, "`%s` no es una tipografía que se pueda usar", path);
        free(file), free(f);
        return NULL;
    }
    return f;
}

static Font *sized(Face *face, double size) {
    Font *f = calloc(1, sizeof *f);
    if (!f || !(f->glyphs = calloc(512, sizeof *f->glyphs))) {
        free(f);
        return snprintf(problem, sizeof problem, "no queda memoria para las letras"), NULL;
    }
    f->room = 512, f->face = face, f->size = size;
    f->next = fonts, fonts = f;
    int ascent, descent, gap;
    stbtt_GetFontVMetrics(&face->info, &ascent, &descent, &gap);
    f->scale = stbtt_ScaleForPixelHeight(&face->info, (float)size);
    f->ascent = (float)ascent * f->scale, f->height = (float)(ascent - descent + gap) * f->scale;
    return f;
}

Font *fnt_load(const char *path, double size) {
    Face *f = face(path);
    return f ? sized(f, size) : NULL;
}

/* La misma tipografía en otro tamaño, sin leer el archivo de nuevo. */
Font *fnt_sized(Font *from, double size) {
    for (Font *f = fonts; f; f = f->next)
        if (f->face == from->face && f->size == size && f->backups == from->backups && !memcmp(f->backup, from->backup, sizeof f->backup)) return f;
    Font *f = sized(from->face, size);
    if (f) memcpy(f->backup, from->backup, sizeof f->backup), f->backups = from->backups;
    return f;
}

/* Agrega otro archivo donde buscar las letras que falten. */
bool fnt_backup(Font *f, const char *path) {
    if (f->backups == BACKUPS) return snprintf(problem, sizeof problem, "una tipografía acepta hasta %d de respaldo", BACKUPS), false;
    Face *extra = face(path);
    if (!extra) return false;
    f->backup[f->backups++] = extra;
    /* Las que se dibujaron como faltantes se buscan de nuevo. */
    memset(f->glyphs, 0, (size_t)f->room * sizeof *f->glyphs), f->count = 0;
    return true;
}

bool fnt_has(Font *f, int64_t code) {
    if (stbtt_FindGlyphIndex(&f->face->info, (int)code)) return true;
    for (int i = 0; i < f->backups; i++)
        if (stbtt_FindGlyphIndex(&f->backup[i]->info, (int)code)) return true;
    return false;
}

/* ---- Letras de colores ---- */

/* Un emoji guardado como imagen PNG. Entrega el PNG y su largo. */
static const uint8_t *picture(Face *f, int glyph, uint32_t *len, int *ppem) {
    const uint8_t *d = f->data, *end = f->data + f->len;
    if (f->sbix && f->sbix + 8 <= f->len) {
        const uint8_t *t = d + f->sbix;
        uint32_t n = be(t + 4, 4), best = 0;
        if (n > 64 || t + 8 + n * 4 > end) return NULL;
        for (uint32_t i = 0; i < n; i++) {
            uint32_t at = be(t + 8 + i * 4, 4);
            if (t + at + 4 > end) return NULL;
            int p = (int)be(t + at, 2);
            if (p > *ppem) *ppem = p, best = at;
        }
        const uint8_t *s = t + best, *entry = s + 4 + glyph * 4;
        if (!best || entry + 8 > end) return NULL;
        uint32_t from = be(entry, 4), to = be(entry + 4, 4);
        if (to <= from + 8 || s + to > end || memcmp(s + from + 4, "png ", 4)) return NULL;
        return *len = to - from - 8, s + from + 8;
    }
    if (!f->cblc || !f->cbdt || f->cblc + 8 > f->len) return NULL;
    const uint8_t *t = d + f->cblc;
    uint32_t sizes = be(t + 4, 4);
    for (uint32_t i = 0; i < sizes && t + 8 + (i + 1) * 48 <= end; i++) {
        const uint8_t *s = t + 8 + i * 48, *list = t + be(s, 4);
        uint32_t n = be(s + 8, 4);
        *ppem = s[45];
        for (uint32_t k = 0; k < n && list + (k + 1) * 8 <= end; k++) {
            int first = (int)be(list + k * 8, 2), last = (int)be(list + k * 8 + 2, 2);
            if (glyph < first || glyph > last) continue;
            const uint8_t *sub = list + be(list + k * 8 + 4, 4);
            if (sub + 8 > end) return NULL;
            int kind = (int)be(sub, 2), format = (int)be(sub + 2, 2);
            uint32_t base = f->cbdt + be(sub + 4, 4), from = 0;
            if (kind == 1 && sub + 8 + (glyph - first + 2) * 4 <= end) from = be(sub + 8 + (glyph - first) * 4, 4);
            else if (kind == 3 && sub + 8 + (glyph - first + 2) * 2 <= end) from = be(sub + 8 + (glyph - first) * 2, 2);
            else return NULL;
            uint32_t skip = format == 17 ? 5 : format == 18 ? 8 : format == 19 ? 0 : 99;
            if (skip == 99 || (uint64_t)base + from + skip + 4 > f->len) return NULL;
            const uint8_t *p = d + base + from + skip;
            *len = be(p, 4);
            return p + 4 + *len <= end ? p + 4 : NULL;
        }
    }
    return NULL;
}

/* Un emoji hecho de letras de un solo color, una encima de otra. */
static bool layered(Face *f, int glyph, float scale, uint8_t *out, int w, int h, int x0, int y0) {
    if (!f->colr || !f->cpal || f->colr + 14 > f->len || f->cpal + 12 > f->len) return false;
    const uint8_t *c = f->data + f->colr, *p = f->data + f->cpal, *end = f->data + f->len;
    int n = (int)be(c + 2, 2);
    const uint8_t *base = c + be(c + 4, 4), *layer = c + be(c + 8, 4), *colors = p + be(p + 8, 4);
    if (base + n * 6 > end) return false;
    for (int low = 0, high = n - 1; low <= high;) {
        int mid = (low + high) / 2, g = (int)be(base + mid * 6, 2);
        if (g < glyph) { low = mid + 1; continue; }
        if (g > glyph) { high = mid - 1; continue; }
        int first = (int)be(base + mid * 6 + 2, 2), count = (int)be(base + mid * 6 + 4, 2);
        if (layer + (first + count) * 4 > end) return false;
        uint8_t *soft = out ? malloc((size_t)w * (size_t)h) : NULL;
        for (int i = 0; soft && i < count; i++) {
            const uint8_t *l = layer + (first + i) * 4;
            int which = (int)be(l + 2, 2);
            uint8_t ink[4] = {0, 0, 0, 255}; /* azul, verde, rojo, opacidad */
            if (which != 0xFFFF && colors + which * 4 + 4 <= end) memcpy(ink, colors + which * 4, 4);
            int lx, ly, rx, ry;
            stbtt_GetGlyphBitmapBox(&f->info, (int)be(l, 2), scale, scale, &lx, &ly, &rx, &ry);
            int lw = rx - lx, lh = ry - ly;
            if (lw <= 0 || lh <= 0 || lw > w || lh > h) continue;
            memset(soft, 0, (size_t)w * (size_t)h);
            stbtt_MakeGlyphBitmap(&f->info, soft, lw, lh, w, scale, scale, (int)be(l, 2));
            for (int y = 0; y < lh; y++)
                for (int x = 0; x < lw; x++) {
                    int tx = x + lx - x0, ty = y + ly - y0;
                    if (tx < 0 || ty < 0 || tx >= w || ty >= h) continue;
                    uint8_t *q = out + ((size_t)ty * (size_t)w + (size_t)tx) * 4;
                    int a = soft[y * w + x] * ink[3] / 255, under = q[3] * (255 - a) / 255, all = a + under;
                    if (!all) continue;
                    for (int k = 0; k < 3; k++) q[k] = (uint8_t)((ink[2 - k] * a + q[k] * under) / all);
                    q[3] = (uint8_t)all;
                }
        }
        free(soft);
        return true;
    }
    return false;
}

/* Un lugar libre en las hojas. */
static Page *space(Font *f, int w, int h) {
    if (w + 2 > SIDE || h + 2 > SIDE) return NULL;
    while (true) {
        if (f->used) {
            Page *p = &f->pages[f->used - 1];
            if (p->x + w + 2 > SIDE) p->x = 0, p->y += p->row + 2, p->row = 0;
            if (p->y + h + 2 <= SIDE) return p;
        }
        if (f->used == PAGES || !(f->pages[f->used].pixels = calloc(SIDE * SIDE, 4))) return NULL;
        f->used++;
    }
}

static Glyph *slot(Glyph *all, int room, int code) {
    int i = (int)((unsigned)code * 2654435761u % (unsigned)room);
    while (all[i].code && all[i].code != code + 1) i = (i + 1) % room;
    return &all[i];
}

static Glyph *glyph(Font *f, int code) {
    Glyph *g = slot(f->glyphs, f->room, code);
    if (g->code) return g;
    if (f->count * 3 > f->room * 2) {
        Glyph *more = calloc((size_t)f->room * 2, sizeof *more);
        if (!more) return g;
        for (int i = 0; i < f->room; i++)
            if (f->glyphs[i].code) *slot(more, f->room * 2, f->glyphs[i].code - 1) = f->glyphs[i];
        free(f->glyphs);
        f->glyphs = more, f->room *= 2;
        g = slot(f->glyphs, f->room, code);
    }
    /* La primera tipografía que tenga la letra. */
    Face *face = f->face;
    int index = stbtt_FindGlyphIndex(&face->info, code);
    for (int i = 0; !index && i < f->backups; i++)
        if ((index = stbtt_FindGlyphIndex(&f->backup[i]->info, code))) face = f->backup[i];
    if (!index) face = f->face;
    float scale = face == f->face ? f->scale : stbtt_ScaleForPixelHeight(&face->info, (float)f->size);
    int step, left, x0 = 0, y0 = 0, x1 = 0, y1 = 0;
    stbtt_GetGlyphHMetrics(&face->info, index, &step, &left);
    Glyph made = {.code = code + 1, .step = (float)step * scale, .draw = 1};
    uint8_t *pixels = NULL;
    int w = 0, h = 0, ppem = 0;
    uint32_t len = 0;
    const uint8_t *png = index ? picture(face, index, &len, &ppem) : NULL;
    if (png && len < INT32_MAX) {
        int channels;
        pixels = stbi_load_from_memory(png, (int)len, &w, &h, &channels, 4);
        if (pixels && h > 0) {
            made.draw = (float)f->size / (float)h, made.colored = true;
            made.top = -f->ascent, made.step = made.step > 0 ? made.step : (float)w * made.draw;
        }
    } else if (!face->flat) {
        stbtt_GetGlyphBitmapBox(&face->info, index, scale, scale, &x0, &y0, &x1, &y1);
        w = x1 - x0, h = y1 - y0;
        if (layered(face, index, scale, NULL, 0, 0, 0, 0)) {
            /* El recuadro de la letra base no cubre sus capas. */
            x0 = 0, y0 = (int)-f->ascent, w = (int)made.step + 2, h = (int)f->size + 2;
            if (w > 0 && h > 0 && (pixels = calloc((size_t)w * (size_t)h, 4))) made.colored = layered(face, index, scale, pixels, w, h, x0, y0);
        } else if (w > 0 && h > 0 && (pixels = malloc((size_t)w * (size_t)h * 4))) {
            uint8_t *soft = calloc((size_t)w, (size_t)h);
            if (soft) stbtt_MakeGlyphBitmap(&face->info, soft, w, h, w, scale, scale, index);
            for (int i = 0; i < w * h; i++) pixels[i * 4] = pixels[i * 4 + 1] = pixels[i * 4 + 2] = 255, pixels[i * 4 + 3] = soft ? soft[i] : 0;
            free(soft);
        }
        made.left = (float)x0, made.top = (float)y0;
    }
    Page *page = pixels && w > 0 && h > 0 ? space(f, w, h) : NULL;
    if (page) {
        for (int y = 0; y < h; y++) memcpy(page->pixels + ((size_t)(page->y + y) * SIDE + (size_t)page->x) * 4, pixels + (size_t)y * (size_t)w * 4, (size_t)w * 4);
        made.x = page->x, made.y = page->y, made.w = w, made.h = h, made.page = (int)(page - f->pages);
        page->x += w + 2, page->dirty = true;
        if (h > page->row) page->row = h;
    }
    free(pixels);
    *g = made;
    f->count++;
    return g;
}

double fnt_height(Font *f) { return f->height; }
double fnt_ascent(Font *f) { return f->ascent; }
double fnt_kern(Font *f, int64_t a, int64_t b) { return stbtt_GetCodepointKernAdvance(&f->face->info, (int)a, (int)b) * f->scale; }

/* 0 a 3: lugar en su hoja; 4 y 5: desde dónde se dibuja; 6: cuánto avanza; 7: su
 * hoja; 8: cuánto se agranda; 9: si ya trae sus colores. */
double fnt_glyph(Font *f, int64_t code, int64_t what) {
    Glyph *g = glyph(f, (int)code);
    const double v[10] = {g->x, g->y, g->w, g->h, g->left, g->top, g->step, g->page, g->draw, g->colored};
    return what >= 0 && what < 10 ? v[what] : 0;
}

/* La imagen de una hoja, con todas las letras pedidas hasta ahora. */
int64_t fnt_image(Font *f, int64_t n) {
    if (n < 0 || n >= f->used) return 0;
    Page *p = &f->pages[n];
    if (!p->image || (p->dirty && !vw_replace(p->image, p->pixels, SIDE))) {
        p->image = vw_image(p->pixels, SIDE, SIDE);
        if (p->image) vw_smooth(p->image, true);
    }
    p->dirty = false;
    return p->image;
}

/* El contorno de una letra, en partes de su alto: tipo, x, y, y los puntos de control.
 * Entrega cuántos tramos tiene; cada uno se pide con `fnt_outline_at`. */
static stbtt_vertex *outline;
static int outline_len;
static float outline_scale;
int64_t fnt_outline(Font *f, int64_t code) {
    if (outline) stbtt_FreeShape(&f->face->info, outline), outline = NULL;
    Face *face = f->face;
    int index = stbtt_FindGlyphIndex(&face->info, (int)code);
    for (int i = 0; !index && i < f->backups; i++)
        if ((index = stbtt_FindGlyphIndex(&f->backup[i]->info, (int)code))) face = f->backup[i];
    outline_scale = stbtt_ScaleForPixelHeight(&face->info, 1);
    outline_len = face->flat ? 0 : stbtt_GetGlyphShape(&face->info, index, &outline);
    return outline_len;
}
double fnt_outline_at(int64_t i, int64_t what) {
    if (i < 0 || i >= outline_len) return 0;
    stbtt_vertex v = outline[i];
    const double all[7] = {v.type, v.x, v.y, v.cx, v.cy, v.cx1, v.cy1};
    return what == 0 ? all[0] : what < 7 ? all[what] * outline_scale : 0;
}
