/* Deja escrito qué pasó cuando el juego se cierra por un error. */
#include <stdbool.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>
#ifdef _WIN32
#include <windows.h>
#else
#include <sys/utsname.h>
#include <unistd.h>
#if defined(__linux__) && defined(__GLIBC__) || defined(__APPLE__)
#include <execinfo.h>
#endif
#endif

extern void (*vp_crash)(const char *text) __attribute__((common));

/* Todo se prepara antes: al caer puede que ya no quede memoria ni pila. */
static char path[4096], about[1024];
static struct { char name[48], value[208]; } kept[32];
static int kept_count;
static char last[40][240];
static int last_count;
static bool done;

#ifdef __ANDROID__
#include <dlfcn.h>
#include <unwind.h>
static _Unwind_Reason_Code each_call(struct _Unwind_Context *c, void *f) {
    void *at = (void *)_Unwind_GetIP(c);
    Dl_info i = {0};
    if (at && dladdr(at, &i)) fprintf(f, "  %s +0x%lx %s\n", i.dli_fname, (unsigned long)((char *)at - (char *)i.dli_fbase), i.dli_sname ? i.dli_sname : "");
    return _URC_NO_REASON;
}
#endif

static FILE *open_file(const char *mode) {
#ifdef _WIN32
    static wchar_t wide[4096];
    wchar_t m[4] = {(wchar_t)mode[0], mode[1] ? (wchar_t)mode[1] : 0, 0};
    return MultiByteToWideChar(CP_UTF8, 0, path, -1, wide, 4096) ? _wfopen(wide, m) : NULL;
#else
    return fopen(path, mode);
#endif
}

static void on_crash(const char *text) {
    /* Si cae otra vez mientras escribe, no insiste. */
    if (done) return;
    done = true;
    FILE *f = open_file("wb");
    if (!f) return;
    char when[64] = "";
    time_t now = time(NULL);
    struct tm *t = localtime(&now);
    if (t) strftime(when, sizeof when, "%Y-%m-%d %H:%M:%S", t);
    fprintf(f, "%s\n\nCuándo: %s\n%s", text, when, about);
    for (int i = 0; i < kept_count; i++) fprintf(f, "%s: %s\n", kept[i].name, kept[i].value);
    if (last_count) fprintf(f, "\nLo último que pasó:\n");
    for (int i = last_count > 40 ? last_count - 40 : 0; i < last_count; i++) fprintf(f, "  %s\n", last[i % 40]);
    fflush(f);
#if defined(__linux__) && defined(__GLIBC__) || defined(__APPLE__)
    void *calls[48];
    int n = backtrace(calls, 48);
    fprintf(f, "\nLlamadas:\n"), fflush(f);
    backtrace_symbols_fd(calls, n, fileno(f));
#elif defined(__ANDROID__)
    fprintf(f, "\nLlamadas:\n");
    _Unwind_Backtrace(each_call, f);
#elif defined(_WIN32)
    void *calls[48];
    int n = CaptureStackBackTrace(0, 48, calls, NULL);
    char *base = (char *)GetModuleHandleW(NULL);
    fprintf(f, "\nLlamadas:\n");
    for (int i = 0; i < n; i++) fprintf(f, "  +0x%llx\n", (unsigned long long)((char *)calls[i] - base));
#endif
    fclose(f);
}

void cr_enable(const char *file, const char *game, const char *version) {
    snprintf(path, sizeof path, "%s", file);
#ifdef _WIN32
    snprintf(about, sizeof about, "Juego: %s %s\nSistema: Windows\n", game, version);
#else
    struct utsname u;
    if (uname(&u)) memset(&u, 0, sizeof u);
    snprintf(about, sizeof about, "Juego: %s %s\nSistema: %s %s %s\n", game, version, u.sysname, u.release, u.machine);
#endif
#if defined(__linux__) && defined(__GLIBC__) || defined(__APPLE__)
    /* La primera vez pide memoria; mejor ahora que al caer. */
    void *calls[1];
    backtrace(calls, 1);
#endif
    vp_crash = on_crash;
}
void cr_note(const char *name, const char *value) {
    int i = 0;
    while (i < kept_count && strcmp(kept[i].name, name)) i++;
    if (i == 32) return;
    if (i == kept_count) snprintf(kept[kept_count++].name, sizeof kept[i].name, "%s", name);
    snprintf(kept[i].value, sizeof kept[i].value, "%s", value);
}
void cr_step(const char *text) { snprintf(last[last_count++ % 40], sizeof last[0], "%s", text); }
