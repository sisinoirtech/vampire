/* Ventana, dibujo, teclado y ratón, sobre SDL 3.
 *
 * Hay una sola ventana. Los colores van de 0 a 255 y los puntos de una figura
 * llegan como una lista x, y, x, y... */
#include <math.h>
#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

typedef struct { float x, y; } Point;
typedef struct { float x, y, w, h; } Rect;
typedef struct { float r, g, b, a; } FloatColor;
typedef struct { Point position; FloatColor color; Point texture; } Vertex;
/* `input` es el código de una tecla o el número de un botón, según el evento. */
typedef union {
    struct { uint32_t type, reserved; uint64_t time; uint32_t window, device, input, key; uint16_t mod, raw; bool down, repeat; } key;
    struct { uint32_t type, reserved; uint64_t time; uint32_t window, device; uint8_t input; } button;
    struct { uint32_t type, reserved; uint64_t time; uint32_t window, device; float x, y; } wheel;
    struct { uint32_t type, reserved; uint64_t time; uint32_t window; const char *text; } text;
    struct { uint32_t type, reserved; uint64_t time; uint32_t window; float x, y; const char *source, *data; } drop;
    /* Lápiz: `axis` 0 es la presión, 1 y 2 la inclinación. */
    struct { uint32_t type, reserved; uint64_t time; uint32_t window, pen, state; float x, y; union { uint32_t axis; bool eraser; } what; float value; } pen;
    struct { uint32_t type, reserved; uint64_t time, touch, finger; float x, y, dx, dy, pressure; } finger;
    uint8_t space[128];
} Event;

enum {
    INIT_VIDEO = 0x20,
    EVENT_QUIT = 0x100,
    EVENT_CLOSE = 0x210,
    EVENT_PEN_AWAY = 0x1301,
    EVENT_PEN_DOWN = 0x1302,
    EVENT_PEN_UP = 0x1303,
    EVENT_PEN_MOVE = 0x1306,
    EVENT_PEN_AXIS = 0x1307,
    EVENT_KEY_DOWN = 0x300,
    EVENT_KEY_UP = 0x301,
    EVENT_TEXT = 0x303,
    EVENT_BUTTON_DOWN = 0x401,
    EVENT_BUTTON_UP = 0x402,
    EVENT_WHEEL = 0x403,
    EVENT_FINGER_DOWN = 0x700,
    EVENT_FINGER_UP = 0x701,
    EVENT_FINGER_MOVE = 0x702,
    EVENT_FINGER_CANCELED = 0x703,
    EVENT_DROP_FILE = 0x1000,
    WINDOW_RESIZABLE = 0x20,
    WINDOW_HIGH_DENSITY = 0x2000,
    PRESENT_LETTERBOX = 2,
    BLEND = 1,
    SCALE_NEAREST = 0,
    FLIP_HORIZONTAL = 1,
    TEXTURE_STATIC = 0,
    TEXTURE_TARGET = 2,
    FINGERS = 10,
    KEYS = 512
};

/* Resultado, nombre y parámetros de cada función de SDL. */
#define SDL_FUNCTIONS(F) \
    F(bool, InitSubSystem, (uint32_t)) \
    F(void, QuitSubSystem, (uint32_t)) \
    F(const char *, GetError, (void)) \
    F(void *, CreateWindow, (const char *, int, int, uint64_t)) \
    F(void, DestroyWindow, (void *)) \
    F(uint32_t, GetWindowID, (void *)) \
    F(void *, CreateRenderer, (void *, const char *)) F(int, GetNumRenderDrivers, (void)) F(const char *, GetRenderDriver, (int)) \
    F(void, DestroyRenderer, (void *)) \
    F(bool, SetRenderVSync, (void *, int)) \
    F(bool, SetRenderLogicalPresentation, (void *, int, int, int)) \
    F(bool, RenderCoordinatesFromWindow, (void *, float, float, float *, float *)) \
    F(bool, SetRenderDrawBlendMode, (void *, uint32_t)) \
    F(bool, SetRenderDrawColor, (void *, uint8_t, uint8_t, uint8_t, uint8_t)) \
    F(bool, RenderClear, (void *)) \
    F(bool, RenderFillRect, (void *, const Rect *)) \
    F(bool, RenderLine, (void *, float, float, float, float)) \
    F(bool, RenderGeometry, (void *, void *, const Vertex *, int, const int *, int)) \
    F(bool, RenderPresent, (void *)) \
    F(void *, CreateTexture, (void *, uint32_t, int, int, int)) \
    F(bool, UpdateTexture, (void *, const void *, const void *, int)) \
    F(bool, SetTextureBlendMode, (void *, uint32_t)) \
    F(uint32_t, ComposeCustomBlendMode, (int, int, int, int, int, int)) \
    F(bool, SetTextureScaleMode, (void *, int)) \
    F(bool, SetTextureColorMod, (void *, uint8_t, uint8_t, uint8_t)) \
    F(bool, SetTextureAlphaMod, (void *, uint8_t)) \
    F(bool, RenderTextureRotated, (void *, void *, const Rect *, const Rect *, double, const Point *, int)) \
    F(void *, RenderReadPixels, (void *, const void *)) \
    F(bool, ReadSurfacePixel, (void *, int, int, uint8_t *, uint8_t *, uint8_t *, uint8_t *)) \
    F(void, DestroySurface, (void *)) \
    F(bool, PollEvent, (Event *)) \
    F(const bool *, GetKeyboardState, (int *)) \
    F(int, GetScancodeFromName, (const char *)) \
    F(const char *, GetScancodeName, (int)) \
    F(uint32_t, GetMouseState, (float *, float *)) \
    F(bool, SetWindowTitle, (void *, const char *)) \
    F(bool, SetWindowFullscreen, (void *, bool)) \
    F(bool, SetWindowSize, (void *, int, int)) \
    F(bool, GetWindowSize, (void *, int *, int *)) \
    F(bool, SetWindowPosition, (void *, int, int)) \
    F(bool, GetWindowPosition, (void *, int *, int *)) \
    F(bool, SetWindowBordered, (void *, bool)) \
    F(bool, SetWindowAlwaysOnTop, (void *, bool)) \
    F(bool, SetWindowOpacity, (void *, float)) \
    F(bool, MinimizeWindow, (void *)) \
    F(bool, MaximizeWindow, (void *)) \
    F(bool, RestoreWindow, (void *)) \
    F(uint64_t, GetWindowFlags, (void *)) \
    F(bool, ShowCursor, (void)) \
    F(bool, HideCursor, (void)) \
    F(void *, CreateSystemCursor, (int)) \
    F(bool, SetCursor, (void *)) \
    F(void, WarpMouseInWindow, (void *, float, float)) \
    F(bool, SetWindowRelativeMouseMode, (void *, bool)) \
    F(uint32_t, GetRelativeMouseState, (float *, float *)) \
    F(bool, SetClipboardText, (const char *)) \
    F(char *, GetClipboardText, (void)) \
    F(bool, OpenURL, (const char *)) \
    F(bool, ShowSimpleMessageBox, (uint32_t, const char *, const char *, void *)) \
    F(void, ShowOpenFileDialog, (void (*)(void *, const char *const *, int), void *, void *, const void *, int, const char *, bool)) \
    F(void, ShowSaveFileDialog, (void (*)(void *, const char *const *, int), void *, void *, const void *, int, const char *)) \
    F(bool, GamepadHasSensor, (void *, int)) \
    F(bool, SetGamepadSensorEnabled, (void *, int, bool)) \
    F(bool, GetGamepadSensorData, (void *, int, float *, int)) \
    F(bool, StartTextInput, (void *)) \
    F(bool, StopTextInput, (void *)) \
    F(uint32_t, GetDisplayForWindow, (void *)) \
    F(bool, GetDisplayBounds, (uint32_t, int *)) \
    F(bool, SetRenderClipRect, (void *, const int *)) \
    F(bool, SetRenderTarget, (void *, void *)) \
    F(void *, ConvertSurface, (void *, uint32_t)) \
    F(void, DestroyTexture, (void *)) \
    F(uint32_t *, GetGamepads, (int *)) \
    F(void *, OpenGamepad, (uint32_t)) \
    F(void, CloseGamepad, (void *)) \
    F(uint32_t, GetGamepadID, (void *)) \
    F(const char *, GetGamepadName, (void *)) \
    F(int16_t, GetGamepadAxis, (void *, int)) \
    F(bool, GetGamepadButton, (void *, int)) \
    F(bool, RumbleGamepad, (void *, uint16_t, uint16_t, uint32_t)) \
    F(void, free, (void *)) \
    F(uint64_t, GetTicksNS, (void)) \
    F(void, DelayNS, (uint64_t))

