/* WebSocket (RFC 6455), para hablar con páginas y servidores web.
 *
 * El servidor y las conexiones `ws://` usan los sockets de `network.c`. Para las
 * seguras, `wss://`, se usa lo que ya confía el sistema: libcurl en Linux y macOS,
 * y WinHTTP en Windows, que ahí maneja todas las conexiones de cliente. */
#include <stdbool.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>
#include "phone_net.h"
#ifdef __EMSCRIPTEN__
#include <emscripten.h>
#endif
#ifdef _WIN32
#include <windows.h>
#include <winhttp.h>
#else
#include <dlfcn.h>
#include <pthread.h>
#endif

int64_t sock_connect(const char *host, int64_t port);
int64_t sock_state(int64_t id);
int64_t sock_accept(int64_t id);
int64_t sock_write(int64_t id, const uint8_t *from, int64_t len);
int64_t sock_read(int64_t id, uint8_t *to, int64_t cap);
void sock_close(int64_t id);

enum { LIMIT = 16 << 20, WAITING = 0, OPEN = 1, CLOSED = -1 };

typedef struct { uint8_t *data; size_t len, cap; } Buffer;
typedef struct Message { struct Message *next; size_t len; bool text; uint8_t data[]; } Message;

typedef struct {
    int64_t socket; /* -1 si no usa uno */
    void *curl;     /* libcurl o la conexión de WinHTTP */
    volatile int state; /* de lo que va por debajo */
    bool server, shaken, ended, abandoned;
    char *host, *path, expect[32];
    int port;
    bool safe;
    Buffer in, out, part; /* `part` junta los mensajes que llegan en pedazos */
    int part_kind;
    Message *first, *last;
    time_t since;
    char why[256];
} Ws;

static _Thread_local char problem[256];
const char *ws_problem(void) { return problem; }

static bool add(Buffer *b, const void *data, size_t len) {
    if (b->len + len > b->cap) {
        size_t cap = b->cap ? b->cap : 1024;
        while (cap < b->len + len) cap *= 2;
        uint8_t *more = realloc(b->data, cap);
        if (!more) return false;
        b->data = more, b->cap = cap;
    }
    if (len) memcpy(b->data + b->len, data, len);
    b->len += len;
    return true;
}
static void drop(Buffer *b, size_t n) { memmove(b->data, b->data + n, b->len - n), b->len -= n; }

static uint32_t dice(void) {
    static _Thread_local uint64_t x;
    if (!x) x = (uint64_t)time(NULL) * 0x9E3779B97F4A7C15u ^ (uint64_t)(uintptr_t)&x ^ (uint64_t)clock() << 20;
    x ^= x << 13, x ^= x >> 7, x ^= x << 17;
    return (uint32_t)(x >> 32);
}

/* La respuesta al saludo es el SHA-1 de la clave y un texto fijo, en base64. */
static void answer_to(const char *key, char *out) {
    char all[128];
    int n = snprintf(all, sizeof all, "%s258EAFA5-E914-47DA-95CA-C5AB0DC85B11", key);
    uint8_t m[192] = {0};
    if (n > 100) n = 100;
    memcpy(m, all, (size_t)n), m[n] = 0x80;
    int blocks = (n + 8) / 64 + 1;
    for (int i = 0; i < 4; i++) m[blocks * 64 - 1 - i] = (uint8_t)((unsigned)n * 8 >> i * 8);
    uint32_t h[5] = {0x67452301, 0xEFCDAB89, 0x98BADCFE, 0x10325476, 0xC3D2E1F0}, w[80];
#define ROLL(x, k) ((x) << (k) | (x) >> (32 - (k)))
    for (int b = 0; b < blocks; b++) {
        for (int i = 0; i < 80; i++) {
            const uint8_t *p = m + b * 64 + i * 4;
            w[i] = i < 16 ? (uint32_t)p[0] << 24 | (uint32_t)p[1] << 16 | (uint32_t)p[2] << 8 | p[3] : ROLL(w[i - 3] ^ w[i - 8] ^ w[i - 14] ^ w[i - 16], 1);
        }
        uint32_t a = h[0], c1 = h[1], c = h[2], d = h[3], e = h[4];
        for (int i = 0; i < 80; i++) {
            uint32_t f = i < 20 ? ((c1 & c) | (~c1 & d)) + 0x5A827999 : i < 40 ? (c1 ^ c ^ d) + 0x6ED9EBA1 : i < 60 ? ((c1 & c) | (c1 & d) | (c & d)) + 0x8F1BBCDC : (c1 ^ c ^ d) + 0xCA62C1D6;
            uint32_t t = ROLL(a, 5) + f + e + w[i];
            e = d, d = c, c = ROLL(c1, 30), c1 = a, a = t;
        }
        h[0] += a, h[1] += c1, h[2] += c, h[3] += d, h[4] += e;
    }
    uint8_t raw[21] = {0};
    for (int i = 0; i < 20; i++) raw[i] = (uint8_t)(h[i / 4] >> (24 - i % 4 * 8));
    static const char letters[] = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    for (int i = 0; i < 7; i++) {
        uint32_t v = (uint32_t)raw[i * 3] << 16 | (uint32_t)raw[i * 3 + 1] << 8 | raw[i * 3 + 2];
        for (int k = 0; k < 4; k++) out[i * 4 + k] = letters[v >> (18 - k * 6) & 63];
    }
    out[27] = '=', out[28] = 0;
}

