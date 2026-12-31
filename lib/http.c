/* Pedidos a internet. Usa lo que ya trae el sistema: WinHTTP en Windows y
 * libcurl en los demás. Así las conexiones seguras confían en los mismos
 * certificados que el resto del equipo. */
#include <stdbool.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include "lock.h"
#include "phone_net.h"
#ifdef _WIN32
#include <windows.h>
#include <winhttp.h>
#else
#include <dlfcn.h>
#endif

typedef struct { char *data; size_t len, cap; } Buffer;

enum { MOST = 256 << 20 };

/* Cada tarea hace sus pedidos por separado. */
static _Thread_local char method[32], *url;
static _Thread_local Buffer headers, body, answer, answer_headers;
static _Thread_local bool too_big;
static _Thread_local char problem[512];

static bool add(Buffer *b, const void *data, size_t n) {
    if (b->len + n > MOST) return too_big = true, false;
    if (b->len + n + 1 > b->cap) {
        b->cap = (b->len + n + 1) * 2;
        b->data = realloc(b->data, b->cap);
        if (!b->data) abort();
    }
    if (n) memcpy(b->data + b->len, data, n);
    b->len += n;
    b->data[b->len] = 0;
    return true;
}

static void clear(Buffer *b) { b->len = 0, add(b, "", 0); }

void net_start(const char *m, const char *u) {
    snprintf(method, sizeof method, "%s", m);
    free(url);
    url = malloc(strlen(u) + 1);
    if (!url) abort();
    strcpy(url, u);
    clear(&headers), clear(&body);
}

/* `Nombre: valor`. Van uno por línea. */
void net_header(const char *line) { add(&headers, line, strlen(line)), add(&headers, "\r\n", 2); }

void net_body(const int64_t *data, int64_t len) {
    for (int64_t i = 0; i < len; i++) {
        char c = (char)data[i];
        add(&body, &c, 1);
    }
}

const char *net_problem(void) { return problem; }
const char *net_answer_headers(void) { return answer_headers.data ? answer_headers.data : ""; }
int64_t net_size(void) { return (int64_t)answer.len; }
int64_t net_at(int64_t i) { return i >= 0 && (size_t)i < answer.len ? (uint8_t)answer.data[i] : 0; }

#ifdef __EMSCRIPTEN__
#include <emscripten.h>
/* El navegador hace el pedido; el sitio tiene que permitirlo (CORS). */
EM_ASYNC_JS(int, vh_fetch, (const char *method, const char *url, const char *headers, const char *body, int size, double seconds, char **out, int *length, char **back), {
    const list = UTF8ToString(headers).split("\r\n").filter(Boolean).map((l) => [l.slice(0, l.indexOf(":")), l.slice(l.indexOf(":") + 1).trim()]);
    const verb = UTF8ToString(method);
    try {
        const r = await fetch(UTF8ToString(url), { method: verb, headers: list, body: size ? HEAPU8.slice(body, body + size) : undefined, signal: AbortSignal.timeout(seconds * 1000) });
        const data = new Uint8Array(await r.arrayBuffer());
        const place = _malloc(data.length + 1);
        HEAPU8.set(data, place);
        HEAPU32[out >> 2] = place;
        HEAP32[length >> 2] = data.length;
        HEAPU32[back >> 2] = stringToNewUTF8([...r.headers].map(([k, v]) => k + ": " + v + "\r\n").join(""));
        return r.status;
    } catch (e) {
        return e.name == "TimeoutError" ? -2 : -1;
    }
});
int64_t net_send(double seconds) {
    clear(&answer), clear(&answer_headers), too_big = false;
    char *data = NULL, *heads = NULL;
    int size = 0, status = vh_fetch(method, url, headers.data, body.data, (int)body.len, seconds, &data, &size, &heads);
    if (status < 0) return snprintf(problem, sizeof problem, status == -2 ? "tardó demasiado" : "el sitio no respondió, o no permite pedidos desde esta página"), -1;
    add(&answer, data, (size_t)size), add(&answer_headers, heads, strlen(heads));
    return free(data), free(heads), status;
}
#elif defined(PHONE)
int64_t net_send(double seconds) {
    clear(&answer), clear(&answer_headers), too_big = false;
    char *heads;
    size_t size;
    int status;
    char *data = ph_ask(method, url, headers.data ? headers.data : "", body.data, body.len, seconds, &status, &heads, &size);
    if (status < 0) snprintf(problem, sizeof problem, "%s", data ? data : "falló la conexión");
    else add(&answer, data ? data : "", size), add(&answer_headers, heads ? heads : "", heads ? strlen(heads) : 0);
    return free(data), free(heads), status;
}
#elif defined(_WIN32)
#define WINHTTP_FUNCTIONS \
    F(WinHttpOpen) F(WinHttpSetTimeouts) F(WinHttpCrackUrl) F(WinHttpConnect) F(WinHttpOpenRequest) F(WinHttpAddRequestHeaders) \
    F(WinHttpSendRequest) F(WinHttpReceiveResponse) F(WinHttpQueryHeaders) F(WinHttpReadData) F(WinHttpCloseHandle) F(WinHttpSetOption)
