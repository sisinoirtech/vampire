/* Cifrado con Monocypher 4, de Loup Vaillant: ChaCha20-Poly1305, X25519, EdDSA y
 * Argon2. Aquí solo se pasan los datos de un lado a otro. */
#include <stdbool.h>
#include <stdint.h>
#include <stdlib.h>
#include <string.h>
#include "third_party/monocypher.h"
#include "third_party/monocypher_code.h"

static _Thread_local uint8_t *out;
static _Thread_local int64_t out_len;
int64_t cry_at(int64_t i) { return out && i >= 0 && i < out_len ? out[i] : 0; }

static uint8_t *bytes(const int64_t *from, int64_t len) {
    uint8_t *p = malloc((size_t)len + 1);
    for (int64_t i = 0; p && i < len; i++) p[i] = (uint8_t)from[i];
    return p;
}
static void take(uint8_t *to, const int64_t *from, int64_t len, int64_t want) {
    memset(to, 0, (size_t)want);
    for (int64_t i = 0; i < len && i < want; i++) to[i] = (uint8_t)from[i];
}
static int64_t give(uint8_t *data, int64_t len) { return free(out), out = data, out_len = data ? len : 0; }

/* `key` de 32 bytes y `nonce` de 24. Entrega la marca, de 16, y lo cifrado. */
int64_t cry_lock(const int64_t *key, int64_t kn, const int64_t *nonce, int64_t nn, const int64_t *data, int64_t len, const int64_t *extra, int64_t en) {
    uint8_t k[32], n[24], *in = bytes(data, len), *ad = bytes(extra, en), *o = malloc((size_t)len + 16);
    take(k, key, kn, 32), take(n, nonce, nn, 24);
    if (in && ad && o) crypto_aead_lock(o + 16, o, k, n, ad, (size_t)en, in, (size_t)len);
    crypto_wipe(k, 32), free(in), free(ad);
    return give(o, len + 16);
}
/* -1 si la clave no es o alguien cambió algo. */
int64_t cry_unlock(const int64_t *key, int64_t kn, const int64_t *nonce, int64_t nn, const int64_t *data, int64_t len, const int64_t *extra, int64_t en) {
    if (len < 16) return -1;
    uint8_t k[32], n[24], *in = bytes(data, len), *ad = bytes(extra, en), *o = malloc((size_t)len);
    take(k, key, kn, 32), take(n, nonce, nn, 24);
    bool ok = in && ad && o && crypto_aead_unlock(o, in, k, n, ad, (size_t)en, in + 16, (size_t)len - 16) == 0;
    crypto_wipe(k, 32), free(in), free(ad);
    if (!ok) return free(o), -1;
    return give(o, len - 16);
}

/* 0: clave pública para acordar secretos. 1: clave pública para firmar. */
int64_t cry_public(const int64_t *secret, int64_t n, int64_t kind) {
    uint8_t s[32], full[64], *o = malloc(32);
    take(s, secret, n, 32);
    if (o && kind == 0) crypto_x25519_public_key(o, s);
    if (o && kind == 1) crypto_eddsa_key_pair(full, o, s), crypto_wipe(full, 64);
    crypto_wipe(s, 32);
    return give(o, 32);
}
/* El secreto que comparten dos personas, mezclado con sus dos claves públicas. */
int64_t cry_shared(const int64_t *secret, int64_t n, const int64_t *other, int64_t m) {
    uint8_t s[32], theirs[32], mine[32], raw[32], *o = malloc(32);
    take(s, secret, n, 32), take(theirs, other, m, 32);
    crypto_x25519_public_key(mine, s), crypto_x25519(raw, s, theirs);
    /* Una clave falsa puede dar siempre cero. */
    static const uint8_t zero[32];
    bool bad = crypto_verify32(raw, zero) == 0, first = memcmp(mine, theirs, 32) < 0;
    crypto_blake2b_ctx c;
    if (o) crypto_blake2b_init(&c, 32), crypto_blake2b_update(&c, raw, 32), crypto_blake2b_update(&c, first ? mine : theirs, 32),
        crypto_blake2b_update(&c, first ? theirs : mine, 32), crypto_blake2b_final(&c, o);
    crypto_wipe(s, 32), crypto_wipe(raw, 32);
    if (bad) return free(o), -1;
    return give(o, 32);
}
int64_t cry_sign(const int64_t *secret, int64_t n, const int64_t *data, int64_t len) {
    uint8_t s[32], full[64], who[32], *in = bytes(data, len), *o = malloc(64);
    take(s, secret, n, 32), crypto_eddsa_key_pair(full, who, s);
    if (in && o) crypto_eddsa_sign(o, full, in, (size_t)len);
    crypto_wipe(full, 64), free(in);
    return give(o, 64);
}
bool cry_check(const int64_t *who, int64_t n, const int64_t *data, int64_t len, const int64_t *sign, int64_t m) {
    if (n != 32 || m != 64) return false;
    uint8_t w[32], g[64], *in = bytes(data, len);
    take(w, who, n, 32), take(g, sign, m, 64);
    bool ok = in && crypto_eddsa_check(g, w, in, (size_t)len) == 0;
    free(in);
    return ok;
}
/* Argon2id con 32 MB y 3 vueltas. */
int64_t cry_password(const char *password, const int64_t *salt, int64_t n) {
    uint8_t s[16], *o = malloc(32);
    enum { BLOCKS = 32768 };
    void *work = malloc(BLOCKS * 1024);
    take(s, salt, n, 16);
    if (o && work) {
        crypto_argon2_config c = {CRYPTO_ARGON2_ID, BLOCKS, 3, 1};
        crypto_argon2_inputs in = {(const uint8_t *)password, s, (uint32_t)strlen(password), 16};
        crypto_argon2(o, 32, work, c, in, crypto_argon2_no_extras);
    } else {
        free(o), o = NULL;
    }
    free(work);
    return give(o, 32);
}
