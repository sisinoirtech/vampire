/* Ventana, dibujo, teclado y ratón, sobre SDL 3.
 *
 * SDL se busca al abrir la ventana, no al compilar: para crear un juego no hace
 * falta tener sus archivos de desarrollo, y si falta se puede explicar qué
 * hacer. Por eso aquí se repite la parte de sus declaraciones que se usa, que
 * SDL garantiza que no cambia dentro de la versión 3.
 *
 * Hay una sola ventana. Los colores van de 0 a 255 y los puntos de una figura
 * llegan como una lista x, y, x, y... */
#include <stdbool.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#ifdef _WIN32
#include <windows.h>
#undef CreateWindow /* Windows le da otro significado a este nombre. */
#else
#include <dlfcn.h>
#endif

typedef struct { float x, y; } Point;
typedef struct { float x, y, w, h; } Rect;
typedef struct { float r, g, b, a; } FloatColor;
typedef struct { Point position; FloatColor color; Point texture; } Vertex;
/* `input` es el código de una tecla o el número de un botón, según el evento. */
typedef union {
    struct { uint32_t type, reserved; uint64_t time; uint32_t window, device, input, key; uint16_t mod, raw; bool down, repeat; } key;
    struct { uint32_t type, reserved; uint64_t time; uint32_t window, device; uint8_t input; } button;
    uint8_t space[128];
} Event;

enum {
    INIT_VIDEO = 0x20,
    EVENT_QUIT = 0x100,
    EVENT_KEY_DOWN = 0x300,
    EVENT_BUTTON_DOWN = 0x401,
    WINDOW_RESIZABLE = 0x20,
    WINDOW_HIGH_DENSITY = 0x2000,
    PRESENT_LETTERBOX = 2,
    BLEND = 1,
    KEYS = 512
};

/* Resultado, nombre y parámetros de cada función de SDL. */
#define SDL_FUNCTIONS(F) \
    F(bool, Init, (uint32_t)) \
    F(void, Quit, (void)) \
    F(const char *, GetError, (void)) \
    F(void *, CreateWindow, (const char *, int, int, uint64_t)) \
    F(void, DestroyWindow, (void *)) \
    F(void *, CreateRenderer, (void *, const char *)) \
    F(void, DestroyRenderer, (void *)) \
    F(bool, SetRenderVSync, (void *, int)) \
    F(bool, SetRenderLogicalPresentation, (void *, int, int, int)) \
    F(bool, RenderCoordinatesFromWindow, (void *, float, float, float *, float *)) \
    F(bool, SetRenderDrawBlendMode, (void *, uint32_t)) \
    F(bool, SetRenderDrawColor, (void *, uint8_t, uint8_t, uint8_t, uint8_t)) \
    F(bool, SetRenderScale, (void *, float, float)) \
    F(bool, RenderClear, (void *)) \
    F(bool, RenderFillRect, (void *, const Rect *)) \
    F(bool, RenderLine, (void *, float, float, float, float)) \
    F(bool, RenderGeometry, (void *, void *, const Vertex *, int, const int *, int)) \
    F(bool, RenderDebugText, (void *, float, float, const char *)) \
    F(bool, RenderPresent, (void *)) \
    F(void *, RenderReadPixels, (void *, const void *)) \
    F(bool, ReadSurfacePixel, (void *, int, int, uint8_t *, uint8_t *, uint8_t *, uint8_t *)) \
    F(void, DestroySurface, (void *)) \
    F(bool, PollEvent, (Event *)) \
    F(const bool *, GetKeyboardState, (int *)) \
    F(int, GetScancodeFromName, (const char *)) \
    F(uint32_t, GetMouseState, (float *, float *)) \
    F(uint64_t, GetTicksNS, (void)) \
    F(void, DelayNS, (uint64_t))

#define DECLARE(ret, name, params) ret (*name) params;
static struct { SDL_FUNCTIONS(DECLARE) } sdl;

static void *window, *renderer;
static int logical_width, logical_height;
/* `pressed` cuenta lo que se apretó en este cuadro, aunque ya se haya soltado. */
static bool vsync, down[KEYS], pressed[KEYS];
static uint32_t buttons_down, buttons_pressed;
static uint64_t last_frame;
static char message[512];

static void *open_library(void) {
#ifdef _WIN32
    return (void *)LoadLibraryW(L"SDL3.dll");
#else
    static const char *const names[] = {
#ifdef __APPLE__
        "libSDL3.0.dylib", "/opt/homebrew/lib/libSDL3.0.dylib", "/usr/local/lib/libSDL3.0.dylib",
#else
        "libSDL3.so.0",
#endif
    };
    for (size_t i = 0; i < sizeof names / sizeof *names; i++) {
        void *lib = dlopen(names[i], RTLD_NOW | RTLD_LOCAL);
        if (lib) return lib;
    }
    return NULL;
#endif
}