#include "sdl.h"
#include "font.h"

static void *window, *renderer;
static int logical_width, logical_height;
/* `pressed` cuenta lo que se apretó en este cuadro, aunque ya se haya soltado. */
static bool vsync, down[KEYS], pressed[KEYS];
static int last_key; /* la última que se apretó en este cuadro */
static uint32_t buttons_down, buttons_pressed, buttons_released;
static bool released[KEYS];
/* Lo que llegó en este cuadro: rueda, letras, archivos soltados y dedos. */
static double wheel_x, wheel_y;
static char typed[1024], *dropped;
typedef struct { uint64_t id; double x, y, pressure; bool on, fresh; } Finger;
static Finger fingers[FINGERS];
static bool captured;
static double relative_x, relative_y;
/* Una imagen se reconoce por su posición y por cuántas ventanas se habían
 * abierto: así, las de una ventana cerrada no se confunden con las de otra. */
static void **textures;
/* De cada imagen: 1 es suave, 2 ya tiene sus copias chicas y 4 es un lienzo. */
static uint8_t *traits;
static int64_t texture_count, texture_cap, windows_opened;
static uint64_t last_frame;
/* Cuadros por segundo como máximo (0 es sin límite), cuántas veces se mandó a
 * dibujar y cuántos triángulos fueron en este cuadro y en el anterior. */
static double most_frames;
static int64_t calls, triangles, last_calls, last_triangles;
static struct { double x, y, pressure, tilt_x, tilt_y; bool here, down, eraser; } pen;
/* Las ventanas de más que alguien quiso cerrar; las maneja `desktop.c`. */
static uint32_t closed[16];
static int closed_count;

/* Mandos conectados. Los botones guardan si están apretados y si lo estaban en
 * el cuadro anterior. */
enum { PADS = 8, PAD_BUTTONS = 26, PAD_AXES = 6 };
typedef struct { void *pad; bool now[PAD_BUTTONS], before[PAD_BUTTONS]; double axes[PAD_AXES]; } Pad;
static Pad pads[PADS];
static bool pads_ready;

static const char *sdl_error(const char *what) {
    snprintf(message, sizeof message, "%s: %s", what, sdl.GetError());
    return message;
}

void vw_close(void) {
    for (int i = 0; i < PADS; i++) {
        if (pads[i].pad) sdl.CloseGamepad(pads[i].pad);
        pads[i] = (Pad){0};
    }
    if (pads_ready) sdl.QuitSubSystem(0x2000), pads_ready = false;
    memset(fingers, 0, sizeof fingers);
    captured = false;
    /* Las imágenes se liberan con el dibujante. */
    if (renderer) sdl.DestroyRenderer(renderer);
    if (window) sdl.DestroyWindow(window), sdl.QuitSubSystem(INIT_VIDEO);
    window = renderer = NULL;
    texture_count = 0;
}

/* Con qué dibujar; NULL deja que elija SDL. El 3D necesita OpenGL. */
static const char *driver;
/* En un teléfono no hay ventanas: ocupa todo, sin la barra de la hora. */
#if defined(__ANDROID__) || (defined(__APPLE__) && TARGET_OS_IPHONE)
#define WHOLE_SCREEN 1
#else
#define WHOLE_SCREEN 0
#endif
/* Los teléfonos y navegadores solo tienen la versión chica de OpenGL. */
#if defined(__EMSCRIPTEN__) || defined(__ANDROID__) || (defined(__APPLE__) && TARGET_OS_IPHONE)
void vw_use_opengl(void) { driver = "opengles2"; }
#else
void vw_use_opengl(void) { driver = "opengl"; }
#endif
/* Las formas de dibujar que hay en este equipo: vulkan, metal, direct3d12... */
int64_t vw_drivers(void) { return sdl_load() ? sdl.GetNumRenderDrivers() : 0; }
const char *vw_driver(int64_t i) { return sdl.GetRenderDriver((int)i); }
void vw_use_driver(const char *name) {
    static char kept[40];
    snprintf(kept, sizeof kept, "%s", name), driver = *kept ? kept : NULL;
}

/* Entrega NULL si se abrió, o el motivo por el que no. */
const char *vw_open(const char *title, int64_t width, int64_t height) {
    if (window) return "ya hay una ventana abierta";
    if (!sdl_load()) return message;
    if (!sdl.InitSubSystem(INIT_VIDEO)) return sdl_error("no se pudo iniciar SDL");
    window = sdl.CreateWindow(title, (int)width, (int)height, WINDOW_RESIZABLE | WINDOW_HIGH_DENSITY | WHOLE_SCREEN);
    if (!window) {
        sdl_error("no se pudo abrir la ventana");
        sdl.QuitSubSystem(INIT_VIDEO);
        return message;
    }
    renderer = sdl.CreateRenderer(window, driver);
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
    windows_opened++;
    return NULL;
}

/* Muestra lo dibujado y lee el teclado y el ratón. Entrega los segundos que
 * pasaron desde la vez anterior, o -1 si cerraron la ventana. */
/* Mira los mandos. Uno que se conecta toma el primer lugar libre, y lo conserva
 * hasta que se desconecta. */
static void read_pads(void) {
    if (!pads_ready) return;
    int count = 0;
    uint32_t *ids = sdl.GetGamepads(&count);
    for (int i = 0; i < PADS; i++) {
        if (!pads[i].pad) continue;
        uint32_t id = sdl.GetGamepadID(pads[i].pad);
        bool here = false;
        for (int k = 0; k < count; k++) {
            if (ids[k] == id) here = true, ids[k] = 0;
        }
        if (!here) sdl.CloseGamepad(pads[i].pad), pads[i] = (Pad){0};
    }
    for (int k = 0; k < count; k++) {
        if (!ids[k]) continue;
        for (int i = 0; i < PADS; i++) {
            if (!pads[i].pad) {
                pads[i].pad = sdl.OpenGamepad(ids[k]);
                break;
            }
        }
    }
    sdl.free(ids);
    for (int i = 0; i < PADS; i++) {
        Pad *p = &pads[i];
        if (!p->pad) continue;
        memcpy(p->before, p->now, sizeof p->now);
        for (int b = 0; b < PAD_BUTTONS; b++) p->now[b] = sdl.GetGamepadButton(p->pad, b);
        for (int a = 0; a < PAD_AXES; a++) {
            double v = sdl.GetGamepadAxis(p->pad, a) / 32767.0;
            p->axes[a] = v < -1 ? -1 : v;
        }
    }
}

