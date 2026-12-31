/* Descompresión (RFC 1951), para las imágenes PNG y los archivos ZIP. No confía
 * en los datos: nunca lee ni escribe afuera. */
#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>
#include <stdlib.h>
#include <string.h>

typedef struct {
    const uint8_t *in;
    size_t in_len, in_pos;
    uint64_t bits;
    int bit_count;
    uint8_t *out;
    size_t out_len, out_pos;
} Inflate;

/* Tabla que lleva de los próximos 15 bits al símbolo y su largo. */
typedef struct { uint16_t entry[1 << 15]; } Codes;

static void fill_bits(Inflate *s) {
    while (s->bit_count <= 48 && s->in_pos < s->in_len) {
        s->bits |= (uint64_t)s->in[s->in_pos++] << s->bit_count;
        s->bit_count += 8;
    }
}

/* Entrega -1 si se acabaron los datos. */
static int take_bits(Inflate *s, int n) {
    fill_bits(s);
    if (s->bit_count < n) return -1;
    int v = (int)(s->bits & ((UINT64_C(1) << n) - 1));
    s->bits >>= n, s->bit_count -= n;
    return v;
}

static bool make_codes(Codes *c, const uint8_t *lengths, int count) {
    int per_length[16] = {0}, next[16] = {0}, code = 0, left = 1;
    for (int i = 0; i < count; i++) per_length[lengths[i]]++;
    per_length[0] = 0;
    for (int len = 1; len <= 15; len++) {
        left = left * 2 - per_length[len];
        if (left < 0) return false; /* hay más códigos de los que caben */
        code = (code + per_length[len - 1]) << 1;
        next[len] = code;
    }
    memset(c->entry, 0, sizeof c->entry);
    for (int i = 0; i < count; i++) {
        int len = lengths[i];
        if (!len) continue;
        /* Los códigos vienen con el primer bit adelante; la tabla, al revés. */
        unsigned value = (unsigned)next[len]++, reversed = 0;
        for (int b = 0; b < len; b++) reversed |= (value >> b & 1) << (len - 1 - b);
        for (unsigned k = reversed; k < 1u << 15; k += 1u << len) c->entry[k] = (uint16_t)(i << 4 | len);
    }
    return true;
}

static int take_symbol(Inflate *s, const Codes *c) {
    fill_bits(s);
    int e = c->entry[s->bits & 0x7FFF], len = e & 15;
    if (!len || len > s->bit_count) return -1;
    s->bits >>= len, s->bit_count -= len;
    return e >> 4;
}

static bool inflate_block(Inflate *s, const Codes *symbols, const Codes *distances) {
    static const uint16_t length_base[29] = {3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 15, 17, 19, 23, 27,
        31, 35, 43, 51, 59, 67, 83, 99, 115, 131, 163, 195, 227, 258};
    static const uint8_t length_extra[29] = {0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3,
        3, 3, 4, 4, 4, 4, 5, 5, 5, 5, 0};
    static const uint16_t far_base[30] = {1, 2, 3, 4, 5, 7, 9, 13, 17, 25, 33, 49, 65, 97, 129, 193,
        257, 385, 513, 769, 1025, 1537, 2049, 3073, 4097, 6145, 8193, 12289, 16385, 24577};
    for (;;) {
        int v = take_symbol(s, symbols);
        if (v < 0) return false;
        if (v < 256) {
            if (s->out_pos == s->out_len) return false;
            s->out[s->out_pos++] = (uint8_t)v;
            continue;
        }
        if (v == 256) return true;
        if (v > 285) return false;
        int extra = take_bits(s, length_extra[v - 257]);
        int d = extra < 0 ? -1 : take_symbol(s, distances);
        if (d < 0 || d > 29) return false;
        int far_extra = take_bits(s, d < 4 ? 0 : d / 2 - 1);
        if (far_extra < 0) return false;
        size_t len = (size_t)length_base[v - 257] + (size_t)extra, back = (size_t)far_base[d] + (size_t)far_extra;
        if (back > s->out_pos || len > s->out_len - s->out_pos) return false;
        /* De a uno, porque el origen puede alcanzar al destino. */
        for (uint8_t *to = s->out + s->out_pos, *end = to + len; to < end; to++) *to = to[-(ptrdiff_t)back];
        s->out_pos += len;
    }
}

/* Lee los códigos propios de un bloque. */
static bool read_codes(Inflate *s, Codes *symbols, Codes *distances) {
    static const uint8_t order[19] = {16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15};
    uint8_t lengths[320] = {0};
    int symbol_count = take_bits(s, 5) + 257, far_count = take_bits(s, 5) + 1, code_count = take_bits(s, 4) + 4;
    if (symbol_count < 257 || far_count < 1 || code_count < 4 || symbol_count > 286) return false;
    for (int i = 0; i < code_count; i++) {
        int v = take_bits(s, 3);
        if (v < 0) return false;
        lengths[order[i]] = (uint8_t)v;
    }
    if (!make_codes(symbols, lengths, 19)) return false;
    memset(lengths, 0, sizeof lengths);
    int total = symbol_count + far_count;
    for (int i = 0; i < total;) {
        int v = take_symbol(s, symbols), repeat = 1, value = v;
        if (v < 0 || v > 18) return false;
        if (v >= 16) {
            int n = take_bits(s, v == 16 ? 2 : v == 17 ? 3 : 7);
            if (n < 0 || (v == 16 && i == 0)) return false;
            repeat = n + (v == 18 ? 11 : 3);
            value = v == 16 ? lengths[i - 1] : 0;
        }
        if (repeat > total - i) return false;
        while (repeat--) lengths[i++] = (uint8_t)value;
    }
    return make_codes(symbols, lengths, symbol_count) && make_codes(distances, lengths + symbol_count, far_count);
}

/* Llena `out` justo hasta `out_len`. */
static bool inflate(Inflate *s) {
    Codes *symbols = malloc(2 * sizeof *symbols), *distances = symbols + 1;
    if (!symbols) return false;
    bool ok = true, last = false;
    while (ok && !last) {
        int head = take_bits(s, 3);
        if (head < 0) {
            ok = false;
            break;
        }
        last = head & 1;
        if (head >> 1 == 0) {
            take_bits(s, s->bit_count & 7);
            int len = take_bits(s, 16), check = take_bits(s, 16);
            ok = len >= 0 && check >= 0 && (len ^ 0xFFFF) == check;
            for (; ok && len; len--) {
                int v = take_bits(s, 8);
                ok = v >= 0 && s->out_pos < s->out_len;
                if (ok) s->out[s->out_pos++] = (uint8_t)v;
            }
            continue;
        }
        if (head >> 1 == 1) {
            uint8_t lengths[288];
            for (int i = 0; i < 288; i++) lengths[i] = i < 144 ? 8 : i < 256 ? 9 : i < 280 ? 7 : 8;
            ok = make_codes(symbols, lengths, 288);
            memset(lengths, 5, 30);
            ok = ok && make_codes(distances, lengths, 30);
        } else {
            ok = head >> 1 == 2 && read_codes(s, symbols, distances);
        }
        ok = ok && inflate_block(s, symbols, distances);
    }
    free(symbols);
    return ok && s->out_pos == s->out_len;
}