static void arrived(Ws *w, const void *data, size_t len, bool text) {
    Message *m = malloc(sizeof *m + len + 1);
    if (!m) return;
    m->next = NULL, m->len = len, m->text = text;
    if (len) memcpy(m->data, data, len);
    if (w->last) w->last->next = m;
    else w->first = m;
    w->last = m;
}

static void release(Ws *w) {
    for (Message *m = w->first, *next; m; m = next) next = m->next, free(m);
    free(w->host), free(w->path), free(w->in.data), free(w->out.data), free(w->part.data), free(w);
}

#ifdef _WIN32
/* ---- Clientes en Windows: un hilo recibe y otro envía ---- */

#define FUNCTIONS F(WinHttpOpen) F(WinHttpConnect) F(WinHttpOpenRequest) F(WinHttpSendRequest) F(WinHttpReceiveResponse) F(WinHttpCloseHandle) \
    F(WinHttpSetOption) F(WinHttpWebSocketCompleteUpgrade) F(WinHttpWebSocketSend) F(WinHttpWebSocketReceive) F(WinHttpWebSocketClose) F(WinHttpSetTimeouts)
#define F(name) static __typeof__(name) *p##name;
FUNCTIONS
#undef F
static SRWLOCK guard = SRWLOCK_INIT;
#define LOCK() AcquireSRWLockExclusive(&guard)
#define UNLOCK() ReleaseSRWLockExclusive(&guard)

static wchar_t *widen(const char *s) {
    int n = MultiByteToWideChar(CP_UTF8, 0, s, -1, NULL, 0);
    wchar_t *o = malloc((size_t)n * sizeof *o);
    if (o) MultiByteToWideChar(CP_UTF8, 0, s, -1, o, n);
    return o;
}

