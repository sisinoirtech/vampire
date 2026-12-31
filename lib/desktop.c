/* Lo que el sistema ofrece alrededor de la ventana: ícono, cursores, pantallas,
 * avisos, batería. Si a SDL le falta alguna función, esa parte no hace nada. */
#ifndef _GNU_SOURCE
#define _GNU_SOURCE
#endif
#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

typedef struct { int x, y, w, h; } Area;
typedef struct { uint32_t flags, format; int w, h, pitch; void *pixels; } Surface;
typedef struct { uint32_t screen, format; int w, h; float density, rate; int top, bottom; void *more; } Mode;
typedef struct { uint32_t flags; int id; const char *text; } BoxButton;
typedef struct { uint32_t flags; void *window; const char *title, *message; int count; const BoxButton *buttons; const void *colors; } Box;
typedef const void *(*GiveData)(void *, const char *, size_t *);

#define SDL_FUNCTIONS(F) \
    F(const char *, GetError, (void)) \
    F(void, free, (void *)) \
    F(void *, CreateSurfaceFrom, (int, int, uint32_t, void *, int)) \
    F(void, DestroySurface, (void *)) \
    F(bool, SetWindowIcon, (void *, void *)) \
    F(void *, CreateColorCursor, (void *, int, int)) \
    F(bool, SetCursor, (void *)) \
    F(uint32_t *, GetDisplays, (int *)) \
    F(const char *, GetDisplayName, (uint32_t)) \
    F(bool, GetDisplayBounds, (uint32_t, Area *)) \
    F(bool, GetDisplayUsableBounds, (uint32_t, Area *)) \
    F(float, GetDisplayContentScale, (uint32_t)) \
    F(const Mode *, GetCurrentDisplayMode, (uint32_t)) \
    F(uint32_t, GetDisplayForWindow, (void *)) \
    F(bool, SetWindowPosition, (void *, int, int)) \
    F(float, GetWindowPixelDensity, (void *)) \
    F(bool, GetWindowSafeArea, (void *, Area *)) \
    F(bool, RenderCoordinatesFromWindow, (void *, float, float, float *, float *)) \
    F(bool, ShowMessageBox, (const Box *, int *)) \
    F(int, GetNumLogicalCPUCores, (void)) \
    F(int, GetSystemRAM, (void)) \
    F(const char *, GetPlatform, (void)) \
    F(const char *, GetRendererName, (void *)) \
    F(int, GetPowerInfo, (int *, int *)) \
    F(bool, DisableScreenSaver, (void)) \
    F(bool, EnableScreenSaver, (void)) \
    F(int, GetSystemTheme, (void)) \
    F(bool, SetClipboardData, (GiveData, void (*)(void *), void *, const char **, size_t)) \
    F(void *, GetClipboardData, (const char *, size_t *)) \
    F(uint32_t *, GetGamepads, (int *)) \
    F(void *, GetGamepadFromID, (uint32_t)) \
    F(bool, SetGamepadLED, (void *, uint8_t, uint8_t, uint8_t)) \
    F(bool, SendGamepadEffect, (void *, const void *, int)) \
    F(int, GetGamepadType, (void *)) \
    F(void *, CreateWindow, (const char *, int, int, uint64_t)) \
    F(void, DestroyWindow, (void *)) \
    F(uint32_t, GetWindowID, (void *)) \
    F(void *, CreateRenderer, (void *, const char *)) \
    F(void, DestroyRenderer, (void *)) \
    F(void *, CreateTexture, (void *, uint32_t, int, int, int)) \
    F(void, DestroyTexture, (void *)) \
    F(bool, UpdateTexture, (void *, const void *, const void *, int)) \
    F(bool, RenderTexture, (void *, void *, const void *, const void *)) \
    F(bool, RenderPresent, (void *))

#include "sdl.h"
#ifdef _WIN32
#include <io.h>
#include <process.h>
#else
#include <fcntl.h>
#include <sys/file.h>
#include <unistd.h>
#endif

