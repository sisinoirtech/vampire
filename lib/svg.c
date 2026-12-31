/* Dibujos SVG, que se pueden pintar a cualquier tamaño. */
#include "asset.h"
#include <math.h>
#define NANOSVG_IMPLEMENTATION
#include "third_party/nanosvg.h"
#define NANOSVGRAST_IMPLEMENTATION
#include "third_party/nanosvgrast.h"

static char problem[512];
static uint8_t *painted;
static int painted_w, painted_h;

const char *svg_error(void) { return problem; }

NSVGimage *svg_read(const char *text) {
    size_t len = strlen(text);
    char *copy = malloc(len + 1); /* se escribe encima al leerlo */
    if (!copy) return NULL;
    memcpy(copy, text, len + 1);
    NSVGimage *image = nsvgParse(copy, "px", 96);
    free(copy);
    if (image && (image->width <= 0 || image->height <= 0 || !image->shapes)) nsvgDelete(image), image = NULL;
    if (!image) snprintf(problem, sizeof problem, "esto no es un dibujo SVG que se pueda usar");
    return image;
}
NSVGimage *svg_load(const char *path) {
    size_t len;
    uint8_t *file = asset_read(path, &len);
    if (!file) return snprintf(problem, sizeof problem, "no se pudo leer `%s`", path), NULL;
    char *text = malloc(len + 1);
    if (text) memcpy(text, file, len), text[len] = 0;
    free(file);
    NSVGimage *image = text ? svg_read(text) : NULL;
    free(text);
    if (!image) snprintf(problem, sizeof problem, "`%s` no es un dibujo SVG que se pueda usar", path);
    return image;
}
double svg_size(NSVGimage *image, int64_t what) { return what ? image->height : image->width; }

bool svg_paint(NSVGimage *image, int64_t width, int64_t height, double scale) {
    free(painted), painted = NULL;
    if (width < 1 || height < 1 || width > 8192 || height > 8192) return false;
    static NSVGrasterizer *r;
    if (!r) r = nsvgCreateRasterizer();
    painted = r ? malloc((size_t)width * (size_t)height * 4) : NULL;
    if (!painted) return false;
    painted_w = (int)width, painted_h = (int)height;
    nsvgRasterize(r, image, 0, 0, (float)scale, painted, painted_w, painted_h, painted_w * 4);
    return true;
}
int64_t svg_at(int64_t i) {
    if (!painted || i < 0 || i >= (int64_t)painted_w * painted_h) return 0;
    const uint8_t *p = painted + i * 4;
    return (int64_t)p[0] << 24 | (int64_t)p[1] << 16 | (int64_t)p[2] << 8 | p[3];
}
void svg_free(NSVGimage *image) { nsvgDelete(image); }

/* ---- Los trazos, para usarlos como caminos o figuras ---- */

static NSVGpath *path_at(NSVGimage *image, int64_t n) {
    for (NSVGshape *s = image->shapes; s; s = s->next)
        for (NSVGpath *p = s->paths; p; p = p->next)
            if (n-- == 0) return p;
    return NULL;
}
int64_t svg_paths(NSVGimage *image) {
    int64_t n = 0;
    while (path_at(image, n)) n++;
    return n;
}
/* Cuántos números tiene, y cada uno: x, y de cada punto y de sus manijas. */
int64_t svg_path_size(NSVGimage *image, int64_t n) {
    NSVGpath *p = path_at(image, n);
    return p ? p->npts * 2 : 0;
}
double svg_path_at(NSVGimage *image, int64_t n, int64_t i) {
    NSVGpath *p = path_at(image, n);
    return p && i >= 0 && i < p->npts * 2 ? p->pts[i] : 0;
}
bool svg_path_closed(NSVGimage *image, int64_t n) {
    NSVGpath *p = path_at(image, n);
    return p && p->closed;
}
