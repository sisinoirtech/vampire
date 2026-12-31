/* Teclados, baterías y perillas MIDI. */
#include <stdbool.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

/* Los mensajes que llegaron, de a tres bytes. En Windows y macOS llegan desde otro
 * hilo: hay un solo escritor y un solo lector, así que bastan dos contadores. */
enum { ROOM = 4096, KEPT = 16 };
typedef struct {
    bool used;
    uint8_t rows[ROOM][3];
    uint32_t in, out;
    /* El mensaje a medio llegar. */
    uint8_t part[3];
    int have, need;
    bool hidden;
    intptr_t handle;
} Port;
static Port ports[KEPT];
static char name[256], problem[300];
const char *mi_problem(void) { return problem; }

static void feed(Port *p, uint8_t b) {
    /* Los relojes y avisos cortos caen en medio de otros mensajes. */
    if (b >= 0xF8) return;
    if (b & 0x80) {
        /* Los mensajes largos de fábrica se saltan. */
        p->hidden = b >= 0xF0, p->part[0] = b, p->have = 1, p->need = (b & 0xF0) == 0xC0 || (b & 0xF0) == 0xD0 ? 2 : 3;
        return;
    }
    if (p->hidden || !p->have) return;
    p->part[p->have++] = b;
    if (p->have < p->need) return;
    /* El siguiente puede venir sin repetir el primer byte. */
    p->have = 1;
    uint32_t in = __atomic_load_n(&p->in, __ATOMIC_RELAXED);
    if (in - __atomic_load_n(&p->out, __ATOMIC_ACQUIRE) >= ROOM) return;
    uint8_t *r = p->rows[in % ROOM];
    r[0] = p->part[0], r[1] = p->part[1], r[2] = p->need == 3 ? p->part[2] : 0;
    __atomic_store_n(&p->in, in + 1, __ATOMIC_RELEASE);
}

#ifdef _WIN32
#include <windows.h>
#include <mmsystem.h>
static struct {
    void *lib;
    UINT (WINAPI *count)(void);
    MMRESULT (WINAPI *caps)(UINT_PTR, LPMIDIINCAPSW, UINT);
    MMRESULT (WINAPI *open)(LPHMIDIIN, UINT, DWORD_PTR, DWORD_PTR, DWORD);
    MMRESULT (WINAPI *start)(HMIDIIN);
    MMRESULT (WINAPI *stop)(HMIDIIN);
    MMRESULT (WINAPI *close)(HMIDIIN);
} mm;
static bool ready(void) {
    if (mm.lib) return true;
    HMODULE l = LoadLibraryA("winmm.dll");
    if (!l) return false;
    mm.count = (void *)GetProcAddress(l, "midiInGetNumDevs"), mm.caps = (void *)GetProcAddress(l, "midiInGetDevCapsW"), mm.open = (void *)GetProcAddress(l, "midiInOpen");
    mm.start = (void *)GetProcAddress(l, "midiInStart"), mm.stop = (void *)GetProcAddress(l, "midiInStop"), mm.close = (void *)GetProcAddress(l, "midiInClose");
    return (mm.lib = l) != NULL;
}
static void CALLBACK heard(HMIDIIN h, UINT kind, DWORD_PTR port, DWORD_PTR a, DWORD_PTR b) {
    (void)h, (void)b;
    if (kind != MIM_DATA) return;
    int n = (a & 0xF0) == 0xC0 || (a & 0xF0) == 0xD0 ? 2 : 3;
    for (int i = 0; i < n; i++) feed((Port *)port, (uint8_t)(a >> i * 8));
}
int64_t mi_count(void) { return ready() ? mm.count() : 0; }
const char *mi_name(int64_t i) {
    MIDIINCAPSW c;
    if (!ready() || mm.caps((UINT_PTR)i, &c, sizeof c)) return "";
    WideCharToMultiByte(CP_UTF8, 0, c.szPname, -1, name, sizeof name, NULL, NULL);
    return name;
}
static bool begin(Port *p, int64_t i) {
    HMIDIIN h;
    if (!ready() || mm.open(&h, (UINT)i, (DWORD_PTR)heard, (DWORD_PTR)p, CALLBACK_FUNCTION)) return false;
    return p->handle = (intptr_t)h, !mm.start(h);
}
static void finish(Port *p) { mm.stop((HMIDIIN)p->handle), mm.close((HMIDIIN)p->handle); }
static bool poll_port(Port *p) { return (void)p, true; }