/* Los archivos soltados, uno por línea. */
static void take_file(const char *path) {
    size_t old = dropped ? strlen(dropped) : 0;
    char *more = realloc(dropped, old + strlen(path) + 2);
    if (!more) return;
    dropped = more;
    sprintf(dropped + old, "%s%s", old ? "\n" : "", path);
}

/* Las posiciones de los dedos van de 0 a 1. */
static void take_finger(const Event *e) {
    int at = -1;
    for (int i = 0; i < FINGERS; i++) {
        if (fingers[i].on && fingers[i].id == e->finger.finger) at = i;
    }
    if (e->finger.type == EVENT_FINGER_UP || e->finger.type == EVENT_FINGER_CANCELED) {
        if (at >= 0) fingers[at].on = false;
        return;
    }
    for (int i = 0; i < FINGERS && at < 0; i++) {
        if (!fingers[i].on) at = i, fingers[i].fresh = fingers[i].on = true;
    }
    if (at < 0) return;
    int w = 1, h = 1;
    float x, y;
    sdl.GetWindowSize(window, &w, &h);
    sdl.RenderCoordinatesFromWindow(renderer, e->finger.x * (float)w, e->finger.y * (float)h, &x, &y);
    fingers[at].id = e->finger.finger, fingers[at].x = x, fingers[at].y = y, fingers[at].pressure = e->finger.pressure;
}

static void take_pen(const Event *e) {
    float x, y;
    pen.here = e->pen.type != EVENT_PEN_AWAY;
    if (!pen.here) {
        pen.down = false;
        return;
    }
    sdl.RenderCoordinatesFromWindow(renderer, e->pen.x, e->pen.y, &x, &y);
    pen.x = x, pen.y = y;
    if (e->pen.type == EVENT_PEN_DOWN) pen.down = true, pen.eraser = e->pen.what.eraser;
    if (e->pen.type == EVENT_PEN_UP) pen.down = false, pen.pressure = 0;
    if (e->pen.type == EVENT_PEN_AXIS && e->pen.what.axis == 0) pen.pressure = e->pen.value;
    if (e->pen.type == EVENT_PEN_AXIS && e->pen.what.axis == 1) pen.tilt_x = e->pen.value;
    if (e->pen.type == EVENT_PEN_AXIS && e->pen.what.axis == 2) pen.tilt_y = e->pen.value;
}

#ifdef __EMSCRIPTEN__
#include <emscripten.h>
/* Espera a que el navegador quiera otro cuadro. */
EM_ASYNC_JS(void, vw_browser_frame, (void), { await new Promise((next) => requestAnimationFrame(next)); });
#endif
double vw_next_frame(void) {
    if (!window) return -1;
    if (last_frame) {
        sdl.RenderPresent(renderer);
#ifdef __EMSCRIPTEN__
        vw_browser_frame();
#endif
#if WHOLE_SCREEN
        /* Lo que sobra a los lados queda negro, y no con lo del cuadro anterior. */
        sdl.SetRenderDrawColor(renderer, 0, 0, 0, 255), sdl.RenderClear(renderer);
#endif
        uint64_t used = sdl.GetTicksNS() - last_frame;
        double most = most_frames > 0 ? most_frames : vsync ? 0 : 60;
        uint64_t frame = most > 0 ? (uint64_t)(1e9 / most) : 0;
        if (most_frames >= 0 && used < frame) sdl.DelayNS(frame - used);
    }
    last_calls = calls, last_triangles = triangles, calls = triangles = 0;
    memset(pressed, 0, sizeof pressed), memset(released, 0, sizeof released);
    buttons_pressed = buttons_released = 0;
    wheel_x = wheel_y = 0, typed[0] = 0;
    free(dropped), dropped = NULL;
    for (int i = 0; i < FINGERS; i++) fingers[i].fresh = false;
    Event e;
    bool quit = false;
    while (sdl.PollEvent(&e)) {
        if (e.key.type == EVENT_QUIT) quit = true;
        if (e.key.type == EVENT_CLOSE) {
            if (e.key.window == sdl.GetWindowID(window)) quit = true;
            else if (closed_count < 16) closed[closed_count++] = e.key.window;
        }
        if (e.pen.type >= EVENT_PEN_AWAY && e.pen.type <= EVENT_PEN_AXIS) take_pen(&e);
        if (e.key.type == EVENT_KEY_DOWN && !e.key.repeat && e.key.input < KEYS) pressed[e.key.input] = true, last_key = (int)e.key.input;
        if (e.button.type == EVENT_BUTTON_DOWN) buttons_pressed |= UINT32_C(1) << ((e.button.input - 1) & 31);
        if (e.key.type == EVENT_KEY_UP && e.key.input < KEYS) released[e.key.input] = true;
        if (e.button.type == EVENT_BUTTON_UP) buttons_released |= UINT32_C(1) << ((e.button.input - 1) & 31);
        if (e.wheel.type == EVENT_WHEEL) wheel_x += e.wheel.x, wheel_y += e.wheel.y;
        if (e.text.type == EVENT_TEXT && strlen(typed) + strlen(e.text.text) < sizeof typed) strcat(typed, e.text.text);
        if (e.drop.type == EVENT_DROP_FILE && e.drop.data) take_file(e.drop.data);
        if (e.finger.type >= EVENT_FINGER_DOWN && e.finger.type <= EVENT_FINGER_CANCELED) take_finger(&e);
    }
    if (quit) {
        vw_close();
        return -1;
    }
    int count;
    const bool *keys = sdl.GetKeyboardState(&count);
    memcpy(down, keys, (size_t)(count < KEYS ? count : KEYS) * sizeof *keys);
    buttons_down = sdl.GetMouseState(NULL, NULL);
    if (captured) {
        float x, y;
        sdl.GetRelativeMouseState(&x, &y);
        relative_x = x, relative_y = y;
    }
    read_pads();
    uint64_t now = sdl.GetTicksNS();
    double seconds = last_frame ? (double)(now - last_frame) / 1e9 : 0;
    last_frame = now ? now : 1;
    /* Después de una pausa larga, el juego sigue donde estaba en vez de saltar. */
    return seconds > 0.1 ? 0.1 : seconds;
}

bool vw_key_released(int64_t key) { return key > 0 && key < KEYS && released[key]; }
bool vw_mouse_released(int64_t button) { return buttons_released >> ((button - 1) & 31) & 1; }
double vw_wheel(bool sideways) { return sideways ? wheel_x : wheel_y; }
const char *vw_typed(void) { return typed; }
const char *vw_dropped(void) { return dropped ? dropped : ""; }
bool vw_finger_on(int64_t i) { return i >= 0 && i < FINGERS && fingers[i].on; }
bool vw_finger_fresh(int64_t i) { return vw_finger_on(i) && fingers[i].fresh; }
double vw_finger_x(int64_t i) { return vw_finger_on(i) ? fingers[i].x : 0; }
double vw_finger_y(int64_t i) { return vw_finger_on(i) ? fingers[i].y : 0; }
double vw_finger_pressure(int64_t i) { return vw_finger_on(i) ? fingers[i].pressure : 0; }

