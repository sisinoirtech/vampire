/* Lo que se le pregunta al sistema operativo. */
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#ifdef _WIN32
#include <windows.h>
#endif
#ifdef __APPLE__
#include <TargetConditionals.h>
#endif
#if defined(__ANDROID__) || defined(__EMSCRIPTEN__) || (defined(__APPLE__) && TARGET_OS_IPHONE)
#define ASKS_SDL
typedef struct { const char *language, *country; } Locale;
Locale **SDL_GetPreferredLocales(int *count);
void SDL_free(void *);
#endif

/* La carpeta donde los programas guardan sus datos, o "" si no se sabe. */
const char *sys_data_folder(void) {
    static _Thread_local char out[4096];
    out[0] = 0;
#ifdef _WIN32
    wchar_t wide[2048];
    DWORD n = GetEnvironmentVariableW(L"APPDATA", wide, 2048);
    if (n && n < 2048) WideCharToMultiByte(CP_UTF8, 0, wide, -1, out, sizeof out, NULL, NULL);
#else
    const char *home = getenv("HOME");
#ifdef __APPLE__
    if (home) snprintf(out, sizeof out, "%s/Library/Application Support", home);
#else
    const char *data = getenv("XDG_DATA_HOME");
    if (data && *data == '/') snprintf(out, sizeof out, "%s", data);
    else if (home) snprintf(out, sizeof out, "%s/.local/share", home);
#endif
#endif
    return out;
}

/* El idioma del equipo, como `es` o `es-CL`, o "" si no se sabe. */
const char *sys_language(void) {
    static _Thread_local char out[64];
    out[0] = 0;
#ifdef _WIN32
    wchar_t wide[LOCALE_NAME_MAX_LENGTH];
    if (GetUserDefaultLocaleName(wide, LOCALE_NAME_MAX_LENGTH)) WideCharToMultiByte(CP_UTF8, 0, wide, -1, out, sizeof out, NULL, NULL);
#elif defined(ASKS_SDL)
    int count = 0;
    Locale **all = SDL_GetPreferredLocales(&count);
    if (all && count) snprintf(out, sizeof out, "%s%s%s", all[0]->language, all[0]->country ? "-" : "", all[0]->country ? all[0]->country : "");
    SDL_free(all);
#else
    const char *names[] = {"LC_ALL", "LC_MESSAGES", "LANG"};
    for (int i = 0; i < 3 && !out[0]; i++) {
        const char *v = getenv(names[i]);
        if (v && *v && strcmp(v, "C") != 0 && strcmp(v, "POSIX") != 0 && strncmp(v, "C.", 2) != 0) snprintf(out, sizeof out, "%s", v);
    }
    out[strcspn(out, ".@")] = 0;
    for (char *p = out; *p; p++)
        if (*p == '_') *p = '-';
#endif
    return out;
}
