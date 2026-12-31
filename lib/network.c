/* Conexiones TCP y mensajes UDP. Nada espera: cada función hace lo que se pueda
 * ahora y vuelve, así sirve dentro de un juego. */
#include <stdbool.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#ifdef _WIN32
#include <winsock2.h>
#include <ws2tcpip.h>
#define close closesocket
#define WOULD_WAIT (WSAGetLastError() == WSAEWOULDBLOCK || WSAGetLastError() == WSAEINPROGRESS)
typedef int socklen_t;
/* Se piden al usarlas, para no obligar a unir ws2_32. */
#define WS_FUNCTIONS(F) F(WSAStartup) F(WSAGetLastError) F(socket) F(closesocket) F(connect) F(bind) F(listen) F(accept) F(send) F(recv) \
    F(sendto) F(recvfrom) F(ioctlsocket) F(setsockopt) F(getsockopt) F(select) F(getsockname) F(getaddrinfo) F(freeaddrinfo) F(getnameinfo) F(__WSAFDIsSet)
#define F(name) static __typeof__(name) *p_##name;
WS_FUNCTIONS(F)
#undef F
#define WSAGetLastError p_WSAGetLastError
#define socket p_socket
#define closesocket p_closesocket
#define connect p_connect
#define bind p_bind
#define listen p_listen
#define accept p_accept
#define send p_send
#define recv p_recv
#define sendto p_sendto
#define recvfrom p_recvfrom
#define ioctlsocket p_ioctlsocket
#define setsockopt p_setsockopt
#define getsockopt p_getsockopt
#define select p_select
#define getsockname p_getsockname
#define getaddrinfo p_getaddrinfo
#define freeaddrinfo p_freeaddrinfo
#define getnameinfo p_getnameinfo
#define __WSAFDIsSet p___WSAFDIsSet
#else
#include <errno.h>
#include <fcntl.h>
#include <netdb.h>
#include <netinet/in.h>
#include <netinet/tcp.h>
#include <poll.h>
#include <signal.h>
#include <sys/socket.h>
#include <unistd.h>
#define WOULD_WAIT (errno == EAGAIN || errno == EWOULDBLOCK || errno == EINPROGRESS || errno == EINTR)
typedef int SOCKET;
#define INVALID_SOCKET (-1)
#endif
#ifndef MSG_NOSIGNAL
#define MSG_NOSIGNAL 0
#endif

static _Thread_local char problem[256], from[128];
static _Thread_local uint8_t data[65536];
static _Thread_local int64_t data_len;

const char *sock_problem(void) { return problem; }
const char *sock_from(void) { return from; }
int64_t sock_at(int64_t i) { return i >= 0 && i < data_len ? data[i] : 0; }

/* Los puertos viajan con el byte mayor primero. */
static int port_of(uint16_t n) {
    const uint8_t *b = (const uint8_t *)&n;
    return b[0] << 8 | b[1];
}

static int64_t fail(const char *why) { return snprintf(problem, sizeof problem, "%s", why), -1; }

static bool ready(void) {
#ifdef _WIN32
    static bool done;
    if (done) return true;
    HMODULE lib = LoadLibraryA("ws2_32.dll");
#define F(name) if (!(p_##name = (__typeof__(p_##name))(void (*)(void))GetProcAddress(lib, #name))) return false;
    WS_FUNCTIONS(F)
#undef F
    WSADATA info;
    done = p_WSAStartup(MAKEWORD(2, 2), &info) == 0;
    return done;
#else
    return true;
#endif
}

static void no_wait(SOCKET s) {
#ifdef _WIN32
    u_long on = 1;
    ioctlsocket(s, FIONBIO, &on);
#else
    fcntl(s, F_SETFL, fcntl(s, F_GETFL, 0) | O_NONBLOCK);
    fcntl(s, F_SETFD, FD_CLOEXEC);
#ifdef SO_NOSIGPIPE
    int on = 1;
    setsockopt(s, SOL_SOCKET, SO_NOSIGPIPE, &on, sizeof on);
#endif
#endif
}

static struct addrinfo *lookup(const char *host, int64_t port, bool udp, bool passive) {
    struct addrinfo want = {.ai_family = passive ? AF_INET : AF_UNSPEC, .ai_socktype = udp ? SOCK_DGRAM : SOCK_STREAM, .ai_flags = passive ? AI_PASSIVE : 0}, *out = NULL;
    char number[16];
    snprintf(number, sizeof number, "%d", (int)port);
    if (!ready() || port < 0 || port > 65535 || getaddrinfo(passive && !*host ? NULL : host, number, &want, &out)) {
        fail("no se encontró esa dirección");
        return NULL;
    }
    return out;
}