static DWORD WINAPI client(void *arg) {
    Ws *w = arg;
    HMODULE lib = LoadLibraryA("winhttp.dll");
    bool ok = lib != NULL;
#define F(name) ok = ok && (p##name = (__typeof__(name) *)(void (*)(void))GetProcAddress(lib, #name));
    FUNCTIONS
#undef F
    HINTERNET all = NULL, site = NULL, request = NULL, socket = NULL;
    wchar_t *host = widen(w->host), *path = widen(w->path);
    if (ok && (all = pWinHttpOpen(L"Vampire", WINHTTP_ACCESS_TYPE_DEFAULT_PROXY, NULL, NULL, 0))) {
        pWinHttpSetTimeouts(all, 10000, 10000, 10000, 0);
        if ((site = pWinHttpConnect(all, host, (INTERNET_PORT)w->port, 0)) &&
            (request = pWinHttpOpenRequest(site, L"GET", path, NULL, NULL, NULL, w->safe ? WINHTTP_FLAG_SECURE : 0)) &&
            pWinHttpSetOption(request, 114 /* WINHTTP_OPTION_UPGRADE_TO_WEB_SOCKET */, NULL, 0) &&
            pWinHttpSendRequest(request, NULL, 0, NULL, 0, 0, 0) && pWinHttpReceiveResponse(request, NULL))
            socket = pWinHttpWebSocketCompleteUpgrade(request, 0);
    }
    if (request) pWinHttpCloseHandle(request);
    LOCK();
    if (!socket) snprintf(w->why, sizeof w->why, "no se pudo conectar (%lu)", GetLastError());
    w->curl = socket, w->state = socket ? OPEN : CLOSED;
    UNLOCK();
    static _Thread_local uint8_t b[65536];
    Buffer whole = {0};
    while (socket) {
        DWORD n = 0;
        WINHTTP_WEB_SOCKET_BUFFER_TYPE kind;
        if (pWinHttpWebSocketReceive(socket, b, sizeof b, &n, &kind) || kind == WINHTTP_WEB_SOCKET_CLOSE_BUFFER_TYPE) break;
        if (whole.len + n > LIMIT || !add(&whole, b, n)) break;
        bool done = kind == WINHTTP_WEB_SOCKET_UTF8_MESSAGE_BUFFER_TYPE || kind == WINHTTP_WEB_SOCKET_BINARY_MESSAGE_BUFFER_TYPE;
        LOCK();
        if (done) arrived(w, whole.data, whole.len, kind == WINHTTP_WEB_SOCKET_UTF8_MESSAGE_BUFFER_TYPE), whole.len = 0;
        bool leave = w->abandoned;
        UNLOCK();
        if (leave) break;
    }
    free(whole.data), free(host), free(path);
    LOCK();
    w->state = CLOSED, w->ended = true, w->curl = NULL;
    bool mine = w->abandoned;
    UNLOCK();
    if (socket) pWinHttpCloseHandle(socket);
    if (site) pWinHttpCloseHandle(site);
    if (all) pWinHttpCloseHandle(all);
    if (mine) release(w);
    return 0;
}
static bool begin(Ws *w) {
    HANDLE t = CreateThread(NULL, 0, client, w, 0, NULL);
    if (t) CloseHandle(t);
    return t != NULL;
}
static bool native(const Ws *w) { return !w->server; }
#elif defined(__EMSCRIPTEN__)
/* ---- Clientes en una página: los maneja el navegador ---- */

#define LOCK() (void)0
#define UNLOCK() (void)0
EM_JS(int, wj_open, (const char *url), {
    if (!Module.cables) Module.cables = [];
    const c = { state: 0, first: [] };
    try {
        c.ws = new WebSocket(UTF8ToString(url));
    } catch (e) {
        return -1;
    }
    c.ws.binaryType = "arraybuffer";
    c.ws.onopen = () => { c.state = 1; };
    c.ws.onclose = () => { c.state = -1; };
    c.ws.onmessage = (e) => { const text = typeof e.data == "string"; c.first.push([text, text ? new TextEncoder().encode(e.data) : new Uint8Array(e.data)]); };
    return Module.cables.push(c) - 1;
});
EM_JS(int, wj_state, (int i), { return Module.cables[i].state; });
EM_JS(int, wj_size, (int i), { const m = Module.cables[i].first[0]; return m ? m[1].length : -1; });
EM_JS(int, wj_take, (int i, uint8_t *to), { const m = Module.cables[i].first.shift(); HEAPU8.set(m[1], to); return m[0] ? 1 : 0; });
EM_JS(void, wj_send, (int i, const uint8_t *from, int len, int text), {
    const b = HEAPU8.slice(from, from + len), c = Module.cables[i];
    if (c.state == 1) c.ws.send(text ? new TextDecoder().decode(b) : b);
});
EM_JS(void, wj_close, (int i), { const c = Module.cables[i]; c.ws.onmessage = null; c.ws.close(1000); Module.cables[i] = { state: -1, first: [], ws: c.ws }; });

static bool begin(Ws *w) {
    char url[4096];
    snprintf(url, sizeof url, "%s://%s:%d%s", w->safe ? "wss" : "ws", w->host, w->port, w->path);
    return (w->socket = wj_open(url)) >= 0;
}
static bool native(const Ws *w) { return !w->server; }
static void gather(Ws *w) {
    for (int n; (n = wj_size((int)w->socket)) >= 0;) {
        uint8_t *b = malloc((size_t)n + 1);
        if (!b) return;
        bool text = wj_take((int)w->socket, b);
        arrived(w, b, (size_t)n, text), free(b);
    }
    int s = wj_state((int)w->socket);
    if (s == CLOSED && !w->why[0]) snprintf(w->why, sizeof w->why, "%s", w->state == OPEN ? "la conexión se cortó" : "no se pudo conectar");
    w->state = s;
}
#else
/* ---- Conexiones seguras con libcurl ---- */

