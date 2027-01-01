/* Huellas de datos: SHA-256, SHA-1, MD5 y CRC-32. */
#include <stdbool.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

static uint32_t left(uint32_t x, int n) { return x << n | x >> (32 - n); }
static uint32_t right(uint32_t x, int n) { return x >> n | x << (32 - n); }

typedef struct {
    uint32_t h[8];
    uint8_t block[64];
    size_t used;
    uint64_t total;
    void (*step)(uint32_t *h, const uint8_t *block);
    bool little; /* MD5 guarda primero el byte menor */
} State;

static uint32_t big32(const uint8_t *p) { return (uint32_t)p[0] << 24 | (uint32_t)p[1] << 16 | (uint32_t)p[2] << 8 | p[3]; }

static void sha256_step(uint32_t *h, const uint8_t *p) {
    static const uint32_t k[64] = {
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be,
        0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa,
        0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85,
        0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3,
        0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f,
        0x682e6ff3, 0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2};
    uint32_t w[64], s[8];
    for (int i = 0; i < 16; i++) w[i] = big32(p + i * 4);
    for (int i = 16; i < 64; i++) {
        uint32_t a = w[i - 15], b = w[i - 2];
        w[i] = w[i - 16] + (right(a, 7) ^ right(a, 18) ^ a >> 3) + w[i - 7] + (right(b, 17) ^ right(b, 19) ^ b >> 10);
    }
    memcpy(s, h, sizeof s);
    for (int i = 0; i < 64; i++) {
        uint32_t t = s[7] + (right(s[4], 6) ^ right(s[4], 11) ^ right(s[4], 25)) + ((s[4] & s[5]) ^ (~s[4] & s[6])) + k[i] + w[i];
        uint32_t u = (right(s[0], 2) ^ right(s[0], 13) ^ right(s[0], 22)) + ((s[0] & s[1]) ^ (s[0] & s[2]) ^ (s[1] & s[2]));
        memmove(s + 1, s, 7 * sizeof *s);
        s[4] += t, s[0] = t + u;
    }
    for (int i = 0; i < 8; i++) h[i] += s[i];
}

static void sha1_step(uint32_t *h, const uint8_t *p) {
    uint32_t w[80], a = h[0], b = h[1], c = h[2], d = h[3], e = h[4];
    for (int i = 0; i < 16; i++) w[i] = big32(p + i * 4);
    for (int i = 16; i < 80; i++) w[i] = left(w[i - 3] ^ w[i - 8] ^ w[i - 14] ^ w[i - 16], 1);
    for (int i = 0; i < 80; i++) {
        uint32_t f = i < 20 ? (b & c) | (~b & d) : i < 40 ? b ^ c ^ d : i < 60 ? (b & c) | (b & d) | (c & d) : b ^ c ^ d;
        static const uint32_t k[4] = {0x5A827999, 0x6ED9EBA1, 0x8F1BBCDC, 0xCA62C1D6};
        uint32_t t = left(a, 5) + f + e + k[i / 20] + w[i];
        e = d, d = c, c = left(b, 30), b = a, a = t;
    }
    h[0] += a, h[1] += b, h[2] += c, h[3] += d, h[4] += e;
}

static void md5_step(uint32_t *h, const uint8_t *p) {
    static const uint32_t k[64] = {
        0xd76aa478, 0xe8c7b756, 0x242070db, 0xc1bdceee, 0xf57c0faf, 0x4787c62a, 0xa8304613, 0xfd469501, 0x698098d8, 0x8b44f7af, 0xffff5bb1,
        0x895cd7be, 0x6b901122, 0xfd987193, 0xa679438e, 0x49b40821, 0xf61e2562, 0xc040b340, 0x265e5a51, 0xe9b6c7aa, 0xd62f105d, 0x02441453,
        0xd8a1e681, 0xe7d3fbc8, 0x21e1cde6, 0xc33707d6, 0xf4d50d87, 0x455a14ed, 0xa9e3e905, 0xfcefa3f8, 0x676f02d9, 0x8d2a4c8a, 0xfffa3942,
        0x8771f681, 0x6d9d6122, 0xfde5380c, 0xa4beea44, 0x4bdecfa9, 0xf6bb4b60, 0xbebfbc70, 0x289b7ec6, 0xeaa127fa, 0xd4ef3085, 0x04881d05,
        0xd9d4d039, 0xe6db99e5, 0x1fa27cf8, 0xc4ac5665, 0xf4292244, 0x432aff97, 0xab9423a7, 0xfc93a039, 0x655b59c3, 0x8f0ccc92, 0xffeff47d,
        0x85845dd1, 0x6fa87e4f, 0xfe2ce6e0, 0xa3014314, 0x4e0811a1, 0xf7537e82, 0xbd3af235, 0x2ad7d2bb, 0xeb86d391};
    static const int turns[4][4] = {{7, 12, 17, 22}, {5, 9, 14, 20}, {4, 11, 16, 23}, {6, 10, 15, 21}};
    uint32_t w[16], a = h[0], b = h[1], c = h[2], d = h[3];
    for (int i = 0; i < 16; i++) w[i] = p[i * 4] | (uint32_t)p[i * 4 + 1] << 8 | (uint32_t)p[i * 4 + 2] << 16 | (uint32_t)p[i * 4 + 3] << 24;
    for (int i = 0; i < 64; i++) {
        uint32_t f = i < 16 ? (b & c) | (~b & d) : i < 32 ? (d & b) | (~d & c) : i < 48 ? b ^ c ^ d : c ^ (b | ~d);
        int g = i < 16 ? i : i < 32 ? (5 * i + 1) % 16 : i < 48 ? (3 * i + 5) % 16 : 7 * i % 16;
        uint32_t t = a + f + k[i] + w[g];
        a = d, d = c, c = b, b += left(t, turns[i / 16][i % 4]);
    }
    h[0] += a, h[1] += b, h[2] += c, h[3] += d;
}