void *vw_window(void);
void *vw_renderer(void);
bool vw_was_closed(uint32_t id);

/* Solo con una ventana abierta, que ya cargó SDL. */
static bool ready(void) { return vw_window() && sdl_load(); }
const char *dk_error(void) { return message; }

static uint32_t rgba_format(void) {
    const uint32_t one = 1;
    return *(const uint8_t *)&one ? 0x16762004 : 0x16462004;
}

static uint8_t *bytes_of(const int64_t *colors, int64_t count) {
    uint8_t *p = malloc((size_t)count * 4 + 1);
    for (int64_t i = 0; p && i < count; i++)
        for (int c = 0; c < 4; c++) p[i * 4 + c] = (uint8_t)(colors[i] >> (24 - c * 8));
    return p;
}

/* `what` 0 es el ícono y 1, el cursor, que apunta con el punto `x, y`. */
bool dk_picture(int64_t what, const int64_t *colors, int64_t count, int64_t width, int64_t height, int64_t x, int64_t y) {
    if (!ready() || width < 1 || height < 1 || count != width * height) return false;
    uint8_t *p = bytes_of(colors, count);
    if (!p) return false;
    void *s = sdl.CreateSurfaceFrom((int)width, (int)height, rgba_format(), p, (int)width * 4);
    bool ok = false;
    if (s && what == 0) ok = sdl.SetWindowIcon(vw_window(), s);
    if (s && what == 1) {
        void *c = sdl.CreateColorCursor(s, (int)x, (int)y);
        ok = c && sdl.SetCursor(c);
    }
    if (s) sdl.DestroySurface(s);
    free(p);
    return ok;
}

/* ---- Pantallas ---- */

static uint32_t screen_at(int64_t i) {
    int count = 0;
    uint32_t *all = ready() ? sdl.GetDisplays(&count) : NULL, id = 0;
    if (all && i >= 0 && i < count) id = all[i];
    if (all) sdl.free(all);
    return id;
}
int64_t dk_screens(void) {
    int count = 0;
    uint32_t *all = ready() ? sdl.GetDisplays(&count) : NULL;
    if (all) sdl.free(all);
    return count;
}
const char *dk_screen_name(int64_t i) {
    uint32_t id = screen_at(i);
    const char *n = id ? sdl.GetDisplayName(id) : NULL;
    return n ? n : "";
}
/* 0 a 3 el lugar y tamaño, 4 a 7 lo mismo sin las barras del sistema, 8 la escala,
 * 9 los cuadros por segundo y 10 si la ventana está ahí. */
double dk_screen(int64_t i, int64_t what) {
    uint32_t id = screen_at(i);
    if (!id) return 0;
    Area a = {0};
    if (what < 8) {
        what < 4 ? sdl.GetDisplayBounds(id, &a) : sdl.GetDisplayUsableBounds(id, &a);
        const int v[4] = {a.x, a.y, a.w, a.h};
        return v[what % 4];
    }
    if (what == 8) return sdl.GetDisplayContentScale(id);
    if (what == 10) return sdl.GetDisplayForWindow(vw_window()) == id;
    const Mode *m = sdl.GetCurrentDisplayMode(id);
    return m ? m->rate : 0;
}
void dk_go_to(int64_t i) {
    uint32_t id = screen_at(i);
    /* Centrada en esa pantalla. */
    if (id) sdl.SetWindowPosition(vw_window(), (int)(0x2FFF0000u | id), (int)(0x2FFF0000u | id));
}
double dk_density(void) { return ready() ? sdl.GetWindowPixelDensity(vw_window()) : 1; }
/* Lo que no tapan la cámara ni los bordes redondos, en puntos del dibujo. */
double dk_safe(int64_t what) {
    Area a;
    float x0, y0, x1, y1;
    if (!ready() || !sdl.GetWindowSafeArea(vw_window(), &a)) return 0;
    sdl.RenderCoordinatesFromWindow(vw_renderer(), (float)a.x, (float)a.y, &x0, &y0);
    sdl.RenderCoordinatesFromWindow(vw_renderer(), (float)(a.x + a.w), (float)(a.y + a.h), &x1, &y1);
    const double v[4] = {x0, y0, x1 - x0, y1 - y0};
    return v[what & 3];
}

