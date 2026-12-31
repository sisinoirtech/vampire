/* Lo que hace falta en Android antes de empezar el juego. */
#include <android/log.h>
#include <pthread.h>
#include <stdlib.h>
#include <unistd.h>
const char *SDL_GetAndroidInternalStoragePath(void);
int vampire_main(int argc, char **argv);

/* Lo que se escribe con `print` aparece en `adb logcat -s Vampire`. */
static void *reads(void *from) {
    char line[1024];
    int len = 0, in = (int)(long)from;
    char c;
    while (read(in, &c, 1) == 1) {
        if (c != '\n') line[len++] = c;
        if (c == '\n' || len == sizeof line - 1) line[len] = 0, len = 0, __android_log_write(ANDROID_LOG_INFO, "Vampire", line);
    }
    return NULL;
}

__attribute__((visibility("default"))) int SDL_main(int argc, char **argv) {
    int ends[2];
    pthread_t t;
    if (!pipe(ends) && !pthread_create(&t, NULL, reads, (void *)(long)ends[0])) dup2(ends[1], 1), dup2(ends[1], 2);
    const char *home = SDL_GetAndroidInternalStoragePath();
    /* La única carpeta donde el juego puede escribir. */
    if (home) setenv("HOME", home, 1), (void)!chdir(home);
    int code = vampire_main(argc, argv);
    usleep(50000); /* que alcance a salir lo último que se escribió */
    return code;
}