/* 0 si está cerca, 1 si toca, 2 si es la goma, 3 y 4 el lugar, 5 la presión, 6 y
 * 7 la inclinación en grados. */
double vw_pen(int64_t what) {
    switch (what) {
        case 0: return pen.here;
        case 1: return pen.down;
        case 2: return pen.eraser;
        case 3: return pen.x;
        case 4: return pen.y;
        case 5: return pen.pressure;
        case 6: return pen.tilt_x;
        default: return pen.tilt_y;
    }
}

/* ---- La ventana ---- */

/* Para `desktop.c`. */
void *vw_window(void) { return window; }
bool vw_was_closed(uint32_t id) {
    for (int i = 0; i < closed_count; i++)
        if (closed[i] == id) return closed[i] = closed[--closed_count], true;
    return false;
}
/* Negativo: sin ningún límite. */
void vw_limit(double frames) { most_frames = frames; }
void vw_vsync(int64_t how) { if (window) vsync = sdl.SetRenderVSync(renderer, (int)how) && how; }
/* Cambia el tamaño del dibujo y cómo entra en la ventana: 0 tal cual, 1 estirado,
 * 2 con franjas, 3 lleno aunque se corte y 4 por puntos enteros. */
void vw_fit(int64_t width, int64_t height, int64_t how) {
    if (!window || width < 1 || height < 1) return;
    logical_width = (int)width, logical_height = (int)height;
    sdl.SetRenderLogicalPresentation(renderer, logical_width, logical_height, (int)how);
}
int64_t vw_stat(int64_t what) { return what == 0 ? last_calls : last_triangles; }

void vw_title(const char *title) { if (window) sdl.SetWindowTitle(window, title); }
void vw_size(int64_t w, int64_t h) { if (window) sdl.SetWindowSize(window, (int)w, (int)h); }
void vw_place(int64_t x, int64_t y) { if (window) sdl.SetWindowPosition(window, (int)x, (int)y); }
void vw_opacity(double a) { if (window) sdl.SetWindowOpacity(window, (float)a); }
/* 0 pantalla completa, 1 bordes, 2 siempre encima, 3 letras del teclado, 4 ratón
 * capturado y 5 cursor a la vista. */
void vw_option(int64_t what, bool on) {
    if (!window) return;
    if (what == 0) sdl.SetWindowFullscreen(window, on);
    if (what == 1) sdl.SetWindowBordered(window, on);
    if (what == 2) sdl.SetWindowAlwaysOnTop(window, on);
    if (what == 3) on ? sdl.StartTextInput(window) : sdl.StopTextInput(window);
    if (what == 4) sdl.SetWindowRelativeMouseMode(window, on), captured = on, relative_x = relative_y = 0;
    if (what == 5) on ? sdl.ShowCursor() : sdl.HideCursor();
}
/* 0 achicar, 1 agrandar y 2 volver al tamaño normal. */
void vw_state(int64_t what) {
    if (!window) return;
    if (what == 0) sdl.MinimizeWindow(window);
    if (what == 1) sdl.MaximizeWindow(window);
    if (what == 2) sdl.RestoreWindow(window);
}
/* 0 ancho, 1 alto, 2 y 3 posición, 4 y 5 tamaño de la pantalla, 6 si tiene el
 * teclado y 7 si está a pantalla completa. */
int64_t vw_info(int64_t what) {
    if (!window) return 0;
    int a = 0, b = 0, screen[4] = {0};
    if (what < 2) return sdl.GetWindowSize(window, &a, &b), what == 0 ? a : b;
    if (what < 4) return sdl.GetWindowPosition(window, &a, &b), what == 2 ? a : b;
    if (what < 6) return sdl.GetDisplayBounds(sdl.GetDisplayForWindow(window), screen), screen[what - 2];
    return (sdl.GetWindowFlags(window) & (what == 6 ? 0x200 : 1)) != 0;
}
double vw_relative(bool vertical) { return vertical ? relative_y : relative_x; }
void vw_warp(double x, double y) {
    int w, h;
    if (window && sdl.GetWindowSize(window, &w, &h))
        sdl.WarpMouseInWindow(window, (float)(x * w / logical_width), (float)(y * h / logical_height));
}
void vw_cursor(int64_t kind) {
    static void *cursors[20];
    if (!window || kind < 0 || kind >= 20) return;
    if (!cursors[kind]) cursors[kind] = sdl.CreateSystemCursor((int)kind);
    if (cursors[kind]) sdl.SetCursor(cursors[kind]);
}
void vw_copy(const char *text) { if (window) sdl.SetClipboardText(text); }
const char *vw_paste(void) {
    static char *text;
    if (!window) return "";
    if (text) sdl.free(text);
    text = sdl.GetClipboardText();
    return text ? text : "";
}
/* Un aviso del sistema; espera a que se cierre. */
void vw_alert(const char *title, const char *text) { if (sdl_load()) sdl.ShowSimpleMessageBox(0x40, title, text, window); }

/* La respuesta puede llegar desde otro hilo. 0 nada, 1 esperando y 2 lista. */
static int asking;
static char *answer;
static void answered(void *unused, const char *const *files, int filter) {
    (void)unused, (void)filter;
    size_t len = 1;
    for (int i = 0; files && files[i]; i++) len += strlen(files[i]) + 1;
    char *all = calloc(len, 1);
    for (int i = 0; all && files && files[i]; i++) strcat(strcat(all, files[i]), "\n");
    answer = all;
    __atomic_store_n(&asking, 2, __ATOMIC_RELEASE);
}
/* `kind`: 0 abrir uno, 1 abrir varios y 2 guardar. `types` es como "png;jpg". */
bool vw_ask_file(int64_t kind, const char *name, const char *types, const char *start) {
#ifdef __EMSCRIPTEN__
    return false; /* el navegador no presta sus carpetas */
#endif
    if (!window || __atomic_load_n(&asking, __ATOMIC_ACQUIRE)) return false;
    static struct { const char *name, *pattern; } filter;
    static char names[128], patterns[256];
    snprintf(names, sizeof names, "%s", name), snprintf(patterns, sizeof patterns, "%s", types);
    filter.name = names, filter.pattern = patterns;
    asking = 1;
    const char *place = *start ? start : NULL;
    if (kind == 2) sdl.ShowSaveFileDialog(answered, NULL, window, *types ? &filter : NULL, *types ? 1 : 0, place);
    else sdl.ShowOpenFileDialog(answered, NULL, window, *types ? &filter : NULL, *types ? 1 : 0, place, kind == 1);
    return true;
}
bool vw_file_ready(void) { return __atomic_load_n(&asking, __ATOMIC_ACQUIRE) == 2; }
const char *vw_file_answer(void) {
    static char *kept;
    if (!vw_file_ready()) return "";
    free(kept);
    kept = answer, answer = NULL, asking = 0;
    return kept ? kept : "";
}

