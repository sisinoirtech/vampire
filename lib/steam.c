/* Steam, si el juego se abrió desde ahí. Usa el archivo que Valve entrega a cada
 * desarrollador (`steam_api64.dll`, `libsteam_api.so` o `libsteam_api.dylib`), que va
 * junto al juego. Sin él, todo contesta que no hay Steam y el juego sigue igual. */
#include <stdbool.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#ifdef _WIN32
#include <windows.h>
static void *library_open(void) {
    void *l = LoadLibraryA("steam_api64.dll");
    return l ? l : LoadLibraryA("steam_api.dll");
}
static void *find(void *l, const char *n) { return (void *)GetProcAddress((HMODULE)l, n); }
#else
#include <dlfcn.h>
static void *library_open(void) {
    static const char *const names[] = {"./libsteam_api.so", "libsteam_api.so", "./libsteam_api.dylib", "libsteam_api.dylib"};
    for (int i = 0; i < 4; i++) {
        void *l = dlopen(names[i], RTLD_NOW | RTLD_GLOBAL);
        if (l) return l;
    }
    return NULL;
}
static void *find(void *l, const char *n) { return dlsym(l, n); }
#endif

static void *lib;
static bool ready;
static char problem[1100] = "Steam no se ha iniciado";
static void *user, *people, *stats, *apps, *files, *utils;

const char *st_problem(void) { return problem; }

/* Cada versión del SDK numera sus partes: se prueba desde la más nueva. */
static void *part(const char *name, int newest, int oldest) {
    char full[96];
    for (int v = newest; v >= oldest; v--) {
        snprintf(full, sizeof full, "SteamAPI_%s_v%03d", name, v);
        void *(*get)(void) = (void *(*)(void))find(lib, full);
        if (get) return get();
    }
    return NULL;
}
#define CALL(ret, name, params, ...) ((ret (*) params)find(lib, name))(__VA_ARGS__)
#define HAS(where, name) (ready && (where) && find(lib, name))

bool st_open(void) {
    if (ready) return true;
    if (!lib && !(lib = library_open())) return snprintf(problem, sizeof problem, "falta el archivo de Steam junto al juego (steam_api64.dll o libsteam_api.so)"), false;
    int (*flat)(char *) = (int (*)(char *))find(lib, "SteamAPI_InitFlat");
    bool (*old)(void) = (bool (*)(void))find(lib, "SteamAPI_Init");
    if (flat) {
        char why[1024] = "";
        if (flat(why)) return snprintf(problem, sizeof problem, "Steam no respondió: %s", why), false;
    } else if (!old || !old()) return snprintf(problem, sizeof problem, "Steam no respondió: ¿está abierto?"), false;
    ready = true;
    user = part("SteamUser", 30, 20), people = part("SteamFriends", 25, 15), stats = part("SteamUserStats", 20, 11);
    apps = part("SteamApps", 15, 7), files = part("SteamRemoteStorage", 24, 13), utils = part("SteamUtils", 16, 9);
    /* Los SDK viejos hay que pedirles los logros antes de usarlos. */
    if (HAS(stats, "SteamAPI_ISteamUserStats_RequestCurrentStats")) CALL(bool, "SteamAPI_ISteamUserStats_RequestCurrentStats", (void *), stats);
    problem[0] = 0;
    return true;
}
void st_update(void) { if (ready && find(lib, "SteamAPI_RunCallbacks")) CALL(void, "SteamAPI_RunCallbacks", (void), ); }
void st_close(void) {
    if (ready && find(lib, "SteamAPI_Shutdown")) CALL(void, "SteamAPI_Shutdown", (void), );
    ready = false;
}
const char *st_name(void) {
    const char *n = HAS(people, "SteamAPI_ISteamFriends_GetPersonaName") ? CALL(const char *, "SteamAPI_ISteamFriends_GetPersonaName", (void *), people) : NULL;
    return n ? n : "";
}
int64_t st_id(void) { return HAS(user, "SteamAPI_ISteamUser_GetSteamID") ? (int64_t)CALL(uint64_t, "SteamAPI_ISteamUser_GetSteamID", (void *), user) : 0; }
const char *st_language(void) {
    const char *n = HAS(apps, "SteamAPI_ISteamApps_GetCurrentGameLanguage") ? CALL(const char *, "SteamAPI_ISteamApps_GetCurrentGameLanguage", (void *), apps) : NULL;
    return n ? n : "";
}
bool st_owns(int64_t app) { return HAS(apps, "SteamAPI_ISteamApps_BIsDlcInstalled") && CALL(bool, "SteamAPI_ISteamApps_BIsDlcInstalled", (void *, uint32_t), apps, (uint32_t)app); }
bool st_deck(void) { return HAS(utils, "SteamAPI_ISteamUtils_IsSteamRunningOnSteamDeck") && CALL(bool, "SteamAPI_ISteamUtils_IsSteamRunningOnSteamDeck", (void *), utils); }