#elif defined(__APPLE__)
#include <dlfcn.h>
/* Lo justo de CoreMIDI, pedido a mano. */
typedef struct { uint64_t when; uint16_t length; uint8_t data[256]; } __attribute__((packed, aligned(4))) Packet;
typedef struct { uint32_t count; Packet first; } __attribute__((packed, aligned(4))) Packets;
static struct {
    void *lib;
    unsigned long (*count)(void);
    uint32_t (*source)(unsigned long);
    int32_t (*client)(const void *, void *, void *, uint32_t *);
    int32_t (*port)(uint32_t, const void *, void (*)(const Packets *, void *, void *), void *, uint32_t *);
    int32_t (*join)(uint32_t, uint32_t, void *);
    int32_t (*drop)(uint32_t);
    int32_t (*text)(uint32_t, const void *, const void **);
    const void *(*string)(const void *, const char *, uint32_t);
    bool (*copy)(const void *, char *, long, uint32_t);
    const void *label;
    uint32_t me;
} mm;
static bool ready(void) {
    if (mm.lib) return true;
    void *m = dlopen("/System/Library/Frameworks/CoreMIDI.framework/CoreMIDI", RTLD_NOW), *f = dlopen("/System/Library/Frameworks/CoreFoundation.framework/CoreFoundation", RTLD_NOW);
    if (!m || !f) return false;
#define GET(l, to, n) if (!(*(void **)&mm.to = dlsym(l, n))) return false
    GET(m, count, "MIDIGetNumberOfSources");
    GET(m, source, "MIDIGetSource");
    GET(m, client, "MIDIClientCreate");
    GET(m, port, "MIDIInputPortCreate");
    GET(m, join, "MIDIPortConnectSource");
    GET(m, drop, "MIDIPortDispose");
    GET(m, text, "MIDIObjectGetStringProperty");
    GET(f, string, "CFStringCreateWithCString");
    GET(f, copy, "CFStringGetCString");
    const void **label = dlsym(m, "kMIDIPropertyDisplayName");
    mm.label = label ? *label : mm.string(NULL, "displayName", 0x08000100);
    if (mm.client(mm.string(NULL, "Vampire", 0x08000100), NULL, NULL, &mm.me)) return false;
    return mm.lib = m, true;
}
static void heard(const Packets *all, void *port, void *unused) {
    (void)unused;
    const Packet *p = &all->first;
    for (uint32_t i = 0; i < all->count; i++) {
        for (int k = 0; k < p->length; k++) feed(port, p->data[k]);
        /* En los procesadores ARM cada paquete parte en un múltiplo de cuatro. */
        p = (const Packet *)(((uintptr_t)(p->data + p->length) + 3) & ~(uintptr_t)3);
    }
}
int64_t mi_count(void) { return ready() ? (int64_t)mm.count() : 0; }
const char *mi_name(int64_t i) {
    const void *t = NULL;
    if (!ready() || mm.text(mm.source((unsigned long)i), mm.label, &t) || !t || !mm.copy(t, name, sizeof name, 0x08000100)) return "";
    return name;
}
static bool begin(Port *p, int64_t i) {
    uint32_t port;
    if (!ready() || mm.port(mm.me, mm.string(NULL, "Entrada", 0x08000100), heard, p, &port)) return false;
    return p->handle = port, !mm.join(port, mm.source((unsigned long)i), NULL);
}
static void finish(Port *p) { mm.drop((uint32_t)p->handle); }
static bool poll_port(Port *p) { return (void)p, true; }