/* 1 es hacia dónde se inclina y 2, cuánto gira. */
double vw_pad_sensor(int64_t pad, int64_t kind, int64_t axis) {
    float v[3] = {0};
    if (pad < 0 || pad >= PADS || !pads[pad].pad || axis < 0 || axis > 2 || !sdl.GamepadHasSensor(pads[pad].pad, (int)kind)) return 0;
    sdl.SetGamepadSensorEnabled(pads[pad].pad, (int)kind, true);
    sdl.GetGamepadSensorData(pads[pad].pad, (int)kind, v, 3);
    return v[axis];
}

bool vw_url(const char *url) { return window && sdl.OpenURL(url); }

/* Los mandos se piden aparte: un juego que no los usa no los abre. Entrega
 * cuántos hay. */
int64_t vw_pads(void) {
    if (!window) return 0;
    if (!pads_ready) {
        pads_ready = sdl.InitSubSystem(0x2000 /* GAMEPAD */);
        read_pads();
    }
    int64_t n = 0;
    for (int i = 0; i < PADS; i++) n += pads[i].pad != NULL;
    return n;
}
static Pad *pad_at(int64_t i) { return i >= 0 && i < PADS && pads[i].pad ? &pads[i] : NULL; }
const char *vw_pad_name(int64_t i) {
    Pad *p = pad_at(i);
    const char *name = p ? sdl.GetGamepadName(p->pad) : NULL;
    return name ? name : "";
}
double vw_pad_axis(int64_t i, int64_t axis) {
    Pad *p = pad_at(i);
    return p && axis >= 0 && axis < PAD_AXES ? p->axes[axis] : 0;
}
/* 0 suelto, 1 apretado, 2 recién apretado. */
int64_t vw_pad_button(int64_t i, int64_t button) {
    Pad *p = pad_at(i);
    if (!p || button < 0 || button >= PAD_BUTTONS || !p->now[button]) return 0;
    return p->before[button] ? 1 : 2;
}
void vw_pad_rumble(int64_t i, double strength, double seconds) {
    Pad *p = pad_at(i);
    double s = strength < 0 ? 0 : strength > 1 ? 1 : strength;
    if (p) sdl.RumbleGamepad(p->pad, (uint16_t)(s * 65535), (uint16_t)(s * 65535), (uint32_t)(seconds * 1000));
}

/* Número de una tecla por su nombre, o 0 si no existe. */
const char *vw_last_key(void) { return window && last_key && pressed[last_key] ? sdl.GetScancodeName(last_key) : ""; }
int64_t vw_key(const char *name) {
    /* Los nombres que uno escribe sin pensar. */
    static const char *const also[][2] = {{"enter", "return"}, {"esc", "escape"}, {"shift", "left shift"}, {"ctrl", "left ctrl"}, {"control", "left ctrl"}, {"alt", "left alt"}, {"del", "delete"}, {"page up", "pageup"}, {"page down", "pagedown"}};
    if (!window) return 0;
    for (size_t i = 0; i < sizeof also / sizeof *also; i++) if (!strcmp(name, also[i][0])) name = also[i][1];
    return sdl.GetScancodeFromName(name);
}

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
    if (color(r, g, b, a)) calls++, triangles += 2, sdl.RenderFillRect(renderer, &rect);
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
    calls++, triangles += n / 3;
    sdl.RenderGeometry(renderer, NULL, v, n, NULL, 0);
    free(v);
}

/* ---- Figuras con bordes suaves ---- */

typedef struct { Vertex *v; int count, cap; } Shape;

static void corner(Shape *s, double x, double y, FloatColor c, double a) {
    if (s->count == s->cap) {
        int cap = s->cap ? s->cap * 2 : 256;
        Vertex *more = realloc(s->v, (size_t)cap * sizeof *more);
        if (!more) return;
        s->v = more, s->cap = cap;
    }
    c.a *= (float)a;
    s->v[s->count++] = (Vertex){{(float)x, (float)y}, c, {0, 0}};
}

static void quad(Shape *s, const double *p, FloatColor c, const double *a) {
    static const int order[6] = {0, 1, 2, 0, 2, 3};
    for (int i = 0; i < 6; i++) corner(s, p[order[i] * 2], p[order[i] * 2 + 1], c, a[order[i]]);
}

static void draw_shape(Shape *s) {
    calls++, triangles += s->count / 3;
    if (s->count >= 3) sdl.RenderGeometry(renderer, NULL, s->v, s->count, NULL, 0);
    free(s->v);
}

/* Una figura cerrada de cualquier forma. `order` son sus triángulos y `soft`,
 * cuántos puntos mide el borde que se desvanece. */
void vw_fill(const double *p, int64_t len, const int64_t *order, int64_t order_len, double soft, int64_t r, int64_t g, int64_t b, int64_t a) {
    int n = (int)(len / 2);
    if (!window || n < 3) return;
    FloatColor c = {(float)r / 255, (float)g / 255, (float)b / 255, (float)a / 255};
    double area = 0;
    for (int i = 0; i < n; i++) {
        int j = (i + 1) % n;
        area += p[i * 2] * p[j * 2 + 1] - p[j * 2] * p[i * 2 + 1];
    }
    double side = area > 0 ? 1 : -1;
    double *in = malloc((size_t)n * 4 * sizeof *in);
    if (!in) return;
    double *out = in + n * 2;
    for (int i = 0; i < n; i++) {
        const double *q = p + (i + n - 1) % n * 2, *h = p + i * 2, *k = p + (i + 1) % n * 2;
        double ax = h[0] - q[0], ay = h[1] - q[1], bx = k[0] - h[0], by = k[1] - h[1];
        double la = sqrt(ax * ax + ay * ay), lb = sqrt(bx * bx + by * by);
        if (la > 0) ax /= la, ay /= la;
        if (lb > 0) bx /= lb, by /= lb;
        double nx = (ay + by) * side, ny = -(ax + bx) * side, l = nx * nx + ny * ny;
        double m = l > 0.2 ? soft / l : 0;
        in[i * 2] = h[0] - nx * m, in[i * 2 + 1] = h[1] - ny * m;
        out[i * 2] = h[0] + nx * m, out[i * 2 + 1] = h[1] + ny * m;
    }
    Shape s = {0};
    if (order_len >= 3) {
        for (int64_t i = 0; i + 2 < order_len; i += 3)
            for (int j = 0; j < 3; j++)
                if (order[i + j] >= 0 && order[i + j] < n) corner(&s, in[order[i + j] * 2], in[order[i + j] * 2 + 1], c, 1);
    } else {
        for (int i = 1; i + 1 < n; i++) corner(&s, in[0], in[1], c, 1), corner(&s, in[i * 2], in[i * 2 + 1], c, 1), corner(&s, in[i * 2 + 2], in[i * 2 + 3], c, 1);
    }
    static const double fade[4] = {1, 1, 0, 0};
    for (int i = 0; soft > 0 && i < n; i++) {
        int j = (i + 1) % n;
        double e[8] = {in[i * 2], in[i * 2 + 1], in[j * 2], in[j * 2 + 1], out[j * 2], out[j * 2 + 1], out[i * 2], out[i * 2 + 1]};
        quad(&s, e, c, fade);
    }
    free(in);
    draw_shape(&s);
}