static State start(int64_t kind) {
    if (kind == 0) return (State){.h = {0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19}, .step = sha256_step};
    State s = {.h = {0x67452301, 0xefcdab89, 0x98badcfe, 0x10325476, 0xc3d2e1f0}, .step = kind == 1 ? sha1_step : md5_step, .little = kind == 2};
    return s;
}

static void feed(State *s, const uint8_t *data, size_t len) {
    s->total += len;
    while (len) {
        size_t n = 64 - s->used < len ? 64 - s->used : len;
        memcpy(s->block + s->used, data, n);
        s->used += n, data += n, len -= n;
        if (s->used == 64) s->step(s->h, s->block), s->used = 0;
    }
}

static void finish(State *s, uint8_t *out, int size) {
    uint64_t bits = s->total * 8;
    uint8_t end = 0x80, zero = 0, count[8];
    feed(s, &end, 1);
    while (s->used != 56) feed(s, &zero, 1);
    for (int i = 0; i < 8; i++) count[i] = (uint8_t)(bits >> (s->little ? i * 8 : 56 - i * 8));
    feed(s, count, 8);
    for (int i = 0; i < size; i++) out[i] = (uint8_t)(s->h[i / 4] >> (s->little ? i % 4 * 8 : 24 - i % 4 * 8));
}

static uint8_t *raw(const int64_t *v, int64_t len) {
    uint8_t *p = malloc((size_t)len + 1);
    if (!p) abort();
    for (int64_t i = 0; i < len; i++) p[i] = (uint8_t)v[i];
    return p;
}

static const char *hex(const uint8_t *data, int size) {
    static _Thread_local char out[129];
    for (int i = 0; i < size; i++) {
        out[i * 2] = "0123456789abcdef"[data[i] >> 4];
        out[i * 2 + 1] = "0123456789abcdef"[data[i] & 15];
    }
    out[size * 2] = 0;
    return out;
}

/* `kind`: 0 es SHA-256, 1 SHA-1 y 2 MD5. */
const char *hash_hex(int64_t kind, const int64_t *data, int64_t len) {
    static const int sizes[3] = {32, 20, 16};
    uint8_t *p = raw(data, len), out[32];
    State s = start(kind);
    feed(&s, p, (size_t)len);
    finish(&s, out, sizes[kind]);
    free(p);
    return hex(out, sizes[kind]);
}

int64_t hash_crc32(const int64_t *data, int64_t len) {
    uint32_t c = 0xFFFFFFFF;
    for (int64_t i = 0; i < len; i++) {
        c ^= (uint8_t)data[i];
        for (int k = 0; k < 8; k++) c = c >> 1 ^ (c & 1 ? 0xEDB88320 : 0);
    }
    return c ^ 0xFFFFFFFF;
}

static void hmac(const uint8_t *key, size_t key_len, const uint8_t *data, size_t len, uint8_t *out) {
    uint8_t pad[64] = {0}, inside[32];
    State s = start(0);
    if (key_len > 64) feed(&s, key, key_len), finish(&s, pad, 32);
    else memcpy(pad, key, key_len);
    for (int i = 0; i < 64; i++) pad[i] ^= 0x36;
    s = start(0);
    feed(&s, pad, 64), feed(&s, data, len), finish(&s, inside, 32);
    for (int i = 0; i < 64; i++) pad[i] ^= 0x36 ^ 0x5c;
    s = start(0);
    feed(&s, pad, 64), feed(&s, inside, 32), finish(&s, out, 32);
}

const char *hash_hmac(const int64_t *key, int64_t key_len, const int64_t *data, int64_t len) {
    uint8_t *k = raw(key, key_len), *p = raw(data, len), out[32];
    hmac(k, (size_t)key_len, p, (size_t)len, out);
    free(k), free(p);
    return hex(out, 32);
}

/* PBKDF2 con HMAC-SHA-256: cuesta a propósito, para que adivinar sea lento. */
const char *hash_slow(const int64_t *key, int64_t key_len, const int64_t *salt, int64_t salt_len, int64_t rounds) {
    uint8_t *k = raw(key, key_len), *s = raw(salt, salt_len), *first = malloc((size_t)salt_len + 4), u[32], out[32];
    if (!first) abort();
    memcpy(first, s, (size_t)salt_len);
    memcpy(first + salt_len, "\0\0\0\1", 4);
    hmac(k, (size_t)key_len, first, (size_t)salt_len + 4, u);
    memcpy(out, u, 32);
    for (int64_t i = 1; i < rounds; i++) {
        hmac(k, (size_t)key_len, u, 32, u);
        for (int j = 0; j < 32; j++) out[j] ^= u[j];
    }
    free(k), free(s), free(first);
    return hex(out, 32);
}

/* El SHA-256 de cada tramo de `step` bytes, uno detrás de otro. */
const char *hash_pages(const uint8_t *data, int64_t len, int64_t step) {
    static char *text;
    free(text);
    text = malloc((size_t)(len / step * 64 + 65));
    char *to = text;
    for (int64_t at = 0; at < len; at += step) {
        uint8_t out[32];
        State s = start(0);
        feed(&s, data + at, (size_t)(len - at < step ? len - at : step));
        finish(&s, out, 32);
        for (int i = 0; i < 32; i++) to += sprintf(to, "%02x", out[i]);
    }
    *to = 0;
    return text;
}