static bool load(void) {
    static bool ready;
    if (ready) return true;
    void *lib = open_library();
    if (!lib) {
        snprintf(message, sizeof message, "no se encontró SDL 3, que Vampire usa para abrir ventanas; "
#if defined(_WIN32)
            "descarga SDL3.dll de https://github.com/libsdl-org/SDL/releases y déjala junto a tu programa");
#elif defined(__APPLE__)
            "instálalo con: brew install sdl3");
#else
            "instala el paquete libsdl3 de tu sistema (en algunos se llama sdl3 o SDL3)");
#endif
        return false;
    }
#ifdef _WIN32
#define FIND(ret, name, params) *(void **)&sdl.name = (void *)GetProcAddress((HMODULE)lib, "SDL_" #name);
#else
#define FIND(ret, name, params) *(void **)&sdl.name = dlsym(lib, "SDL_" #name);
#endif
#define CHECK(ret, name, params) \
    if (!sdl.name) { \
        snprintf(message, sizeof message, "a esta versión de SDL 3 le falta SDL_" #name); \
        return false; \
    }
    SDL_FUNCTIONS(FIND)
    SDL_FUNCTIONS(CHECK)
    ready = true;
    return true;
}

static const char *sdl_error(const char *what) {
    snprintf(message, sizeof message, "%s: %s", what, sdl.GetError());
    return message;
}

void vw_close(void) {
    if (renderer) sdl.DestroyRenderer(renderer);
    if (window) sdl.DestroyWindow(window), sdl.Quit();
    window = renderer = NULL;
}

/* Entrega NULL si se abrió, o el motivo por el que no. */
const char *vw_open(const char *title, int64_t width, int64_t height) {
    if (window) return "ya hay una ventana abierta";
    if (!load()) return message;
    if (!sdl.Init(INIT_VIDEO)) return sdl_error("no se pudo iniciar SDL");
    window = sdl.CreateWindow(title, (int)width, (int)height, WINDOW_RESIZABLE | WINDOW_HIGH_DENSITY);
    if (!window) {
        sdl_error("no se pudo abrir la ventana");
        sdl.Quit();
        return message;
    }
    renderer = sdl.CreateRenderer(window, NULL);
    if (!renderer) {
        sdl_error("no se pudo dibujar en la ventana");
        vw_close();
        return message;
    }
    logical_width = (int)width, logical_height = (int)height;
    /* El dibujo conserva su tamaño lógico aunque la ventana cambie. */
    sdl.SetRenderLogicalPresentation(renderer, logical_width, logical_height, PRESENT_LETTERBOX);
    sdl.SetRenderDrawBlendMode(renderer, BLEND);
    vsync = sdl.SetRenderVSync(renderer, 1);
    memset(down, 0, sizeof down);
    memset(pressed, 0, sizeof pressed);
    buttons_down = buttons_pressed = 0;
    last_frame = 0;
    return NULL;
}

/* Muestra lo dibujado y lee el teclado y el ratón. Entrega los segundos que
 * pasaron desde la vez anterior, o -1 si cerraron la ventana. */
double vw_next_frame(void) {
    if (!window) return -1;
    if (last_frame) {
        sdl.RenderPresent(renderer);
        uint64_t used = sdl.GetTicksNS() - last_frame, frame = 1000000000 / 60;
        if (!vsync && used < frame) sdl.DelayNS(frame - used);
    }
    memset(pressed, 0, sizeof pressed);
    buttons_pressed = 0;
    Event e;
    bool quit = false;
    while (sdl.PollEvent(&e)) {
        if (e.key.type == EVENT_QUIT) quit = true;
        if (e.key.type == EVENT_KEY_DOWN && !e.key.repeat && e.key.input < KEYS) pressed[e.key.input] = true;
        if (e.button.type == EVENT_BUTTON_DOWN) buttons_pressed |= UINT32_C(1) << ((e.button.input - 1) & 31);
    }
    if (quit) {
        vw_close();
        return -1;
    }
    int count;
    const bool *keys = sdl.GetKeyboardState(&count);
    memcpy(down, keys, (size_t)(count < KEYS ? count : KEYS) * sizeof *keys);
    buttons_down = sdl.GetMouseState(NULL, NULL);
    uint64_t now = sdl.GetTicksNS();
    double seconds = last_frame ? (double)(now - last_frame) / 1e9 : 0;
    last_frame = now ? now : 1;
    /* Después de una pausa larga, el juego sigue donde estaba en vez de saltar. */
    return seconds > 0.1 ? 0.1 : seconds;
}