static void round_end(Shape *s, double x, double y, double radius, double from, double to, double soft, FloatColor c) {
    int parts = 4 + (int)(radius * fabs(to - from) / 4);
    if (parts > 48) parts = 48;
    double in = radius - soft / 2 > 0 ? radius - soft / 2 : 0, out = radius + soft / 2;
    static const double fade[4] = {1, 1, 0, 0};
    for (int i = 0; i < parts; i++) {
        double a = from + (to - from) * i / parts, b = from + (to - from) * (i + 1) / parts;
        double ca = cos(a), sa = sin(a), cb = cos(b), sb = sin(b);
        corner(s, x, y, c, 1), corner(s, x + ca * in, y + sa * in, c, 1), corner(s, x + cb * in, y + sb * in, c, 1);
        double e[8] = {x + ca * in, y + sa * in, x + cb * in, y + sb * in, x + cb * out, y + sb * out, x + ca * out, y + sa * out};
        quad(s, e, c, fade);
    }
}

/* Una línea por varios puntos. Cada uno son tres números: x, y y su grosor. `cap`
 * es la punta: 0 recta, 1 redonda y 2 cuadrada. `join`: 0 en ángulo y 1 redonda. */
void vw_stroke(const double *p, int64_t len, bool loop, int64_t cap, int64_t join, double soft, int64_t r, int64_t g, int64_t b, int64_t a) {
    int n = (int)(len / 3);
    if (!window || n < 2) return;
    FloatColor c = {(float)r / 255, (float)g / 255, (float)b / 255, (float)a / 255};
    Shape s = {0};
    static const double fade[4] = {0, 0, 1, 1}, full[4] = {1, 1, 1, 1};
    int parts = loop ? n : n - 1;
    /* La dirección de cada tramo. */
    double *way = calloc((size_t)parts * 2 + 2, sizeof *way);
    if (!way) return;
    for (int i = 0; i < parts; i++) {
        const double *f = p + i * 3, *t = p + (i + 1) % n * 3;
        double x = t[0] - f[0], y = t[1] - f[1], l = sqrt(x * x + y * y);
        way[i * 2] = l > 0 ? x / l : i ? way[i * 2 - 2] : 1, way[i * 2 + 1] = l > 0 ? y / l : i ? way[i * 2 - 1] : 0;
    }
    for (int i = 0; i < parts; i++) {
        double e[2][2], w[2][2]; /* lugar y lado en cada punta del tramo */
        for (int k = 0; k < 2; k++) {
            int at = (i + k) % n, before = loop ? (at + parts - 1) % parts : at - 1, after = loop ? at % parts : at;
            const double *h = p + at * 3;
            double x = way[i * 2], y = way[i * 2 + 1], nx = -y, ny = x;
            e[k][0] = h[0], e[k][1] = h[1];
            if (before >= 0 && after < parts) {
                /* El ángulo se reparte entre los dos tramos, si no es muy cerrado. */
                double mx = -(way[before * 2 + 1] + way[after * 2 + 1]), my = way[before * 2] + way[after * 2];
                double l = mx * mx + my * my;
                if (l > 1) nx = mx * 2 / l, ny = my * 2 / l;
            } else if (cap == 2) {
                e[k][0] += (k ? x : -x) * h[2] / 2, e[k][1] += (k ? y : -y) * h[2] / 2;
            }
            w[k][0] = nx, w[k][1] = ny;
        }
        double half[2] = {p[i * 3 + 2] / 2, p[(i + 1) % n * 3 + 2] / 2};
        /* Una línea más fina que un punto se ve más tenue. */
        double thin = half[0] * 2 < soft ? half[0] * 2 / soft : 1;
        FloatColor d = c;
        d.a *= (float)thin;
        for (int side = -1; side <= 1; side += 2) {
            double q[8];
            for (int k = 0; k < 2; k++) {
                double in = half[k] - soft / 2 > 0 ? half[k] - soft / 2 : 0, out = in + soft;
                int m = k ? 1 : 0;
                q[m * 2] = e[k][0] + w[k][0] * out * side, q[m * 2 + 1] = e[k][1] + w[k][1] * out * side;
                q[(3 - m) * 2] = e[k][0] + w[k][0] * in * side, q[(3 - m) * 2 + 1] = e[k][1] + w[k][1] * in * side;
            }
            quad(&s, q, d, fade);
            double body[8] = {q[6], q[7], q[4], q[5], e[1][0], e[1][1], e[0][0], e[0][1]};
            quad(&s, body, d, full);
        }
    }
    for (int i = 0; i < n; i++) {
        const double *h = p + i * 3;
        bool end = !loop && (i == 0 || i == n - 1);
        double x = way[(i < parts ? i : parts - 1) * 2], y = way[(i < parts ? i : parts - 1) * 2 + 1];
        if (end && cap == 1 && h[2] > soft) {
            double at = atan2(y, x) + (i ? -1.5707963267948966 : 1.5707963267948966);
            round_end(&s, h[0], h[1], h[2] / 2, at, at + 3.141592653589793, soft, c);
        } else if (!end) {
            int before = (i + parts - 1) % parts;
            double dot = x * way[before * 2] + y * way[before * 2 + 1], cross = way[before * 2] * y - way[before * 2 + 1] * x;
            if ((join == 1 && dot < 0.98) || dot < -0.5) {
                double from = atan2(way[before * 2 + 1], way[before * 2]) + (cross > 0 ? -1.5707963267948966 : 1.5707963267948966);
                double turn = atan2(cross, dot);
                round_end(&s, h[0], h[1], h[2] / 2, from, from + turn, soft, c);
            }
        }
    }
    free(way);
    draw_shape(&s);
}

static void *texture_at(int64_t id);

/* Muchos dibujos de la misma imagen de una sola vez. Cada uno son doce números:
 * la parte (x, y, ancho y alto), dónde va el pivote, la escala en x e y, el giro
 * en radianes, el pivote de 0 a 1 y el color como 0xRRGGBBAA. */
void vw_batch(int64_t id, const double *d, int64_t len, double width, double height) {
    void *t = id ? texture_at(id) : NULL;
    int n = (int)(len / 12);
    if (!window || (id && !t) || n < 1) return;
    Vertex *v = malloc((size_t)n * 4 * sizeof *v);
    int *o = malloc((size_t)n * 6 * sizeof *o);
    for (int i = 0; v && o && i < n; i++, d += 12) {
        double w = d[2] * d[6], h = d[3] * d[7], co = cos(d[8]), si = sin(d[8]);
        uint32_t rgba = (uint32_t)(int64_t)d[11];
        FloatColor c = {(float)(rgba >> 24) / 255, (float)(rgba >> 16 & 255) / 255, (float)(rgba >> 8 & 255) / 255, (float)(rgba & 255) / 255};
        for (int k = 0; k < 4; k++) {
            double u = k == 1 || k == 2, q = k >= 2, x = (u - d[9]) * w, y = (q - d[10]) * h;
            v[i * 4 + k] = (Vertex){{(float)(d[4] + x * co - y * si), (float)(d[5] + x * si + y * co)}, c,
                {(float)((d[0] + u * d[2]) / width), (float)((d[1] + q * d[3]) / height)}};
        }
        static const int order[6] = {0, 1, 2, 0, 2, 3};
        for (int k = 0; k < 6; k++) o[i * 6 + k] = i * 4 + order[k];
    }
    if (v && o) {
        calls++, triangles += n * 2;
        sdl.SetTextureColorMod(t, 255, 255, 255), sdl.SetTextureAlphaMod(t, 255);
        sdl.RenderGeometry(renderer, t, v, n * 4, o, n * 6);
    }
    free(v), free(o);
}

