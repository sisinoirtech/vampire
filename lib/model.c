/* Los números que guarda un archivo glTF, para `model3d`. */
#include "asset.h"

typedef struct { uint8_t *file, *data; size_t file_len, data_len; char *json; } File;

static _Thread_local char problem[512];
const char *mdl_problem(void) { return problem; }

static uint32_t word(const uint8_t *p) { return p[0] | (uint32_t)p[1] << 8 | (uint32_t)p[2] << 16 | (uint32_t)p[3] << 24; }

void mdl_free(File *f) {
    if (f->data && (f->data < f->file || f->data > f->file + f->file_len)) free(f->data);
    free(f->file), free(f->json), free(f);
}

/* Un `.glb`, con todo junto, o un `.gltf`, que nombra otros archivos. */
File *mdl_open(const char *path) {
    File *f = calloc(1, sizeof *f);
    if (!f) return NULL;
    f->file = asset_read(path, &f->file_len);
    if (!f->file) return snprintf(problem, sizeof problem, "no se pudo leer `%s`", path), free(f), NULL;
    const uint8_t *text = f->file;
    size_t len = f->file_len;
    if (len >= 20 && memcmp(f->file, "glTF", 4) == 0) {
        size_t size = word(f->file + 12);
        if (word(f->file + 4) != 2 || size > len - 20) return snprintf(problem, sizeof problem, "`%s` está dañado o es de otra versión", path), mdl_free(f), NULL;
        text = f->file + 20;
        size_t at = 20 + size;
        if (at + 8 <= len) {
            f->data = f->file + at + 8, f->data_len = word(f->file + at);
            if (f->data_len > len - at - 8) f->data_len = len - at - 8;
        }
        len = size;
    }
    f->json = malloc(len + 1);
    if (!f->json) return mdl_free(f), NULL;
    memcpy(f->json, text, len), f->json[len] = 0;
    return f;
}
const char *mdl_json(File *f) { return f->json; }
bool mdl_has_data(File *f) { return f->data != NULL; }

/* Los datos de un `.gltf`, que van en un archivo aparte. */
bool mdl_data(File *f, const char *path) {
    f->data = asset_read(path, &f->data_len);
    if (!f->data) snprintf(problem, sizeof problem, "no se pudo leer `%s`", path);
    return f->data != NULL;
}

/* Un número; `kind` es el tipo según glTF. Fuera de los datos entrega 0. */
double mdl_at(File *f, int64_t at, int64_t kind, bool part) {
    int size = kind == 5126 || kind == 5125 ? 4 : kind == 5122 || kind == 5123 ? 2 : 1;
    if (!f->data || at < 0 || (uint64_t)at + (uint64_t)size > f->data_len) return 0;
    const uint8_t *p = f->data + at;
    if (kind == 5126) {
        uint32_t n = word(p);
        float x;
        memcpy(&x, &n, 4);
        return x == x && x < 1e30f && x > -1e30f ? x : 0;
    }
    if (kind == 5125) return word(p);
    int n = size == 2 ? p[0] | p[1] << 8 : p[0];
    if (kind == 5122) n = (int16_t)n;
    if (kind == 5120) n = (int8_t)n;
    /* `part`: el número es una fracción de lo más grande que cabe. */
    if (!part) return n;
    double x = n / (kind == 5123 ? 65535.0 : kind == 5122 ? 32767.0 : kind == 5121 ? 255.0 : 127.0);
    return x < -1 ? -1 : x;
}

/* Un trozo, para las imágenes que van adentro. */
void *mdl_part(File *f, int64_t at, int64_t len) { return f->data && at >= 0 && len >= 0 && (uint64_t)at + (uint64_t)len <= f->data_len ? f->data + at : NULL; }