/* Número de una tecla por su nombre, o 0 si no existe. */
int64_t vw_key(const char *name) { return window ? sdl.GetScancodeFromName(name) : 0; }

bool vw_key_down(int64_t key) { return key > 0 && key < KEYS && (down[key] || pressed[key]); }
bool vw_key_pressed(int64_t key) { return key > 0 && key < KEYS && pressed[key]; }

/* Botones: 1 izquierdo, 2 central y 3 derecho. */
bool vw_mouse_down(int64_t button) { return (buttons_down | buttons_pressed) >> (button - 1) & 1; }
bool vw_mouse_pressed(int64_t button) { return buttons_pressed >> (button - 1) & 1; }

static Point mouse(void) {
    Point w = {0, 0}, p = {0, 0};
    if (!window) return p;
    sdl.GetMouseState(&w.x, &w.y);
    sdl.RenderCoordinatesFromWindow(renderer, w.x, w.y, &p.x, &p.y);
    return p;
}
double vw_mouse_x(void) { return mouse().x; }
double vw_mouse_y(void) { return mouse().y; }

static bool color(int64_t r, int64_t g, int64_t b, int64_t a) {
    return window && sdl.SetRenderDrawColor(renderer, (uint8_t)r, (uint8_t)g, (uint8_t)b, (uint8_t)a);
}

void vw_clear(int64_t r, int64_t g, int64_t b) {
    if (color(r, g, b, 255)) sdl.RenderClear(renderer);
}

void vw_rect(double x, double y, double w, double h, int64_t r, int64_t g, int64_t b, int64_t a) {
    Rect rect = {(float)x, (float)y, (float)w, (float)h};
    if (color(r, g, b, a)) sdl.RenderFillRect(renderer, &rect);
}

void vw_line(double ax, double ay, double bx, double by, int64_t r, int64_t g, int64_t b, int64_t a) {
    if (color(r, g, b, a)) sdl.RenderLine(renderer, (float)ax, (float)ay, (float)bx, (float)by);
}

/* Una figura sin entradas, como un triángulo o un rombo. */
void vw_polygon(const double *points, int64_t count, int64_t r, int64_t g, int64_t b, int64_t a) {
    int64_t corners = count / 2;
    if (!window || corners < 3 || corners > 4096) return;
    Vertex *v = malloc((size_t)(corners - 2) * 3 * sizeof *v);
    if (!v) return;
    FloatColor c = {(float)r / 255, (float)g / 255, (float)b / 255, (float)a / 255};
    int n = 0;
    for (int64_t i = 1; i + 1 < corners; i++) {
        int64_t corner[3] = {0, i, i + 1};
        for (int j = 0; j < 3; j++) {
            v[n].position = (Point){(float)points[corner[j] * 2], (float)points[corner[j] * 2 + 1]};
            v[n].color = c;
            v[n++].texture = (Point){0, 0};
        }
    }
    sdl.RenderGeometry(renderer, NULL, v, n, NULL, 0);
    free(v);
}

/* Letras simples de 8x8 puntos, agrandadas `scale` veces. */
void vw_text(double x, double y, const char *text, double scale, int64_t r, int64_t g, int64_t b, int64_t a) {
    if (!color(r, g, b, a) || !(scale > 0)) return;
    float s = (float)scale;
    sdl.SetRenderScale(renderer, s, s);
    sdl.RenderDebugText(renderer, (float)x / s, (float)y / s, text);
    sdl.SetRenderScale(renderer, 1, 1);
}

/* El color de un punto como 0xRRGGBB, o -1 si está fuera de la ventana. */
int64_t vw_pixel(int64_t x, int64_t y) {
    if (!window || x < 0 || y < 0 || x >= logical_width || y >= logical_height) return -1;
    void *s = sdl.RenderReadPixels(renderer, NULL);
    if (!s) return -1;
    /* Los primeros campos de SDL_Surface son flags, format, w y h. */
    const int32_t *size = (const int32_t *)s;
    int w = size[2], h = size[3];
    uint8_t r = 0, g = 0, b = 0;
    bool ok = sdl.ReadSurfacePixel(s, (int)(x * w / logical_width), (int)(y * h / logical_height), &r, &g, &b, NULL);
    sdl.DestroySurface(s);
    return ok ? (int64_t)r << 16 | g << 8 | b : -1;
}
