/* Lectura de los archivos de un juego: dibujos y sonidos.
 *
 * Una ruta relativa se busca primero en la carpeta del programa, para que el
 * juego los encuentre se abra desde donde se abra, y después en la carpeta
 * actual. Con `vampire run`, la del programa es la del archivo `.vamp`. */
#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#ifdef _WIN32
#include <windows.h>
#undef CreateWindow /* Windows le da otro significado a este nombre. */
#elif defined(__APPLE__)
#include <mach-o/dyld.h>
#else
#include <unistd.h>
#endif

enum { ASSET_PATH = 4096, ASSET_MAX = 512 << 20 };

static FILE *asset_open(const char *path) {
#ifdef _WIN32
    static _Thread_local wchar_t wide[ASSET_PATH];
    if (!MultiByteToWideChar(CP_UTF8, 0, path, -1, wide, ASSET_PATH)) return NULL;
    return _wfopen(wide, L"rb");
#else
    return fopen(path, "rb");
#endif
}

/* La carpeta del programa, terminada en `/`, o vacía si no se sabe. */
static const char *asset_dir(void) {
    static _Thread_local char dir[ASSET_PATH];
    static _Thread_local bool ready;
    if (ready) return dir;
    ready = true;
    size_t len = 0;
#ifdef _WIN32
    static _Thread_local wchar_t wide[ASSET_PATH];
    DWORD n = GetEnvironmentVariableW(L"VAMPIRE_DIR", wide, ASSET_PATH - 2);
    if (n && n < ASSET_PATH - 2) wcscat(wide, L"/");
    else if (!(n = GetModuleFileNameW(NULL, wide, ASSET_PATH)) || n == ASSET_PATH) return dir;
    if (!WideCharToMultiByte(CP_UTF8, 0, wide, -1, dir, ASSET_PATH, NULL, NULL)) dir[0] = 0;
    len = strlen(dir);
#else
    const char *set = getenv("VAMPIRE_DIR");
    if (set && *set) {
        int n = snprintf(dir, sizeof dir, "%s/", set);
        len = n > 0 && (size_t)n < sizeof dir ? (size_t)n : 0;
    } else {
#ifdef __APPLE__
        uint32_t size = sizeof dir;
        if (_NSGetExecutablePath(dir, &size) == 0) len = strlen(dir);
#else
        ssize_t n = readlink("/proc/self/exe", dir, sizeof dir - 1);
        if (n > 0) len = (size_t)n;
#endif
    }
#endif
    while (len && dir[len - 1] != '/' && dir[len - 1] != '\\') len--;
    dir[len] = 0;
    return dir;
}

/* Lee un archivo completo, que se libera con `free`. Entrega NULL si no puede. */
static uint8_t *asset_read(const char *path, size_t *size) {
    FILE *f = NULL;
    bool absolute = path[0] == '/' || path[0] == '\\' || (path[0] && path[1] == ':');
    const char *dir = asset_dir();
    if (!absolute && *dir) {
        static _Thread_local char full[ASSET_PATH * 2];
        int n = snprintf(full, sizeof full, "%s%s", dir, path);
        if (n > 0 && (size_t)n < sizeof full) f = asset_open(full);
    }
    if (!f) f = asset_open(path);
    if (!f) return NULL;
    size_t len = 0, cap = 1 << 16;
    uint8_t *data = malloc(cap);
    while (data) {
        size_t n = fread(data + len, 1, cap - len, f);
        len += n;
        if (n == 0) break;
        if (len == cap) {
            uint8_t *more = cap < ASSET_MAX ? realloc(data, cap * 2) : NULL;
            if (!more) free(data);
            data = more, cap *= 2;
        }
    }
    if (data && ferror(f)) free(data), data = NULL;
    fclose(f);
    *size = len;
    return data;
}