/* ---- Preguntas ---- */

/* Los botones van uno por línea. Entrega cuál se eligió, o -1. */
int64_t dk_ask(const char *title, const char *text, const char *buttons, int64_t kind) {
    if (!sdl_load()) return -1;
    static char names[1024];
    BoxButton b[8];
    int n = 0, picked = -1;
    snprintf(names, sizeof names, "%s", buttons);
    for (char *p = names; *p && n < 8;) {
        char *end = strchr(p, '\n');
        if (end) *end = 0;
        b[n] = (BoxButton){n == 0 ? 1u : 0u, n, p}, n++;
        if (!end) break;
        p = end + 1;
    }
    /* Escape elige el último. */
    if (n > 1) b[n - 1].flags = 2;
    const uint32_t kinds[3] = {0x40, 0x20, 0x10};
    Box box = {kinds[kind % 3] | 0x80, vw_window(), title, text, n, b, NULL};
    return sdl.ShowMessageBox(&box, &picked) ? picked : -1;
}

/* ---- El equipo ---- */

/* 0 núcleos, 1 memoria en MB, 2 batería (-1 si no hay), 3 si está enchufado, 4 si
 * usa el modo oscuro y 5 segundos de batería. */
int64_t dk_info(int64_t what) {
    if (!sdl_load()) return -1;
    if (what == 0) return sdl.GetNumLogicalCPUCores();
    if (what == 1) return sdl.GetSystemRAM();
    if (what == 4) return sdl.GetSystemTheme() == 2;
    int seconds = -1, percent = -1, state = sdl.GetPowerInfo(&seconds, &percent);
    return what == 2 ? percent : what == 3 ? state != 1 : seconds;
}
const char *dk_name(int64_t what) {
    const char *n = NULL;
    if (what == 0 && sdl_load()) n = sdl.GetPlatform();
    if (what == 1 && ready()) n = sdl.GetRendererName(vw_renderer());
    return n ? n : "";
}
void dk_awake(bool on) { if (sdl_load()) on ? sdl.DisableScreenSaver() : sdl.EnableScreenSaver(); }

const char *dk_variable(const char *name) {
#ifdef _WIN32
    static char kept[32768];
    static wchar_t wide[32768], key[512];
    MultiByteToWideChar(CP_UTF8, 0, name, -1, key, 512);
    if (!GetEnvironmentVariableW(key, wide, 32768)) return NULL;
    WideCharToMultiByte(CP_UTF8, 0, wide, -1, kept, sizeof kept, NULL, NULL);
    return kept;
#else
    return getenv(name);
#endif
}

/* Falso si el programa ya está abierto. El candado se suelta al terminar, aunque el
 * programa se caiga. */
bool dk_only(const char *name) {
#ifdef _WIN32
    static HANDLE lock;
    static wchar_t wide[256];
    MultiByteToWideChar(CP_UTF8, 0, name, -1, wide, 256);
    if (lock) return true;
    lock = CreateMutexW(NULL, TRUE, wide);
    if (lock && GetLastError() == ERROR_ALREADY_EXISTS) return CloseHandle(lock), lock = NULL, false;
    return true;
#else
    static int lock = -1;
    char path[512];
    const char *dir = getenv("XDG_RUNTIME_DIR");
    if (!dir) dir = getenv("TMPDIR");
    snprintf(path, sizeof path, "%s/%s-%d.lock", dir ? dir : "/tmp", name, (int)getuid());
    if (lock >= 0) return true;
    lock = open(path, O_CREAT | O_RDWR | O_CLOEXEC, 0600);
    if (lock < 0) return true;
    if (flock(lock, LOCK_EX | LOCK_NB)) return close(lock), lock = -1, false;
    return true;
#endif
}