#define F(name) static __typeof__(name) *p##name;
WINHTTP_FUNCTIONS
#undef F

static wchar_t *widen(const char *s) {
    int n = MultiByteToWideChar(CP_UTF8, 0, s, -1, NULL, 0);
    wchar_t *w = malloc((size_t)n * sizeof *w);
    if (!w) abort();
    MultiByteToWideChar(CP_UTF8, 0, s, -1, w, n);
    return w;
}

static int64_t fail(void) {
    DWORD e = GetLastError();
    const char *why = e == ERROR_WINHTTP_NAME_NOT_RESOLVED ? "no se encontró ese sitio" : e == ERROR_WINHTTP_CANNOT_CONNECT ? "el sitio no respondió"
        : e == ERROR_WINHTTP_TIMEOUT ? "tardó demasiado" : e == ERROR_WINHTTP_SECURE_FAILURE ? "su certificado no es de confianza"
        : e == ERROR_WINHTTP_INVALID_URL || e == ERROR_WINHTTP_UNRECOGNIZED_SCHEME ? "la dirección está mal escrita" : NULL;
    if (why) snprintf(problem, sizeof problem, "%s", why);
    else snprintf(problem, sizeof problem, "falló la conexión (%lu)", e);
    return -1;
}

int64_t net_send(double seconds) {
    clear(&answer), clear(&answer_headers), too_big = false;
    static _Thread_local HINTERNET session;
    if (!session) {
        HMODULE lib = LoadLibraryA("winhttp.dll");
#define F(name) \
        if (!lib || !(p##name = (__typeof__(name) *)(void (*)(void))GetProcAddress(lib, #name))) return snprintf(problem, sizeof problem, "falta winhttp.dll"), -1;
        WINHTTP_FUNCTIONS
#undef F
        session = pWinHttpOpen(L"Vampire", WINHTTP_ACCESS_TYPE_DEFAULT_PROXY, NULL, NULL, 0);
        if (!session) return fail();
    }
    int ms = (int)(seconds * 1000);
    pWinHttpSetTimeouts(session, ms, ms, ms, ms);
    wchar_t *address = widen(url), *verb = widen(method), *extra = widen(headers.data);
    wchar_t host[256], path[4096] = {0};
    URL_COMPONENTS parts = {.dwStructSize = sizeof parts, .lpszHostName = host, .dwHostNameLength = 256, .lpszUrlPath = path, .dwUrlPathLength = 4096};
    HINTERNET site = NULL, request = NULL;
    int64_t status = -1;
    if (!pWinHttpCrackUrl(address, 0, 0, &parts)) goto done;
    site = pWinHttpConnect(session, host, parts.nPort, 0);
    if (!site) goto done;
    request = pWinHttpOpenRequest(site, verb, path[0] ? path : L"/", NULL, NULL, NULL, parts.nScheme == INTERNET_SCHEME_HTTPS ? WINHTTP_FLAG_SECURE : 0);
    if (!request) goto done;
    if (extra[0]) pWinHttpAddRequestHeaders(request, extra, (DWORD)-1, WINHTTP_ADDREQ_FLAG_ADD | WINHTTP_ADDREQ_FLAG_REPLACE);
    if (!pWinHttpSendRequest(request, NULL, 0, body.len ? body.data : NULL, (DWORD)body.len, (DWORD)body.len, 0)) goto done;
    if (!pWinHttpReceiveResponse(request, NULL)) goto done;
    DWORD code = 0, size = sizeof code;
    if (!pWinHttpQueryHeaders(request, WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER, NULL, &code, &size, NULL)) goto done;
    static _Thread_local wchar_t all[65536];
    size = sizeof all;
    if (pWinHttpQueryHeaders(request, WINHTTP_QUERY_RAW_HEADERS_CRLF, NULL, all, &size, NULL)) {
        static _Thread_local char plain[65536 * 3];
        int n = WideCharToMultiByte(CP_UTF8, 0, all, -1, plain, sizeof plain, NULL, NULL);
        if (n > 1) add(&answer_headers, plain, (size_t)n - 1);
    }
    char b[8192];
    DWORD n;
    for (;;) {
        if (!pWinHttpReadData(request, b, sizeof b, &n)) goto done;
        if (!n || !add(&answer, b, n)) break;
    }
    status = code;
done:
    if (status < 0) fail();
    if (request) pWinHttpCloseHandle(request);
    if (site) pWinHttpCloseHandle(site);
    free(address), free(verb), free(extra);
    if (too_big) return snprintf(problem, sizeof problem, "la respuesta es demasiado grande"), -1;
    return status;
}
#else
/* Lo que se usa de libcurl, con sus números, que nunca cambian. */
enum {
    OPT_WRITEDATA = 10001, OPT_URL = 10002, OPT_ERRORBUFFER = 10010, OPT_POSTFIELDS = 10015, OPT_USERAGENT = 10018, OPT_HTTPHEADER = 10023,
    OPT_HEADERDATA = 10029, OPT_CUSTOMREQUEST = 10036, OPT_NOBODY = 44, OPT_FOLLOWLOCATION = 52, OPT_MAXREDIRS = 68, OPT_NOSIGNAL = 99,
    OPT_TIMEOUT_MS = 155, OPT_PROTOCOLS = 181, OPT_REDIR_PROTOCOLS = 182, OPT_WRITEFUNCTION = 20011, OPT_HEADERFUNCTION = 20079,
    OPT_POSTFIELDSIZE_LARGE = 30120, OPT_ACCEPT_ENCODING = 10102, OPT_CAINFO = 10065, INFO_RESPONSE_CODE = 0x200002, HTTP_AND_HTTPS = 3
};

static struct {
    void *(*init)(void);
    int (*setopt)(void *, int, ...);
    int (*perform)(void *);
    int (*getinfo)(void *, int, ...);
    void (*cleanup)(void *);
    void *(*append)(void *, const char *);
    void (*free_all)(void *);
} curl;

static bool load_once(void) {
    static bool ready;
    if (ready) return true;
    static const char *names[] = {"libcurl.so.4", "libcurl-gnutls.so.4", "libcurl-nss.so.4", "/usr/lib/libcurl.4.dylib", "libcurl.4.dylib", "libcurl.so", NULL};
    void *lib = NULL;
    for (int i = 0; !lib && names[i]; i++) lib = dlopen(names[i], RTLD_NOW);
    if (!lib) return false;
    *(void **)&curl.init = dlsym(lib, "curl_easy_init");
    *(void **)&curl.setopt = dlsym(lib, "curl_easy_setopt");
    *(void **)&curl.perform = dlsym(lib, "curl_easy_perform");
    *(void **)&curl.getinfo = dlsym(lib, "curl_easy_getinfo");
    *(void **)&curl.cleanup = dlsym(lib, "curl_easy_cleanup");
    *(void **)&curl.append = dlsym(lib, "curl_slist_append");
    *(void **)&curl.free_all = dlsym(lib, "curl_slist_free_all");
    int (*start)(long) = NULL;
    *(void **)&start = dlsym(lib, "curl_global_init");
    if (start) start(3);
    return ready = curl.init && curl.setopt && curl.perform && curl.getinfo && curl.cleanup && curl.append && curl.free_all;
}

static bool load(void) {
    lock();
    bool ok = load_once();
    unlock();
    return ok;
}

static size_t collect(char *data, size_t size, size_t count, void *to) { return add(to, data, size * count) ? size * count : 0; }

/* Si el sitio manda a otro, solo valen los datos del último. */
static size_t collect_header(char *data, size_t size, size_t count, void *to) {
    if (size * count > 5 && memcmp(data, "HTTP/", 5) == 0) clear(to);
    return collect(data, size, count, to);
}

int64_t net_send(double seconds) {
    clear(&answer), clear(&answer_headers), too_big = false;
    if (!load()) return snprintf(problem, sizeof problem, "falta la biblioteca libcurl"), -1;
    void *c = curl.init(), *lines = NULL;
    if (!c) return snprintf(problem, sizeof problem, "libcurl no pudo empezar"), -1;
    static _Thread_local char why[256];
    why[0] = 0;
    curl.setopt(c, OPT_ERRORBUFFER, why);
    curl.setopt(c, OPT_NOSIGNAL, 1L);
    curl.setopt(c, OPT_PROTOCOLS, (long)HTTP_AND_HTTPS);
    curl.setopt(c, OPT_REDIR_PROTOCOLS, (long)HTTP_AND_HTTPS);
    curl.setopt(c, OPT_FOLLOWLOCATION, 1L);
    curl.setopt(c, OPT_MAXREDIRS, 10L);
    curl.setopt(c, OPT_TIMEOUT_MS, (long)(seconds * 1000));
    curl.setopt(c, OPT_USERAGENT, "Vampire");
    curl.setopt(c, OPT_ACCEPT_ENCODING, "");
    curl.setopt(c, OPT_URL, url);
    /* Certificados propios, como los de una empresa. */
    const char *trust = getenv("SSL_CERT_FILE");
    if (trust && *trust) curl.setopt(c, OPT_CAINFO, trust);
    curl.setopt(c, OPT_WRITEFUNCTION, collect);
    curl.setopt(c, OPT_WRITEDATA, &answer);
    curl.setopt(c, OPT_HEADERFUNCTION, collect_header);
    curl.setopt(c, OPT_HEADERDATA, &answer_headers);
    for (char *p = headers.data, *end; p && (end = strstr(p, "\r\n")); p = end + 2) {
        *end = 0;
        lines = curl.append(lines, p);
        *end = '\r';
    }
    if (lines) curl.setopt(c, OPT_HTTPHEADER, lines);
    if (body.len) curl.setopt(c, OPT_POSTFIELDSIZE_LARGE, (int64_t)body.len), curl.setopt(c, OPT_POSTFIELDS, body.data);
    if (strcmp(method, "HEAD") == 0) curl.setopt(c, OPT_NOBODY, 1L);
    else if (strcmp(method, "GET") != 0 || body.len) curl.setopt(c, OPT_CUSTOMREQUEST, method);
    int e = curl.perform(c);
    long status = 0;
    curl.getinfo(c, INFO_RESPONSE_CODE, &status);
    curl.cleanup(c);
    if (lines) curl.free_all(lines);
    if (!e) return status;
    const char *known = too_big ? "la respuesta es demasiado grande" : e == 6 ? "no se encontró ese sitio" : e == 7 ? "el sitio no respondió"
        : e == 28 ? "tardó demasiado" : e == 60 ? "su certificado no es de confianza" : e == 1 || e == 3 ? "la dirección está mal escrita"
        : e == 47 ? "manda de un lugar a otro sin parar" : why[0] ? why : "falló la conexión";
    snprintf(problem, sizeof problem, "%s", known);
    return -1;
}
#endif