/* Empieza a conectarse. Entrega el número de la conexión o -1. */
int64_t sock_connect(const char *host, int64_t port) {
    struct addrinfo *all = lookup(host, port, false, false);
    SOCKET s = INVALID_SOCKET;
    for (struct addrinfo *a = all; a && s == INVALID_SOCKET; a = a->ai_next) {
        s = socket(a->ai_family, a->ai_socktype, a->ai_protocol);
        if (s == INVALID_SOCKET) continue;
        no_wait(s);
        int on = 1;
        setsockopt(s, IPPROTO_TCP, TCP_NODELAY, (void *)&on, sizeof on);
        if (connect(s, a->ai_addr, (socklen_t)a->ai_addrlen) && !WOULD_WAIT) close(s), s = INVALID_SOCKET;
    }
    if (!all) return -1;
    freeaddrinfo(all);
    return s == INVALID_SOCKET ? fail("el otro lado no respondió") : (int64_t)s;
}

/* 0 todavía conectando, 1 conectado y -1 falló. */
int64_t sock_state(int64_t id) {
    SOCKET s = (SOCKET)id;
    int error = 0;
    socklen_t size = sizeof error;
#ifdef _WIN32
    fd_set can, bad;
    FD_ZERO(&can), FD_ZERO(&bad);
    FD_SET(s, &can);
    FD_SET(s, &bad);
    struct timeval none = {0};
    int n = select(0, NULL, &can, &bad, &none);
    if (n > 0 && FD_ISSET(s, &bad)) return fail("el otro lado no respondió");
#else
    struct pollfd p = {.fd = s, .events = POLLOUT};
    int n = poll(&p, 1, 0);
#endif
    if (n == 0) return 0;
    if (n < 0 || getsockopt(s, SOL_SOCKET, SO_ERROR, (void *)&error, &size) || error) return fail("el otro lado no respondió");
    return 1;
}

/* Abre un puerto. Con `everyone` acepta a otros equipos; si no, solo a este. */
int64_t sock_open(int64_t port, bool udp, bool everyone) {
    struct addrinfo *a = lookup(everyone ? "" : "127.0.0.1", port, udp, true);
    if (!a) return -1;
    SOCKET s = socket(a->ai_family, a->ai_socktype, a->ai_protocol);
    bool ok = s != INVALID_SOCKET;
    if (ok) {
        no_wait(s);
#ifndef _WIN32
        int on = 1;
        setsockopt(s, SOL_SOCKET, SO_REUSEADDR, &on, sizeof on);
#endif
        if (udp) {
            int all = 1;
            setsockopt(s, SOL_SOCKET, SO_BROADCAST, (void *)&all, sizeof all);
        }
        ok = bind(s, a->ai_addr, (socklen_t)a->ai_addrlen) == 0 && (udp || listen(s, 32) == 0);
        if (!ok) close(s);
    }
    freeaddrinfo(a);
    if (!ok) return snprintf(problem, sizeof problem, "no se pudo abrir el puerto %d: quizá ya está en uso", (int)port), -1;
    return (int64_t)s;
}

int64_t sock_port(int64_t id) {
    struct sockaddr_storage a;
    socklen_t size = sizeof a;
    if (getsockname((SOCKET)id, (void *)&a, &size)) return 0;
    return port_of(a.ss_family == AF_INET6 ? ((struct sockaddr_in6 *)&a)->sin6_port : ((struct sockaddr_in *)&a)->sin_port);
}

static void name_of(const struct sockaddr_storage *a, socklen_t size) {
    char host[96] = "", port[16] = "";
    getnameinfo((const void *)a, size, host, sizeof host, port, sizeof port, NI_NUMERICHOST | NI_NUMERICSERV);
    snprintf(from, sizeof from, "%s:%s", host, port);
}

/* Una conexión nueva, o -1 si no hay. */
int64_t sock_accept(int64_t id) {
    struct sockaddr_storage a;
    socklen_t size = sizeof a;
    SOCKET s = accept((SOCKET)id, (void *)&a, &size);
    if (s == INVALID_SOCKET) return -1;
    no_wait(s);
    int on = 1;
    setsockopt(s, IPPROTO_TCP, TCP_NODELAY, (void *)&on, sizeof on);
    name_of(&a, size);
    return (int64_t)s;
}