/* ---- Portapapeles ---- */

static uint8_t *kept_png;
static size_t kept_len;
static const void *give(void *user, const char *mime, size_t *len) {
    (void)user, (void)mime;
    return *len = kept_len, kept_png;
}
bool dk_copy_png(const uint8_t *data, int64_t len) {
    static const char *kinds[1] = {"image/png"};
    if (!ready()) return false;
    free(kept_png);
    kept_png = malloc((size_t)len + 1), kept_len = kept_png ? (size_t)len : 0;
    if (kept_png) memcpy(kept_png, data, (size_t)len);
    return kept_png && sdl.SetClipboardData(give, NULL, NULL, kinds, 1);
}
static uint8_t *pasted;
static size_t pasted_len;
int64_t dk_paste_png(void) {
    if (!ready()) return 0;
    if (pasted) sdl.free(pasted);
    pasted_len = 0;
    pasted = sdl.GetClipboardData("image/png", &pasted_len);
    return pasted ? (int64_t)pasted_len : 0;
}
int64_t dk_pasted(int64_t i) { return pasted && i >= 0 && (size_t)i < pasted_len ? pasted[i] : 0; }

/* ---- Mandos ---- */

static void *pad_at(int64_t i) {
    int count = 0;
    uint32_t *all = ready() ? sdl.GetGamepads(&count) : NULL;
    void *p = all && i >= 0 && i < count ? sdl.GetGamepadFromID(all[i]) : NULL;
    if (all) sdl.free(all);
    return p;
}
bool dk_pad_light(int64_t i, int64_t r, int64_t g, int64_t b) {
    void *p = pad_at(i);
    return p && sdl.SetGamepadLED(p, (uint8_t)r, (uint8_t)g, (uint8_t)b);
}
/* 2 y 3 son de Xbox, 4 a 6 de PlayStation, 7 a 10 de Nintendo. */
int64_t dk_pad_kind(int64_t i) {
    void *p = pad_at(i);
    return p ? sdl.GetGamepadType(p) : 0;
}
/* Los gatillos de un DualSense. `mode`: 0 sueltos, 1 resistencia desde `from`, 2 un
 * tope entre `from` y `to`, y 6 vibración. */
bool dk_pad_trigger(int64_t i, bool right, int64_t mode, double from, double to, double force) {
    void *p = pad_at(i);
    if (!p || sdl.GetGamepadType(p) != 6) return false;
    uint8_t state[47] = {0}, *t = state + (right ? 10 : 21);
    state[0] = right ? 0x04 : 0x08;
    const uint8_t a = (uint8_t)(from * 255), b = (uint8_t)(to * 255), f = (uint8_t)(force * 255);
    t[0] = mode == 0 ? 5 : (uint8_t)mode;
    if (mode == 1) t[1] = a, t[2] = f;
    if (mode == 2) t[1] = a, t[2] = b, t[3] = f;
    if (mode == 6) t[1] = 20, t[2] = f, t[3] = a;
    return sdl.SendGamepadEffect(p, state, sizeof state);
}

/* ---- Otras ventanas ---- */

typedef struct { void *window, *renderer, *texture; int w, h; } Extra;
static Extra extras[16];