/* Guarda una imagen de 4 bytes por punto. Entrega su número, o 0 si no pudo. */
static void *texture_at(int64_t id) {
    int64_t i = (id & 0xFFFFFFFF) - 1;
    return window && id >> 32 == windows_opened && i >= 0 && i < texture_count ? textures[i] : NULL;
}

/* Guarda una imagen y entrega su número. */
static int64_t keep(void *t) {
    if (texture_count == texture_cap) {
        int64_t cap = texture_cap ? texture_cap * 2 : 16;
        void **more = realloc(textures, (size_t)cap * sizeof *more);
        if (!more) return 0;
        textures = more;
        uint8_t *also = realloc(traits, (size_t)cap);
        if (!also) return 0;
        traits = also, texture_cap = cap;
    }
    sdl.SetTextureBlendMode(t, BLEND);
    traits[texture_count] = 0;
    textures[texture_count++] = t;
    return windows_opened << 32 | texture_count;
}

static int64_t add_texture(const void *pixels, int64_t width, int64_t height) {
    if (!window) return 0;
    const uint32_t one = 1;
    uint32_t rgba = *(const uint8_t *)&one ? 0x16762004 : 0x16462004;
    void *t = sdl.CreateTexture(renderer, rgba, TEXTURE_STATIC, (int)width, (int)height);
    if (!t) return 0;
    sdl.UpdateTexture(t, NULL, pixels, (int)width * 4);
    /* Los dibujos de puntos se agrandan sin volverse borrosos. */
    sdl.SetTextureScaleMode(t, SCALE_NEAREST);
    return keep(t);
}

/* Para `render3d.c`, que dibuja con la misma ventana. */
void *vw_renderer(void) { return renderer; }
void *vw_texture(int64_t id) { return texture_at(id); }
int64_t vw_generation(void) { return windows_opened; }
int64_t vw_adopt(void *texture) { return keep(texture); }

int64_t vw_image(void *pixels, int64_t width, int64_t height) { return add_texture(pixels, width, height); }

/* La misma imagen a partir de colores 0xRRGGBBAA, uno por punto. */
int64_t vw_image_from(const int64_t *colors, int64_t count, int64_t width, int64_t height) {
    if (width < 1 || height < 1 || width > 16384 || height > 16384 || count != width * height) return 0;
    uint8_t *pixels = malloc((size_t)count * 4);
    if (!pixels) return 0;
    for (int64_t i = 0; i < count; i++)
        for (int c = 0; c < 4; c++) pixels[i * 4 + c] = (uint8_t)(colors[i] >> (24 - c * 8));
    int64_t id = add_texture(pixels, width, height);
    free(pixels);
    return id;
}

bool vw_is_open(void) { return window != NULL; }

/* Dibuja la parte `s` de una imagen en el lugar `d`, girada en grados alrededor
 * del punto `px, py`, contado desde la esquina de `d`. */
void vw_draw(int64_t id, double sx, double sy, double sw, double sh, double dx, double dy, double dw, double dh,
             double angle, double px, double py, bool flip, int64_t r, int64_t g, int64_t b, int64_t a) {
    int64_t i = (id & 0xFFFFFFFF) - 1;
    if (!texture_at(id)) return;
    Rect from = {(float)sx, (float)sy, (float)sw, (float)sh}, to = {(float)dx, (float)dy, (float)dw, (float)dh};
    Point pivot = {(float)px, (float)py};
    sdl.SetTextureColorMod(textures[i], (uint8_t)r, (uint8_t)g, (uint8_t)b);
    sdl.SetTextureAlphaMod(textures[i], (uint8_t)a);
    calls++, triangles += 2;
    sdl.RenderTextureRotated(renderer, textures[i], &from, &to, angle, &pivot, flip ? FLIP_HORIZONTAL : 0);
}

/* La posición en `font` de la próxima letra de un texto UTF-8, o -1 si no se
 * dibuja. Avanza `*s`. */
static int next_letter(const char **s) {
    const uint8_t *p = (const uint8_t *)*s;
    int size = p[0] < 0x80 ? 1 : p[0] < 0xE0 ? 2 : p[0] < 0xF0 ? 3 : 4;
    uint32_t c = size == 1 ? p[0] : p[0] & (0x7F >> size);
    for (int i = 1; i < size; i++) {
        if ((p[i] & 0xC0) != 0x80) {
            size = i;
            break;
        }
        c = c << 6 | (p[i] & 0x3F);
    }
    *s += size;
    /* Comillas, guiones y puntos suspensivos de imprenta. */
    if (c == 0x2018 || c == 0x2019) c = 0x27;
    if (c == 0x201C || c == 0x201D) c = '"';
    if (c == 0x2013 || c == 0x2014) c = '-';
    if (c <= ' ' || (c > '~' && c <= 0xA0)) return -1;
    return c <= '~' ? (int)c - '!' : c <= 0xFF ? (int)c - 0xA1 + 94 : FONT_LETTERS - 1;
}

/* Las letras van en una imagen propia, de 16 por fila. */
static void *font_texture(void) {
    static int64_t id;
    if (id >> 32 == windows_opened) return textures[(id & 0xFFFFFFFF) - 1];
    static uint8_t pixels[96 * 128 * 4];
    for (int i = 0; i < FONT_LETTERS; i++)
        for (int y = 0; y < 8; y++)
            for (int x = 0; x < 8; x++)
                memset(pixels + (((i / 16) * 8 + y) * 128 + (i % 16) * 8 + x) * 4, font[i][y] >> x & 1 ? 255 : 0, 4);
    id = add_texture(pixels, 128, 96);
    return id ? textures[(id & 0xFFFFFFFF) - 1] : NULL;
}

/* Letras simples de `size` puntos por lado. */
void vw_text(double x, double y, const char *text, double size, int64_t r, int64_t g, int64_t b, int64_t a) {
    void *t = window && size > 0 ? font_texture() : NULL;
    if (!t) return;
    sdl.SetTextureColorMod(t, (uint8_t)r, (uint8_t)g, (uint8_t)b);
    sdl.SetTextureAlphaMod(t, (uint8_t)a);
    double start = x;
    while (*text) {
        if (*text == '\n') {
            text++, x = start, y += size * 1.25;
            continue;
        }
        int i = next_letter(&text);
        if (i >= 0) {
            Rect from = {(float)(i % 16 * 8), (float)(i / 16 * 8), 8, 8}, to = {(float)x, (float)y, (float)size, (float)size};
            sdl.RenderTextureRotated(renderer, t, &from, &to, 0, NULL, 0);
        }
        x += size;
    }
}

/* ---- Lienzos: dibujar sobre una imagen en vez de la ventana ---- */

