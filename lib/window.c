/* Ventana, dibujo, teclado y ratón, sobre SDL 3.
 *
 * Hay una sola ventana. Los colores van de 0 a 255 y los puntos de una figura
 * llegan como una lista x, y, x, y... */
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
    struct { uint32_t type, reserved; uint64_t time, touch, finger; float x, y, dx, dy, pressure; } finger;
    uint8_t space[128];
} Event;

enum {
    INIT_VIDEO = 0x20,
    EVENT_QUIT = 0x100,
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
    F(void *, CreateRenderer, (void *, const char *)) \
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
static int64_t texture_count, texture_cap, windows_opened;
static uint64_t last_frame;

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
void vw_use_opengl(void) { driver = "opengl"; }

/* Entrega NULL si se abrió, o el motivo por el que no. */
const char *vw_open(const char *title, int64_t width, int64_t height) {
    if (window) return "ya hay una ventana abierta";
    if (!sdl_load()) return message;
    if (!sdl.InitSubSystem(INIT_VIDEO)) return sdl_error("no se pudo iniciar SDL");
    window = sdl.CreateWindow(title, (int)width, (int)height, WINDOW_RESIZABLE | WINDOW_HIGH_DENSITY);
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

double vw_next_frame(void) {
    if (!window) return -1;
    if (last_frame) {
        sdl.RenderPresent(renderer);
        uint64_t used = sdl.GetTicksNS() - last_frame, frame = 1000000000 / 60;
        if (!vsync && used < frame) sdl.DelayNS(frame - used);
    }
    memset(pressed, 0, sizeof pressed), memset(released, 0, sizeof released);
    buttons_pressed = buttons_released = 0;
    wheel_x = wheel_y = 0, typed[0] = 0;
    free(dropped), dropped = NULL;
    for (int i = 0; i < FINGERS; i++) fingers[i].fresh = false;
    Event e;
    bool quit = false;
    while (sdl.PollEvent(&e)) {
        if (e.key.type == EVENT_QUIT) quit = true;
        if (e.key.type == EVENT_KEY_DOWN && !e.key.repeat && e.key.input < KEYS) pressed[e.key.input] = true;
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

/* ---- La ventana ---- */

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
        textures = more, texture_cap = cap;
    }
    sdl.SetTextureBlendMode(t, BLEND);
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
    textures[(id & 0xFFFFFFFF) - 1] = t;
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
/* 0 encima, 1 sumar, 2 multiplicar y 3 reemplazar. */
void vw_blend(int64_t id, int64_t mode) {
    static const uint32_t modes[4] = {1, 2, 4, 0};
    void *t = texture_at(id);
    if (t && mode >= 0 && mode < 4) sdl.SetTextureBlendMode(t, modes[mode]);
}
void vw_draw_blend(int64_t mode) {
    static const uint32_t modes[4] = {1, 2, 4, 0};
    if (window && mode >= 0 && mode < 4) sdl.SetRenderDrawBlendMode(renderer, modes[mode]);
}
void vw_smooth(int64_t id, bool on) {
    void *t = texture_at(id);
    if (t) sdl.SetTextureScaleMode(t, on);
}
/* Cambia el contenido de una imagen: colores 0xRRGGBBAA. */
bool vw_update(int64_t id, const int64_t *colors, int64_t count, int64_t width, int64_t height) {
    void *t = texture_at(id);
    if (!t || count != width * height) return false;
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
    if (ok) sdl.RenderGeometry(renderer, id ? texture_at(id) : NULL, v, count, indices ? o : NULL, indices);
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