#else
#include <errno.h>
#include <fcntl.h>
#include <unistd.h>
/* En Linux cada puerto es un archivo: /dev/snd/midiC1D0. */
static bool place(int64_t want, char *path, size_t size, int *card) {
    for (int c = 0; c < 32; c++)
        for (int d = 0; d < 8; d++) {
            snprintf(path, size, "/dev/snd/midiC%dD%d", c, d);
            if (access(path, F_OK)) continue;
            *card = c;
            if (!want--) return true;
        }
    return false;
}
int64_t mi_count(void) {
    char path[64];
    int card, n = 0;
    while (place(n, path, sizeof path, &card)) n++;
    return n;
}
const char *mi_name(int64_t i) {
    char path[64], from[64];
    int card;
    if (!place(i, path, sizeof path, &card)) return "";
    snprintf(from, sizeof from, "/proc/asound/card%d/id", card);
    FILE *f = fopen(from, "r");
    if (!f || !fgets(name, sizeof name, f)) snprintf(name, sizeof name, "%s", path);
    if (f) fclose(f);
    return name[strcspn(name, "\n")] = 0, name;
}
static bool begin_at(Port *p, const char *path) {
    int fd = open(path, O_RDONLY | O_NONBLOCK);
    if (fd < 0) return snprintf(problem, sizeof problem, errno == EBUSY ? "otro programa está usando el teclado" : errno == EACCES ? "tu usuario no puede leer `%s`: agrégalo al grupo audio" : "no se pudo abrir `%s`", path), false;
    return p->handle = fd, true;
}
static bool begin(Port *p, int64_t i) {
    char path[64];
    int card;
    return place(i, path, sizeof path, &card) && begin_at(p, path);
}
static void finish(Port *p) { close((int)p->handle); }
static bool poll_port(Port *p) {
    uint8_t data[256];
    ssize_t n;
    while ((n = read((int)p->handle, data, sizeof data)) > 0) for (ssize_t i = 0; i < n; i++) feed(p, data[i]);
    /* Desenchufado. */
    return n == 0 || errno == EAGAIN || errno == EWOULDBLOCK || errno == EINTR;
}
#endif

int64_t mi_open(int64_t i) {
    for (int k = 0; k < KEPT; k++) {
        if (ports[k].used) continue;
        memset(&ports[k], 0, sizeof ports[k]);
        snprintf(problem, sizeof problem, "no se pudo abrir el teclado MIDI");
        if (!begin(&ports[k], i)) return -1;
        return ports[k].used = true, k;
    }
    return snprintf(problem, sizeof problem, "ya hay %d teclados abiertos", KEPT), -1;
}
/* El siguiente mensaje: tres bytes juntos, -1 si no hay más y -2 si se desenchufó. */
int64_t mi_next(int64_t k) {
    Port *p = &ports[k];
    uint32_t out = p->out;
    if (out == __atomic_load_n(&p->in, __ATOMIC_ACQUIRE)) {
        if (!poll_port(p)) return -2;
        if (out == __atomic_load_n(&p->in, __ATOMIC_ACQUIRE)) return -1;
    }
    const uint8_t *r = p->rows[out % ROOM];
    int64_t v = r[0] << 16 | r[1] << 8 | r[2];
    __atomic_store_n(&p->out, out + 1, __ATOMIC_RELEASE);
    return v;
}
void mi_close(int64_t k) { if (ports[k].used) finish(&ports[k]), ports[k].used = false; }
/* Mensajes dados a mano, para repetir una partida o para las pruebas. */
int64_t mi_fake(void) {
    for (int k = 0; k < KEPT; k++) if (!ports[k].used) return memset(&ports[k], 0, sizeof ports[k]), k;
    return -1;
}
int64_t mi_feed(int64_t k, int64_t b) {
    Port *p = &ports[k];
    feed(p, (uint8_t)b);
    if (p->out == p->in) return -1;
    const uint8_t *r = p->rows[p->out++ % ROOM];
    return r[0] << 16 | r[1] << 8 | r[2];
}