int64_t vw_canvas(int64_t width, int64_t height) {
    if (!window || width < 1 || height < 1 || width > 16384 || height > 16384) return 0;
    static const uint8_t dot[4];
    int64_t id = add_texture(dot, 1, 1);
    if (!id) return 0;
    const uint32_t one = 1;
    void *t = sdl.CreateTexture(renderer, *(const uint8_t *)&one ? 0x16762004 : 0x16462004, TEXTURE_TARGET, (int)width, (int)height);
    if (!t) return 0;
    sdl.DestroyTexture(texture_at(id));
    textures[(id & 0xFFFFFFFF) - 1] = t, traits[(id & 0xFFFFFFFF) - 1] = 4;
    sdl.SetTextureBlendMode(t, BLEND);
    sdl.SetTextureScaleMode(t, SCALE_NEAREST);
    return id;
}
/* Con 0 se vuelve a dibujar en la ventana. */
void vw_target(int64_t id) { if (window) sdl.SetRenderTarget(renderer, id ? texture_at(id) : NULL); }
void vw_clear_alpha(int64_t r, int64_t g, int64_t b, int64_t a) {
    if (!window) return;
    sdl.SetRenderDrawColor(renderer, (uint8_t)r, (uint8_t)g, (uint8_t)b, (uint8_t)a);
    sdl.RenderClear(renderer);
}
/* 0 encima, 1 sumar, 2 multiplicar, 3 reemplazar, 4 dejar solo lo que la imagen
 * tapa, 5 aclarar y 6 borrar. */
static uint32_t blend_mode(int64_t mode) {
    static const uint32_t modes[4] = {1, 2, 4, 0};
    if (mode >= 0 && mode < 4) return modes[mode];
    /* 1 es cero, 2 uno, 4 uno menos el color, 5 la opacidad y 6 uno menos ella. */
    if (mode == 4) return sdl.ComposeCustomBlendMode(1, 5, 1, 1, 5, 1);
    /* Lo que ya viene multiplicado por su opacidad. */
    if (mode == 7) return 0x10;
    if (mode == 5) return sdl.ComposeCustomBlendMode(2, 4, 1, 2, 6, 1);
    return sdl.ComposeCustomBlendMode(1, 6, 1, 1, 6, 1);
}
void vw_blend(int64_t id, int64_t mode) {
    void *t = texture_at(id);
    if (t) sdl.SetTextureBlendMode(t, blend_mode(mode));
}
void vw_draw_blend(int64_t mode) { if (window) sdl.SetRenderDrawBlendMode(renderer, blend_mode(mode)); }
void vw_smooth(int64_t id, bool on) {
    void *t = texture_at(id);
    if (!t) return;
    uint8_t *k = &traits[(id & 0xFFFFFFFF) - 1];
    *k = (uint8_t)((*k & ~1) | on);
    sdl.SetTextureScaleMode(t, on);
}
/* Sus rasgos. El que pregunta hace las copias chicas, así que quedan anotadas. */
int vw_traits(int64_t id) {
    if (!texture_at(id)) return 0;
    uint8_t *k = &traits[(id & 0xFFFFFFFF) - 1], was = *k;
    *k |= 2;
    return was;
}
/* Cambia el contenido de una imagen: colores 0xRRGGBBAA. */
bool vw_update(int64_t id, const int64_t *colors, int64_t count, int64_t width, int64_t height) {
    void *t = texture_at(id);
    if (!t || count != width * height) return false;
    traits[(id & 0xFFFFFFFF) - 1] &= ~2;
    uint8_t *pixels = malloc((size_t)count * 4 + 1);
    if (!pixels) return false;
    for (int64_t i = 0; i < count; i++)
        for (int c = 0; c < 4; c++) pixels[i * 4 + c] = (uint8_t)(colors[i] >> (24 - c * 8));
    bool ok = sdl.UpdateTexture(t, NULL, pixels, (int)width * 4);
    free(pixels);
    return ok;
}
/* Cambia una imagen cuadrada entera; `false` si ya no existe. */
bool vw_replace(int64_t id, const void *pixels, int64_t width) {
    void *t = texture_at(id);
    if (t) traits[(id & 0xFFFFFFFF) - 1] &= ~2;
    return t && sdl.UpdateTexture(t, NULL, pixels, (int)width * 4);
}
void vw_free(int64_t id) {
    void *t = texture_at(id);
    if (t) sdl.DestroyTexture(t), textures[(id & 0xFFFFFFFF) - 1] = NULL;
}
void vw_clip(int64_t x, int64_t y, int64_t w, int64_t h) {
    int r[4] = {(int)x, (int)y, (int)w, (int)h};
    if (window) sdl.SetRenderClipRect(renderer, w > 0 && h > 0 ? r : NULL);
}

/* Triángulos con color y dibujo. Cada esquina son ocho números: x, y, u, v y su
 * color, de 0 a 1. */
void vw_mesh(int64_t id, const double *data, int64_t data_len, const int64_t *order, int64_t order_len) {
    if (!window) return;
    int count = (int)(data_len / 8), indices = (int)order_len;
    Vertex *v = malloc((size_t)count * sizeof *v + 1);
    int *o = malloc((size_t)indices * sizeof *o + 1);
    for (int i = 0; v && i < count; i++) {
        const double *d = data + i * 8;
        v[i] = (Vertex){{(float)d[0], (float)d[1]}, {(float)d[4], (float)d[5], (float)d[6], (float)d[7]}, {(float)d[2], (float)d[3]}};
    }
    bool ok = v && o;
    for (int i = 0; ok && i < indices; i++) {
        o[i] = (int)order[i];
        ok = order[i] >= 0 && order[i] < count;
    }
    if (ok) calls++, triangles += (indices ? indices : count) / 3, sdl.RenderGeometry(renderer, id ? texture_at(id) : NULL, v, count, indices ? o : NULL, indices);
    free(v), free(o);
}

/* Copia lo dibujado hasta ahora. Se lee con `vw_shot_at` y se suelta pidiendo
 * otra. Entrega ancho * 65536 + alto, o 0. */
static uint8_t *shot;
static int shot_w, shot_h;
int64_t vw_shot(void) {
    free(shot), shot = NULL, shot_w = shot_h = 0;
    void *s = window ? sdl.RenderReadPixels(renderer, NULL) : NULL;
    if (!s) return 0;
    const uint32_t one = 1;
    void *t = sdl.ConvertSurface(s, *(const uint8_t *)&one ? 0x16762004 : 0x16462004);
    sdl.DestroySurface(s);
    if (!t) return 0;
    /* flags, format, w, h, pitch y pixels. */
    const int32_t *info = t;
    const uint8_t *pixels = *(uint8_t **)((char *)t + (sizeof(void *) == 8 ? 24 : 20));
    shot_w = info[2], shot_h = info[3];
    shot = malloc((size_t)shot_w * (size_t)shot_h * 4);
    for (int y = 0; shot && y < shot_h; y++) memcpy(shot + (size_t)y * shot_w * 4, pixels + (size_t)y * info[4], (size_t)shot_w * 4);
    sdl.DestroySurface(t);
    return shot ? (int64_t)shot_w << 16 | shot_h : 0;
}
const uint8_t *vw_shot_data(int *w, int *h) { return *w = shot_w, *h = shot_h, shot; }
int64_t vw_shot_at(int64_t i) {
    if (!shot || i < 0 || i >= (int64_t)shot_w * shot_h) return 0;
    const uint8_t *p = shot + i * 4;
    return (int64_t)p[0] << 24 | (int64_t)p[1] << 16 | (int64_t)p[2] << 8 | p[3];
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