/* Lo mismo que `sock_send` y `sock_receive`, para otros archivos en C. */
int64_t sock_write(int64_t id, const uint8_t *from, int64_t len) {
    int64_t n = send((SOCKET)id, (const void *)from, (int)len, MSG_NOSIGNAL);
    return n >= 0 ? n : WOULD_WAIT ? 0 : -1;
}
int64_t sock_read(int64_t id, uint8_t *to, int64_t cap) {
    int64_t n = recv((SOCKET)id, (void *)to, (int)cap, 0);
    return n > 0 ? n : n < 0 && WOULD_WAIT ? 0 : -1;
}

/* Cuántos bytes salieron; -1 si se cortó. */
int64_t sock_send(int64_t id, const int64_t *bytes, int64_t len, int64_t start) {
    int64_t n = len - start;
    if (n > (int64_t)sizeof data) n = sizeof data;
    if (n <= 0) return 0;
    for (int64_t i = 0; i < n; i++) data[i] = (uint8_t)bytes[start + i];
    int64_t sent = send((SOCKET)id, (void *)data, (int)n, MSG_NOSIGNAL);
    return sent >= 0 ? sent : WOULD_WAIT ? 0 : fail("la conexión se cortó");
}

/* Cuántos bytes llegaron, que se leen con `sock_at`; 0 si nada y -1 si se cortó. */
int64_t sock_receive(int64_t id) {
    int64_t n = recv((SOCKET)id, (void *)data, sizeof data, 0);
    data_len = n > 0 ? n : 0;
    if (n > 0) return n;
    return n < 0 && WOULD_WAIT ? 0 : fail("la conexión se cortó");
}

bool sock_send_to(int64_t id, const char *host, int64_t port, const int64_t *bytes, int64_t len) {
    if (len > 65000) return fail("un mensaje UDP lleva hasta 65000 bytes"), false;
    static _Thread_local char last[128];
    static _Thread_local struct sockaddr_storage address;
    static _Thread_local socklen_t size;
    char key[128];
    snprintf(key, sizeof key, "%s:%d", host, (int)port);
    /* Buscar una dirección cuesta: se recuerda la última. */
    if (strcmp(key, last) != 0) {
        struct addrinfo *all = lookup(host, port, true, false), *a = all;
        while (a && a->ai_family != AF_INET && a->ai_next) a = a->ai_next;
        if (!a) return false;
        memcpy(&address, a->ai_addr, a->ai_addrlen), size = (socklen_t)a->ai_addrlen;
        freeaddrinfo(all);
        snprintf(last, sizeof last, "%s", key);
    }
    for (int64_t i = 0; i < len; i++) data[i] = (uint8_t)bytes[i];
    return sendto((SOCKET)id, (void *)data, (int)len, MSG_NOSIGNAL, (void *)&address, size) == len;
}

/* Como `sock_receive`; quién lo mandó queda en `sock_from`. -1 si no hay. */
int64_t sock_receive_from(int64_t id) {
    struct sockaddr_storage a;
    socklen_t size = sizeof a;
    int64_t n = recvfrom((SOCKET)id, (void *)data, sizeof data, 0, (void *)&a, &size);
    data_len = n > 0 ? n : 0;
    if (n < 0) return -1;
    name_of(&a, size);
    return n;
}

/* La dirección de este equipo que se usaría para hablar con otro. No envía nada. */
const char *sock_local(const char *host) {
    struct addrinfo *a = lookup(host, 9, true, false);
    from[0] = 0;
    SOCKET s = a ? socket(a->ai_family, a->ai_socktype, a->ai_protocol) : INVALID_SOCKET;
    struct sockaddr_storage me;
    socklen_t size = sizeof me;
    if (s != INVALID_SOCKET && connect(s, a->ai_addr, (socklen_t)a->ai_addrlen) == 0 && getsockname(s, (void *)&me, &size) == 0)
        getnameinfo((const void *)&me, size, from, sizeof from, NULL, 0, NI_NUMERICHOST);
    if (s != INVALID_SOCKET) close(s);
    if (a) freeaddrinfo(a);
    return from;
}

void sock_close(int64_t id) { close((SOCKET)id); }