int64_t dk_open(const char *title, int64_t width, int64_t height) {
    if (!ready()) return -1;
    for (int i = 0; i < 16; i++) {
        Extra *e = &extras[i];
        if (e->window) continue;
        e->window = sdl.CreateWindow(title, (int)width, (int)height, 0x20);
        e->renderer = e->window ? sdl.CreateRenderer(e->window, NULL) : NULL;
        e->texture = e->renderer ? sdl.CreateTexture(e->renderer, rgba_format(), 1, (int)width, (int)height) : NULL;
        e->w = (int)width, e->h = (int)height;
        if (e->texture) return i;
        if (e->renderer) sdl.DestroyRenderer(e->renderer);
        if (e->window) sdl.DestroyWindow(e->window);
        *e = (Extra){0};
        return -1;
    }
    return -1;
}
static Extra *extra_at(int64_t i) { return i >= 0 && i < 16 && extras[i].window ? &extras[i] : NULL; }
void dk_close(int64_t i) {
    Extra *e = extra_at(i);
    if (!e) return;
    sdl.DestroyTexture(e->texture), sdl.DestroyRenderer(e->renderer), sdl.DestroyWindow(e->window);
    *e = (Extra){0};
}
bool dk_is_open(int64_t i) {
    Extra *e = extra_at(i);
    if (!e || !vw_window()) return false;
    if (!vw_was_closed(sdl.GetWindowID(e->window))) return true;
    dk_close(i);
    return false;
}
bool dk_show(int64_t i, const int64_t *colors, int64_t count, int64_t width, int64_t height) {
    Extra *e = extra_at(i);
    if (!e || width != e->w || height != e->h || count != width * height) return false;
    uint8_t *p = bytes_of(colors, count);
    bool ok = p && sdl.UpdateTexture(e->texture, NULL, p, (int)width * 4);
    free(p);
    return ok && sdl.RenderTexture(e->renderer, e->texture, NULL, NULL) && sdl.RenderPresent(e->renderer);
}

/* ---- Un ícono junto al reloj ---- */

typedef void (*TrayCall)(void *, void *);
static struct {
    void *(*CreateTray)(void *, const char *);
    void *(*CreateTrayMenu)(void *);
    void *(*InsertTrayEntryAt)(void *, int, const char *, uint32_t);
    void (*SetTrayEntryCallback)(void *, TrayCall, void *);
    void (*DestroyTray)(void *);
} tray_api;
static void *tray;
static int picked = -1;
static void pick(void *user, void *entry) { (void)entry, picked = (int)(intptr_t)user; }

bool dk_tray(const char *tip, const char *entries, const int64_t *colors, int64_t count, int64_t width, int64_t height) {
    if (!ready()) return false;
    void *lib = sdl_library();
    if (!lib) return false;
#ifdef _WIN32
#define FIND(name) *(void **)&tray_api.name = (void *)GetProcAddress((HMODULE)lib, "SDL_" #name)
#else
#define FIND(name) *(void **)&tray_api.name = dlsym(lib, "SDL_" #name)
#endif
    FIND(CreateTray), FIND(CreateTrayMenu), FIND(InsertTrayEntryAt), FIND(SetTrayEntryCallback), FIND(DestroyTray);
    if (!tray_api.CreateTray || !tray_api.InsertTrayEntryAt) return false;
    if (tray) tray_api.DestroyTray(tray), tray = NULL;
    uint8_t *p = count == width * height && count > 0 ? bytes_of(colors, count) : NULL;
    void *s = p ? sdl.CreateSurfaceFrom((int)width, (int)height, rgba_format(), p, (int)width * 4) : NULL;
    tray = tray_api.CreateTray(s, tip);
    if (s) sdl.DestroySurface(s);
    free(p);
    void *menu = tray ? tray_api.CreateTrayMenu(tray) : NULL;
    char names[1024];
    snprintf(names, sizeof names, "%s", entries);
    char *at = names;
    for (int i = 0; menu && *at; i++) {
        char *end = strchr(at, '\n');
        if (end) *end = 0;
        void *e = tray_api.InsertTrayEntryAt(menu, -1, at, 1);
        if (e) tray_api.SetTrayEntryCallback(e, pick, (void *)(intptr_t)i);
        if (!end) break;
        at = end + 1;
    }
    return menu != NULL;
}
/* Qué opción se eligió desde la última vez, o -1. */
int64_t dk_tray_picked(void) {
    int p = picked;
    picked = -1;
    return p;
}
