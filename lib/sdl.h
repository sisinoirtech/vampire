/* Conexión con SDL 3. Antes de incluir este archivo se define `SDL_FUNCTIONS`
 * con el resultado, nombre y parámetros de cada función que se usa.
 *
 * SDL se busca al usarlo, no al compilar: para crear un juego no hace falta
 * tener sus archivos de desarrollo, y si falta se puede explicar qué hacer. Por
 * eso se repite la parte de sus declaraciones que se usa, que SDL garantiza que
 * no cambia dentro de la versión 3. */
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#ifdef _WIN32
#include <windows.h>
#undef CreateWindow /* Windows le da otro significado a este nombre. */
#else
#include <dlfcn.h>
#include <unistd.h>
#endif

#ifdef __APPLE__
#include <TargetConditionals.h>
#endif
#if defined(__EMSCRIPTEN__) || defined(__ANDROID__) || (defined(__APPLE__) && TARGET_OS_IPHONE)
/* En el navegador, y en los teléfonos, va unida al programa. */
#define SDL_INSIDE
#endif
#ifdef SDL_INSIDE
#define SDL_EXTERN(ret, name, params) extern ret SDL_##name params;
SDL_FUNCTIONS(SDL_EXTERN)
#endif
#define SDL_DECLARE(ret, name, params) ret (*name) params;
static struct { SDL_FUNCTIONS(SDL_DECLARE) } sdl;

/* El último problema, para mostrarlo. */
static char message[512];

#ifndef SDL_INSIDE
static void *sdl_library(void) {
#ifdef _WIN32
    /* La que trajo Vampire, al ejecutar desde el código. */
    static wchar_t own[1024];
    DWORD n = GetEnvironmentVariableW(L"VAMPIRE_SDL", own, 1024);
    HMODULE found = n && n < 1024 ? LoadLibraryW(own) : NULL;
    return (void *)(found ? found : LoadLibraryW(L"SDL3.dll"));
#else
    static const char *const names[] = {
#ifdef __APPLE__
        "@executable_path/../Frameworks/libSDL3.0.dylib", "@executable_path/libSDL3.0.dylib", "libSDL3.0.dylib", "/opt/homebrew/lib/libSDL3.0.dylib", "/usr/local/lib/libSDL3.0.dylib",
#else
        "libSDL3.so.0",
#endif
    };
#ifndef __APPLE__
    /* La que viene junto al juego, antes que la del sistema. */
    char beside[4200];
    ssize_t n = readlink("/proc/self/exe", beside, 4096);
    while (n > 0 && beside[n - 1] != '/') n--;
    if (n > 0) {
        strcpy(beside + n, "libSDL3.so.0");
        void *lib = dlopen(beside, RTLD_NOW | RTLD_LOCAL);
        if (lib) return lib;
    }
#endif
    /* La que trajo Vampire, al ejecutar desde el código. */
    const char *own = getenv("VAMPIRE_SDL");
    void *brought = own && *own ? dlopen(own, RTLD_NOW | RTLD_LOCAL) : NULL;
    if (brought) return brought;
    for (size_t i = 0; i < sizeof names / sizeof *names; i++) {
        void *lib = dlopen(names[i], RTLD_NOW | RTLD_LOCAL);
        if (lib) return lib;
    }
    return NULL;
#endif
}
#endif

static bool sdl_load(void) {
    static bool ready;
    if (ready) return true;
#ifdef SDL_INSIDE
#define SDL_JOIN(ret, name, params) sdl.name = SDL_##name;
    SDL_FUNCTIONS(SDL_JOIN)
    return ready = true;
#else
    void *lib = sdl_library();
    if (!lib) {
        snprintf(message, sizeof message, "no se encontró SDL 3, que Vampire usa para la ventana y el sonido; "
#if defined(_WIN32)
            "tráela con `vampire setup`, o deja SDL3.dll junto a tu programa");
#elif defined(__APPLE__)
            "tráela con `vampire setup`, o con: brew install sdl3");
#else
            "viene con el instalador de Vampire, o en el paquete libsdl3 de tu sistema");
#endif
        return false;
    }
#ifdef _WIN32
#define SDL_FIND(ret, name, params) *(void **)&sdl.name = (void *)GetProcAddress((HMODULE)lib, "SDL_" #name);
#else
#define SDL_FIND(ret, name, params) *(void **)&sdl.name = dlsym(lib, "SDL_" #name);
#endif
#define SDL_CHECK(ret, name, params) \
    if (!sdl.name) { \
        snprintf(message, sizeof message, "a esta versión de SDL 3 le falta SDL_" #name); \
        return false; \
    }
    SDL_FUNCTIONS(SDL_FIND)
    SDL_FUNCTIONS(SDL_CHECK)
    ready = true;
    return true;
#endif
}