#define LOCK() (void)0
#define UNLOCK() (void)0
static struct {
    void *(*init)(void);
    int (*setopt)(void *, int, ...), (*perform)(void *), (*send)(void *, const void *, size_t, size_t *), (*recv)(void *, void *, size_t, size_t *);
    void (*cleanup)(void *);
} curl;
static pthread_mutex_t guard = PTHREAD_MUTEX_INITIALIZER;

#ifdef PHONE
static void hang_up(void *c) { ph_shut(c); }
#else
static void hang_up(void *c) { curl.cleanup(c); }
#endif

static bool load_curl(void) {
    static bool ready;
    static const char *names[] = {"libcurl.so.4", "libcurl-gnutls.so.4", "/usr/lib/libcurl.4.dylib", "libcurl.4.dylib", "libcurl.so", NULL};
    pthread_mutex_lock(&guard);
    void *lib = NULL;
    for (int i = 0; !ready && !lib && names[i]; i++) lib = dlopen(names[i], RTLD_NOW);
    if (lib) {
        *(void **)&curl.init = dlsym(lib, "curl_easy_init"), *(void **)&curl.setopt = dlsym(lib, "curl_easy_setopt");
        *(void **)&curl.perform = dlsym(lib, "curl_easy_perform"), *(void **)&curl.send = dlsym(lib, "curl_easy_send");
        *(void **)&curl.recv = dlsym(lib, "curl_easy_recv"), *(void **)&curl.cleanup = dlsym(lib, "curl_easy_cleanup");
        ready = curl.init && curl.setopt && curl.perform && curl.send && curl.recv && curl.cleanup;
    }
    pthread_mutex_unlock(&guard);
    return ready;
}

