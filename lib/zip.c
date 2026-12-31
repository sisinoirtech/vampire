/* Comprimir y descomprimir, para `compression`. */
#include "deflate.h"
#include "inflate.h"

/* Cada tarea tiene el suyo. */
static _Thread_local uint8_t *result;
static _Thread_local int64_t result_len;

static uint8_t *raw(const int64_t *v, int64_t len) {
    uint8_t *p = malloc((size_t)len + 4);
    if (!p) abort();
    for (int64_t i = 0; i < len; i++) p[i] = (uint8_t)v[i];
    return p;
}

int64_t zip_pack(const int64_t *data, int64_t len) {
    uint8_t *in = raw(data, len);
    Out o = deflate(in, len);
    free(in), free(result);
    result = o.data, result_len = (int64_t)o.len;
    return result_len;
}

/* Entrega cuántos bytes salieron, o -1 si los datos están dañados. */
int64_t zip_unpack(const int64_t *data, int64_t len, int64_t size) {
    /* Nada se comprime más de mil veces: así un archivo falso no pide toda la
     * memoria. */
    if (size < 0 || size > len * 1100 + 64) return -1;
    uint8_t *in = raw(data, len), *out = malloc((size_t)size + 1);
    if (!out) abort();
    Inflate s = {.in = in, .in_len = (size_t)len, .out = out, .out_len = (size_t)size};
    bool ok = inflate(&s);
    free(in), free(result);
    result = out, result_len = ok ? size : 0;
    return ok ? size : -1;
}

int64_t zip_at(int64_t i) { return i >= 0 && i < result_len ? result[i] : 0; }
