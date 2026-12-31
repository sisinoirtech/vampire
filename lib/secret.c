/* Números que nadie puede adivinar, pedidos al sistema operativo. */
#include <stdbool.h>
#include <stdint.h>
#include <stdio.h>
#ifdef _WIN32
#include <windows.h>
#endif

/* Un byte, o -1 si el sistema no pudo entregarlo. */
int64_t secret_byte(void) {
    static _Thread_local uint8_t pool[256];
    static _Thread_local int left;
    if (!left) {
#ifdef _WIN32
        /* `SystemFunction036` es `RtlGenRandom`. */
        static _Thread_local BOOLEAN(WINAPI * fill)(void *, ULONG);
        if (!fill) fill = (BOOLEAN(WINAPI *)(void *, ULONG))(void (*)(void))GetProcAddress(LoadLibraryA("advapi32.dll"), "SystemFunction036");
        if (!fill || !fill(pool, sizeof pool)) return -1;
#else
        FILE *f = fopen("/dev/urandom", "rb");
        if (!f) return -1;
        size_t n = fread(pool, 1, sizeof pool, f);
        fclose(f);
        if (n != sizeof pool) return -1;
#endif
        left = sizeof pool;
    }
    int64_t out = pool[--left];
    pool[left] = 0;
    return out;
}
