/* Compresión de datos (RFC 1951). Busca trozos repetidos en los últimos 32 KB. */
#include "inflate.h"

typedef struct { uint8_t *data; size_t len, cap; uint64_t bits; int bit_count; } Out;

/* Cada tarea tiene el suyo. */
static _Thread_local uint8_t *result;
static _Thread_local int64_t result_len;

static void put_byte(Out *o, uint8_t b) {
    if (o->len == o->cap) {
        o->cap = o->cap ? o->cap * 2 : 1024;
        o->data = realloc(o->data, o->cap);
        if (!o->data) abort();
    }
    o->data[o->len++] = b;
}

static void put_bits(Out *o, uint32_t v, int n) {
    o->bits |= (uint64_t)v << o->bit_count, o->bit_count += n;
    while (o->bit_count >= 8) put_byte(o, (uint8_t)o->bits), o->bits >>= 8, o->bit_count -= 8;
}

/* Los códigos van con el primer bit adelante. */
static void put_code(Out *o, uint32_t v, int n) {
    uint32_t r = 0;
    for (int i = 0; i < n; i++) r |= (v >> i & 1) << (n - 1 - i);
    put_bits(o, r, n);
}

static void put_symbol(Out *o, int v) {
    if (v < 144) put_code(o, 0x30 + v, 8);
    else if (v < 256) put_code(o, 0x190 + v - 144, 9);
    else if (v < 280) put_code(o, v - 256, 7);
    else put_code(o, 0xC0 + v - 280, 8);
}

static void put_copy(Out *o, int len, int back) {
    static const uint16_t length_base[30] = {3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 15, 17, 19, 23, 27, 31, 35, 43, 51, 59, 67, 83, 99, 115, 131, 163, 195, 227, 258, 999};
    static const uint8_t length_extra[29] = {0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 4, 5, 5, 5, 5, 0};
    static const uint32_t far_base[31] = {1, 2, 3, 4, 5, 7, 9, 13, 17, 25, 33, 49, 65, 97, 129, 193, 257, 385, 513, 769, 1025, 1537, 2049, 3073, 4097, 6145, 8193, 12289, 16385, 24577, 99999};
    int l = 0, d = 0;
    while (len >= length_base[l + 1]) l++;
    while ((uint32_t)back >= far_base[d + 1]) d++;
    put_symbol(o, 257 + l);
    put_bits(o, (uint32_t)(len - length_base[l]), length_extra[l]);
    put_code(o, (uint32_t)d, 5);
    put_bits(o, (uint32_t)back - far_base[d], d < 4 ? 0 : d / 2 - 1);
}

static uint8_t *raw(const int64_t *v, int64_t len) {
    uint8_t *p = malloc((size_t)len + 4);
    if (!p) abort();
    for (int64_t i = 0; i < len; i++) p[i] = (uint8_t)v[i];
    return p;
}

int64_t zip_pack(const int64_t *data, int64_t len) {
    enum { WINDOW = 32768, HASH = 1 << 15, TRIES = 64 };
    uint8_t *in = raw(data, len);
    int64_t *head = malloc(HASH * sizeof *head), *before = malloc(WINDOW * sizeof *before);
    if (!head || !before) abort();
    for (int i = 0; i < HASH; i++) head[i] = -1;
    Out o = {0};
    put_bits(&o, 1, 1), put_bits(&o, 1, 2);
    for (int64_t i = 0; i < len;) {
        int best = 0;
        int64_t from = 0, step = 1;
        if (i + 3 <= len) {
            uint32_t h = ((uint32_t)in[i] << 10 ^ (uint32_t)in[i + 1] << 5 ^ in[i + 2]) % HASH;
            int64_t p = head[h];
            for (int t = 0; t < TRIES && p >= 0 && i - p < WINDOW; t++) {
                int n = 0;
                while (n < 258 && i + n < len && in[p + n] == in[i + n]) n++;
                if (n > best) best = n, from = p;
                int64_t next = before[p % WINDOW];
                if (next >= p) break;
                p = next;
            }
        }
        if (best >= 3) put_copy(&o, best, (int)(i - from)), step = best;
        else put_symbol(&o, in[i]);
        for (int64_t end = i + step; i < end; i++) {
            if (i + 3 > len) continue;
            uint32_t h = ((uint32_t)in[i] << 10 ^ (uint32_t)in[i + 1] << 5 ^ in[i + 2]) % HASH;
            before[i % WINDOW] = head[h], head[h] = i;
        }
    }
    put_symbol(&o, 256);
    if (o.bit_count) put_bits(&o, 0, 8 - o.bit_count);
    /* Lo que no tiene repeticiones crece al comprimirlo: se guarda tal cual. */
    size_t plain = (size_t)len + (size_t)(len / 65535 + 1) * 5;
    if (o.len > plain) {
        o.len = 0;
        for (int64_t i = 0; i == 0 || i < len; i += 65535) {
            uint32_t n = (uint32_t)(len - i < 65535 ? len - i : 65535);
            put_byte(&o, i + 65535 >= len);
            put_byte(&o, (uint8_t)n), put_byte(&o, (uint8_t)(n >> 8)), put_byte(&o, (uint8_t)~n), put_byte(&o, (uint8_t)(~n >> 8));
            memcpy(o.data + o.len, in + i, n), o.len += n;
        }
    }
    free(in), free(head), free(before), free(result);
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