#ifdef PHONE
#define HAS_WIRE true
#else
#define HAS_WIRE false
#endif
/* Conectarse y acordar las claves toma tiempo: lo hace otro hilo. */
static void *client(void *arg) {
    Ws *w = arg;
#ifdef PHONE
    void *c = ph_open(w->host, w->port);
    int e = c ? 0 : -1;
    if (0) {
#else
    void *c = load_curl() ? curl.init() : NULL;
    int e = -1;
    if (c) {
#endif
        char url[600];
        snprintf(url, sizeof url, "https://%s:%d", w->host, w->port);
        curl.setopt(c, 10002, url), curl.setopt(c, 141 /* CONNECT_ONLY */, 1L), curl.setopt(c, 99, 1L), curl.setopt(c, 155, 10000L);
        curl.setopt(c, 84 /* HTTP_VERSION */, 2L);
        /* Certificados propios, como los de una empresa. */
        const char *trust = getenv("SSL_CERT_FILE");
        if (trust && *trust) curl.setopt(c, 10065 /* CAINFO */, trust);
        e = curl.perform(c);
    }
    pthread_mutex_lock(&guard);
    snprintf(w->why, sizeof w->why, "%s", !c && !HAS_WIRE ? "falta la biblioteca libcurl" : e == 60 ? "su certificado no es de confianza" : "no se pudo conectar");
    bool gone = w->abandoned;
    if (!e) w->curl = c;
    __atomic_store_n(&w->state, e ? CLOSED : OPEN, __ATOMIC_RELEASE);
    pthread_mutex_unlock(&guard);
    if (c && (e || gone)) hang_up(c);
    if (gone) release(w);
    return NULL;
}
static bool begin(Ws *w) {
    if (!w->safe) return (w->socket = sock_connect(w->host, w->port)) >= 0;
    pthread_t t;
    if (pthread_create(&t, NULL, client, w)) return false;
    pthread_detach(t);
    return true;
}
static bool native(const Ws *w) { return (void)w, false; }
#endif

/* ---- Lo que va por el cable ---- */

static int64_t push(Ws *w, const uint8_t *data, size_t len) {
#ifdef PHONE
    if (w->curl) return ph_send(w->curl, data, len);
#elif !defined(_WIN32) && !defined(__EMSCRIPTEN__)
    if (w->curl) {
        size_t n = 0;
        int e = curl.send(w->curl, data, len, &n);
        return e == 0 ? (int64_t)n : e == 81 ? 0 : -1;
    }
#endif
    return sock_write(w->socket, data, (int64_t)len);
}
static int64_t pull(Ws *w, uint8_t *to, size_t cap) {
#ifdef PHONE
    if (w->curl) return ph_receive(w->curl, to, cap);
#elif !defined(_WIN32) && !defined(__EMSCRIPTEN__)
    if (w->curl) {
        size_t n = 0;
        int e = curl.recv(w->curl, to, cap, &n);
        return e == 0 ? n ? (int64_t)n : -1 : e == 81 ? 0 : -1;
    }
#endif
    return sock_read(w->socket, to, (int64_t)cap);
}

static void frame(Ws *w, int kind, const uint8_t *data, size_t len) {
    uint8_t h[14] = {(uint8_t)(0x80 | kind)};
    size_t n = 2;
    if (len < 126) h[1] = (uint8_t)len;
    else if (len < 65536) h[1] = 126, h[2] = (uint8_t)(len >> 8), h[3] = (uint8_t)len, n = 4;
    else {
        h[1] = 127, n = 10;
        for (int i = 0; i < 8; i++) h[2 + i] = (uint8_t)((uint64_t)len >> (56 - i * 8));
    }
    uint32_t mask = w->server ? 0 : dice();
    if (!w->server) h[1] |= 0x80, memcpy(h + n, &mask, 4), n += 4;
    add(&w->out, h, n);
    size_t at = w->out.len;
    add(&w->out, data, len);
    for (size_t i = 0; mask && i < len; i++) w->out.data[at + i] ^= ((uint8_t *)&mask)[i & 3];
}

/* Busca un dato del encabezado; las mayúsculas no importan. */
static bool header(const char *all, const char *name, char *to, size_t cap) {
    size_t n = strlen(name);
    for (const char *p = strstr(all, "\r\n"); p; p = strstr(p + 2, "\r\n")) {
        const char *q = p + 2;
        size_t i = 0;
        while (i < n && (q[i] | 32) == (name[i] | 32)) i++;
        if (i < n || q[n] != ':') continue;
        q += n + 1;
        while (*q == ' ') q++;
        size_t len = strcspn(q, "\r\n");
        while (len && q[len - 1] == ' ') len--;
        if (len >= cap) return false;
        memcpy(to, q, len), to[len] = 0;
        return true;
    }
    return false;
}

static void end(Ws *w, const char *why) {
    if (!w->ended && why != w->why) snprintf(w->why, sizeof w->why, "%s", why);
    w->ended = true;
}

static void greet(Ws *w) {
    char head[1024], key[32];
    if (!w->server && !w->expect[0]) {
        uint8_t raw[16];
        for (int i = 0; i < 4; i++) { uint32_t x = dice(); memcpy(raw + i * 4, &x, 4); }
        static const char letters[] = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
        for (int i = 0; i < 22; i++) key[i] = letters[raw[i % 16] >> (i & 1 ? 2 : 0) & 63];
        /* La última letra de 16 bytes solo puede ser una de cuatro. */
        key[21] = "AQgw"[raw[3] & 3], key[22] = key[23] = '=', key[24] = 0;
        answer_to(key, w->expect);
        int n = snprintf(head, sizeof head, "GET %s HTTP/1.1\r\nHost: %s:%d\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Key: %s\r\nSec-WebSocket-Version: 13\r\n\r\n", w->path, w->host, w->port, key);
        if (n < 0 || n >= (int)sizeof head) return end(w, "la dirección es demasiado larga");
        add(&w->out, head, (size_t)n);
    }
    add(&w->in, "", 1), w->in.len--;
    char *done = w->in.data ? strstr((char *)w->in.data, "\r\n\r\n") : NULL;
    if (!done) {
        if (w->in.len > 16384 || (w->in.len && memchr(w->in.data, 0, w->in.len))) end(w, "el saludo no es de WebSocket");
        return;
    }
    done[2] = 0;
    if (w->server) {
        if (strncmp((char *)w->in.data, "GET ", 4) != 0 || !header((char *)w->in.data, "Sec-WebSocket-Key", key, sizeof key)) {
            static const char no[] = "HTTP/1.1 400 Bad Request\r\nContent-Length: 0\r\nConnection: close\r\n\r\n";
            push(w, (const uint8_t *)no, sizeof no - 1);
            return end(w, "el saludo no es de WebSocket");
        }
        answer_to(key, w->expect);
        int n = snprintf(head, sizeof head, "HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Accept: %s\r\n\r\n", w->expect);
        add(&w->out, head, (size_t)n);
        size_t path = strcspn((char *)w->in.data + 4, " \r");
        free(w->path), w->path = malloc(path + 1);
        if (w->path) memcpy(w->path, w->in.data + 4, path), w->path[path] = 0;
    } else {
        char got[64];
        if (strncmp((char *)w->in.data, "HTTP/1.1 101", 12) != 0 || !header((char *)w->in.data, "Sec-WebSocket-Accept", got, sizeof got) || strcmp(got, w->expect) != 0)
            return end(w, "el otro lado no aceptó la conexión");
    }
    drop(&w->in, (size_t)(done + 4 - (char *)w->in.data));
    w->shaken = true;
}

/* Saca los mensajes completos de lo que llegó. */
static void read_frames(Ws *w) {
    size_t at = 0;
    while (!w->ended && w->in.len - at >= 2) {
        uint8_t *p = w->in.data + at;
        int kind = p[0] & 15;
        bool last = p[0] & 0x80, masked = p[1] & 0x80;
        uint64_t len = p[1] & 127;
        size_t head = 2;
        if (len == 126) head = 4;
        if (len == 127) head = 10;
        size_t need = head + (masked ? 4 : 0);
        if (w->in.len - at < need) break;
        if (head > 2) {
            len = 0;
            for (size_t i = 2; i < head; i++) len = len << 8 | p[i];
        }
        if (len > LIMIT || w->part.len + len > LIMIT || p[0] & 0x70 || masked != w->server) { end(w, "llegó algo que no se entiende"); break; }
        if (w->in.len - at - need < len) break;
        uint8_t *data = p + need;
        for (size_t i = 0; masked && i < len; i++) data[i] ^= p[head + (i & 3)];
        if (kind == 8) frame(w, 8, data, len < 2 ? 0 : 2), end(w, "se cerró");
        else if (kind == 9 && len < 126) frame(w, 10, data, (size_t)len);
        else if (kind <= 2) {
            if (kind) w->part.len = 0, w->part_kind = kind;
            add(&w->part, data, (size_t)len);
            if (last) arrived(w, w->part.data, w->part.len, w->part_kind == 1), w->part.len = 0;
        }
        at += need + (size_t)len;
    }
    if (at) drop(&w->in, at);
}

static void work(Ws *w) {
#ifdef __EMSCRIPTEN__
    if (native(w)) return gather(w);
#endif
    if (native(w)) return;
    if (w->state == WAITING && !w->curl && w->socket >= 0) w->state = (int)sock_state(w->socket);
    int state = __atomic_load_n(&w->state, __ATOMIC_ACQUIRE);
    if (state == WAITING || w->ended) return;
    if (state == CLOSED) return end(w, w->safe ? w->why : "el otro lado no respondió");
    static _Thread_local uint8_t b[65536];
    for (int i = 0; i < 64; i++) {
        int64_t n = pull(w, b, sizeof b);
        if (n < 0) {
            if (w->shaken) read_frames(w);
            end(w, "la conexión se cortó");
        }
        if (n <= 0) break;
        add(&w->in, b, (size_t)n);
    }
    if (!w->shaken && !w->ended) greet(w);
    if (!w->shaken && !w->ended && time(NULL) - w->since > 15) end(w, "tardó demasiado");
    if (w->shaken) read_frames(w);
    while (w->out.len) {
        int64_t n = push(w, w->out.data, w->out.len);
        if (n < 0) end(w, "la conexión se cortó");
        if (n <= 0) break;
        drop(&w->out, (size_t)n);
    }
}

/* ---- Lo que usa Vampire ---- */

/* `ws://equipo:puerto/ruta` o `wss://...` */
Ws *ws_connect(const char *url) {
    bool safe = strncmp(url, "wss://", 6) == 0;
    if (!safe && strncmp(url, "ws://", 5) != 0) return snprintf(problem, sizeof problem, "la dirección empieza con ws:// o wss://"), NULL;
    const char *p = url + (safe ? 6 : 5);
    size_t host = strcspn(p, "/?:");
    Ws *w = calloc(1, sizeof *w);
    if (!w) return NULL;
    w->since = time(NULL), w->socket = -1, w->safe = safe, w->port = safe ? 443 : 80;
    w->host = calloc(host + 1, 1);
    if (w->host) memcpy(w->host, p, host);
    p += host;
    if (*p == ':') w->port = atoi(p + 1), p += strcspn(p, "/?");
    size_t path = strlen(p);
    w->path = malloc(path + 2);
    if (w->path) snprintf(w->path, path + 2, "%s%s", *p == '/' ? "" : "/", p);
    if (!host || !w->host || !w->path || strpbrk(w->path, " \r\n") || strpbrk(w->host, " \r\n@") || w->port < 1 || w->port > 65535 || !begin(w)) {
        snprintf(problem, sizeof problem, "no se pudo conectar con esa dirección");
        return release(w), NULL;
    }
    return w;
}
/* Recibe a quien llegó a un puerto abierto con `sock_open`, o NULL. */
Ws *ws_accept(int64_t port) {
    int64_t s = sock_accept(port);
    if (s < 0) return NULL;
    Ws *w = calloc(1, sizeof *w);
    if (!w) return sock_close(s), NULL;
    w->since = time(NULL), w->socket = s, w->server = true, w->state = OPEN;
    return w;
}
/* 0 conectando, 1 lista y -1 cerrada. */
int64_t ws_state(Ws *w) {
    work(w);
    LOCK();
    int s = native(w) ? w->state : w->ended ? CLOSED : w->shaken ? OPEN : WAITING;
    if (s == CLOSED) snprintf(problem, sizeof problem, "%s", w->why[0] ? w->why : "la conexión se cortó");
    UNLOCK();
    return s;
}
void ws_send(Ws *w, const int64_t *bytes, int64_t len, bool text) {
    uint8_t *b = malloc((size_t)len + 1);
    for (int64_t i = 0; b && i < len; i++) b[i] = (uint8_t)bytes[i];
#ifdef _WIN32
    if (native(w)) {
        if (b && w->state == OPEN && w->curl) pWinHttpWebSocketSend(w->curl, text ? WINHTTP_WEB_SOCKET_UTF8_MESSAGE_BUFFER_TYPE : WINHTTP_WEB_SOCKET_BINARY_MESSAGE_BUFFER_TYPE, len ? b : NULL, (DWORD)len);
        free(b);
        return;
    }
#elif defined(__EMSCRIPTEN__)
    if (native(w)) {
        if (b) wj_send((int)w->socket, b, (int)len, text);
        free(b);
        return;
    }
#endif
    if (b && w->shaken && !w->ended) frame(w, text ? 1 : 2, b, (size_t)len), work(w);
    free(b);
}
static _Thread_local Message *now;
/* Cuántos bytes tiene el próximo mensaje, o -1 si no hay. */
int64_t ws_receive(Ws *w) {
    work(w);
    free(now);
    LOCK();
    now = w->first;
    if (now && !(w->first = now->next)) w->last = NULL;
    UNLOCK();
    return now ? (int64_t)now->len : -1;
}
int64_t ws_at(int64_t i) { return now && i >= 0 && (size_t)i < now->len ? now->data[i] : 0; }
bool ws_is_text(void) { return now && now->text; }
const char *ws_path(Ws *w) { return w->path ? w->path : ""; }

void ws_close(Ws *w) {
#ifdef _WIN32
    if (native(w)) {
        LOCK();
        bool over = w->state == CLOSED && w->ended;
        void *s = w->curl;
        w->abandoned = true;
        UNLOCK();
        if (s && !over) pWinHttpWebSocketClose(s, 1000, NULL, 0);
        if (over) release(w);
        return;
    }
#elif defined(__EMSCRIPTEN__)
    if (native(w)) {
        wj_close((int)w->socket), release(w);
        return;
    }
#else
    if (w->safe) {
        pthread_mutex_lock(&guard);
        bool busy = w->state == WAITING;
        w->abandoned = true;
        pthread_mutex_unlock(&guard);
        if (busy) return;
    }
#endif
    if (w->shaken && !w->ended) frame(w, 8, (const uint8_t *)"\x03\xE8", 2), push(w, w->out.data, w->out.len);
#if !defined(_WIN32) && !defined(__EMSCRIPTEN__)
    if (w->curl) hang_up(w->curl);
#endif
    if (w->socket >= 0) sock_close(w->socket);
    release(w);
}