static bool store(void) { return HAS(stats, "SteamAPI_ISteamUserStats_StoreStats") && CALL(bool, "SteamAPI_ISteamUserStats_StoreStats", (void *), stats); }
bool st_unlock(const char *name) { return HAS(stats, "SteamAPI_ISteamUserStats_SetAchievement") && CALL(bool, "SteamAPI_ISteamUserStats_SetAchievement", (void *, const char *), stats, name) && store(); }
bool st_lock(const char *name) { return HAS(stats, "SteamAPI_ISteamUserStats_ClearAchievement") && CALL(bool, "SteamAPI_ISteamUserStats_ClearAchievement", (void *, const char *), stats, name) && store(); }
bool st_unlocked(const char *name) {
    bool got = false;
    return HAS(stats, "SteamAPI_ISteamUserStats_GetAchievement") && CALL(bool, "SteamAPI_ISteamUserStats_GetAchievement", (void *, const char *, bool *), stats, name, &got) && got;
}
bool st_set(const char *name, int64_t v) { return HAS(stats, "SteamAPI_ISteamUserStats_SetStatInt32") && CALL(bool, "SteamAPI_ISteamUserStats_SetStatInt32", (void *, const char *, int32_t), stats, name, (int32_t)v) && store(); }
int64_t st_get(const char *name) {
    int32_t v = 0;
    if (HAS(stats, "SteamAPI_ISteamUserStats_GetStatInt32")) CALL(bool, "SteamAPI_ISteamUserStats_GetStatInt32", (void *, const char *, int32_t *), stats, name, &v);
    return v;
}
void st_overlay(const char *what) { if (HAS(people, "SteamAPI_ISteamFriends_ActivateGameOverlay")) CALL(void, "SteamAPI_ISteamFriends_ActivateGameOverlay", (void *, const char *), people, what); }
void st_store_page(int64_t app) { if (HAS(people, "SteamAPI_ISteamFriends_ActivateGameOverlayToStore")) CALL(void, "SteamAPI_ISteamFriends_ActivateGameOverlayToStore", (void *, uint32_t, int), people, (uint32_t)app, 0); }
bool st_presence(const char *key, const char *value) { return HAS(people, "SteamAPI_ISteamFriends_SetRichPresence") && CALL(bool, "SteamAPI_ISteamFriends_SetRichPresence", (void *, const char *, const char *), people, key, value); }

bool st_write(const char *name, const char *data) { return HAS(files, "SteamAPI_ISteamRemoteStorage_FileWrite") && CALL(bool, "SteamAPI_ISteamRemoteStorage_FileWrite", (void *, const char *, const void *, int32_t), files, name, data, (int32_t)strlen(data)); }
const char *st_read(const char *name) {
    static char *data;
    free(data), data = NULL;
    if (!HAS(files, "SteamAPI_ISteamRemoteStorage_FileRead") || !find(lib, "SteamAPI_ISteamRemoteStorage_GetFileSize")) return NULL;
    int32_t n = CALL(int32_t, "SteamAPI_ISteamRemoteStorage_GetFileSize", (void *, const char *), files, name);
    if (n <= 0 || !(data = malloc((size_t)n + 1))) return NULL;
    n = CALL(int32_t, "SteamAPI_ISteamRemoteStorage_FileRead", (void *, const char *, void *, int32_t), files, name, data, n);
    data[n > 0 ? n : 0] = 0;
    return data;
}
