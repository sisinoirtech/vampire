/* Visores de realidad virtual, con OpenXR: el mismo código sirve para Quest, Index, Vive
 * y los demás. El programa del visor (SteamVR, Meta, Monado) trae la biblioteca. */
#include <math.h>
#include <stdbool.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#define XR_NO_PROTOTYPES
#include "third_party/openxr_platform_defines.h"
#include "third_party/openxr.h"
#ifdef _WIN32
#include <windows.h>
static void *open_library(void) { return LoadLibraryA("openxr_loader.dll"); }
static void *find(void *l, const char *n) { return (void *)GetProcAddress((HMODULE)l, n); }
#else
#include <dlfcn.h>
static void *open_library(void) {
    void *l = dlopen("libopenxr_loader.so.1", RTLD_NOW | RTLD_LOCAL);
    return l ? l : dlopen("libopenxr_loader.so", RTLD_NOW | RTLD_LOCAL);
}
static void *find(void *l, const char *n) { return dlsym(l, n); }
#endif

bool r3_copy_view(int64_t view, uint32_t texture, int width, int height);

/* Lo de OpenGL va aparte en el estándar; aquí, solo lo que se usa. */
typedef struct { XrStructureType type; const void *next; void *a, *b, *c, *d, *e; } Binding;
typedef struct { XrStructureType type; void *next; XrVersion least, most; } Needs;
typedef struct { XrStructureType type; void *next; uint32_t image; } Picture;

#define CALLS(F) \
    F(CreateInstance) F(DestroyInstance) F(GetSystem) F(GetSystemProperties) F(CreateSession) F(DestroySession) F(CreateReferenceSpace) F(EnumerateViewConfigurationViews) \
    F(EnumerateSwapchainFormats) F(CreateSwapchain) F(EnumerateSwapchainImages) F(PollEvent) F(BeginSession) F(EndSession) F(RequestExitSession) F(WaitFrame) F(BeginFrame) F(EndFrame) \
    F(LocateViews) F(AcquireSwapchainImage) F(WaitSwapchainImage) F(ReleaseSwapchainImage) F(CreateActionSet) F(CreateAction) F(StringToPath) \
    F(SuggestInteractionProfileBindings) F(AttachSessionActionSets) F(CreateActionSpace) F(SyncActions) F(LocateSpace) F(GetActionStateFloat) F(GetActionStateBoolean) \
    F(GetActionStateVector2f) F(GetActionStatePose) F(ApplyHapticFeedback) F(ResultToString)
static struct {
#define F(n) PFN_xr##n n;
    CALLS(F)
#undef F
} xr;

enum { GRIP, AIM, POSES, TRIGGER = POSES, SQUEEZE, STICK, MAIN, OTHER, CLICK, MENU, BUZZ, ACTIONS };
static struct {
    void *library;
    XrInstance instance;
    XrSystemId system;
    XrSession session;
    XrSpace room, hands[2][POSES];
    XrSwapchain screens[2];
    Picture *pictures[2];
    int32_t width, height;
    XrView eyes[2];
    XrCompositionLayerProjectionView shown[2];
    XrActionSet set;
    XrAction actions[ACTIONS];
    XrPath sides[2];
    XrTime when;
    double step;
    bool running, visible, drawing, floor, closed;
    char name[XR_MAX_SYSTEM_NAME_SIZE];
} v;
static char problem[300] = "el visor no se ha abierto";
const char *vr_problem(void) { return problem; }

static bool bad(XrResult r, const char *what) {
    if (XR_SUCCEEDED(r)) return false;
    char why[XR_MAX_RESULT_STRING_SIZE] = "";
    if (xr.ResultToString && v.instance) xr.ResultToString(v.instance, r, why);
    return snprintf(problem, sizeof problem, "%s (%s%d)", what, why, (int)r), true;
}
static XrPosef still(void) { XrPosef p = {{0, 0, 0, 1}, {0, 0, 0}}; return p; }

static bool knows_egl;
/* El dibujo de OpenGL abierto en este momento. */
static bool binding(Binding *b) {
    memset(b, 0, sizeof *b);
#ifdef _WIN32
    void *gl = LoadLibraryA("opengl32.dll");
    void *(*context)(void) = (void *(*)(void))find(gl, "wglGetCurrentContext"), *(*screen)(void) = (void *(*)(void))find(gl, "wglGetCurrentDC");
    b->type = (XrStructureType)1000023000;
    if (context && screen) b->a = screen(), b->b = context();
    return b->b || (snprintf(problem, sizeof problem, "abre la ventana con `render3d.open` antes que el visor"), false);
#else
    void *(*display)(void) = (void *(*)(void))dlsym(RTLD_DEFAULT, "glXGetCurrentDisplay"), *(*context)(void) = (void *(*)(void))dlsym(RTLD_DEFAULT, "glXGetCurrentContext");
    unsigned long (*screen)(void) = (unsigned long (*)(void))dlsym(RTLD_DEFAULT, "glXGetCurrentDrawable");
    if (!display) {
        void *gl = dlopen("libGL.so.1", RTLD_NOW);
        if (!gl) gl = dlopen("libGLX.so.0", RTLD_NOW);
        if (gl) display = (void *(*)(void))dlsym(gl, "glXGetCurrentDisplay"), context = (void *(*)(void))dlsym(gl, "glXGetCurrentContext"), screen = (unsigned long (*)(void))dlsym(gl, "glXGetCurrentDrawable");
    }
    b->type = (XrStructureType)1000023001;
    if (display && context && screen) b->a = display(), b->d = (void *)screen(), b->e = context();
    if (b->e) return true;
    /* En Wayland la ventana usa EGL, y no todos los visores saben. */
    void *egl = dlopen("libEGL.so.1", RTLD_NOW);
    void *(*now)(void) = egl ? (void *(*)(void))dlsym(egl, "eglGetCurrentContext") : NULL, *(*where)(void) = egl ? (void *(*)(void))dlsym(egl, "eglGetCurrentDisplay") : NULL;
    unsigned (*ask)(void *, void *, int, int *) = egl ? (unsigned (*)(void *, void *, int, int *))dlsym(egl, "eglQueryContext") : NULL;
    unsigned (*choose)(void *, const int *, void **, int, int *) = egl ? (unsigned (*)(void *, const int *, void **, int, int *))dlsym(egl, "eglChooseConfig") : NULL;
    if (knows_egl && now && now() && where && ask && choose) {
        int id = 0, count = 0;
        ask(where(), now(), 0x3028, &id);
        const int want[] = {0x3028, id, 0x3038};
        void *config = NULL;
        choose(where(), want, &config, 1, &count);
        b->type = (XrStructureType)1000048004, b->a = dlsym(egl, "eglGetProcAddress"), b->b = where(), b->c = config, b->d = now();
        return true;
    }
    return snprintf(problem, sizeof problem, "el visor necesita la ventana en X11: abre el juego con SDL_VIDEO_DRIVER=x11"), false;
#endif
}

static XrPath path(const char *t) {
    XrPath p = 0;
    return xr.StringToPath(v.instance, t, &p), p;
}
static void suggest(const char *control, const char *const (*rows)[2], int count) {
    XrActionSuggestedBinding all[40];
    XrInteractionProfileSuggestedBinding s = {XR_TYPE_INTERACTION_PROFILE_SUGGESTED_BINDING};
    uint32_t n = 0;
    for (int i = 0; i < count; i++)
        for (int h = 0; h < 2; h++) {
            const char *where = rows[i][1];
            /* Con "<" va solo en la mano izquierda, y con ">" solo en la derecha. */
            if ((*where == '<' && h) || (*where == '>' && !h)) continue;
            char full[120];
            snprintf(full, sizeof full, "/user/hand/%s/%s", h ? "right" : "left", where + (*where == '<' || *where == '>'));
            all[n].action = v.actions[atoi(rows[i][0])], all[n++].binding = path(full);
        }
    s.interactionProfile = path(control), s.countSuggestedBindings = n, s.suggestedBindings = all;
    xr.SuggestInteractionProfileBindings(v.instance, &s);
}
static bool controls(void) {
    static const struct { const char *name; XrActionType type; } kinds[ACTIONS] = {
        {"grip", XR_ACTION_TYPE_POSE_INPUT}, {"aim", XR_ACTION_TYPE_POSE_INPUT}, {"trigger", XR_ACTION_TYPE_FLOAT_INPUT}, {"squeeze", XR_ACTION_TYPE_FLOAT_INPUT}, {"stick", XR_ACTION_TYPE_VECTOR2F_INPUT},
        {"main", XR_ACTION_TYPE_BOOLEAN_INPUT}, {"other", XR_ACTION_TYPE_BOOLEAN_INPUT}, {"stick_click", XR_ACTION_TYPE_BOOLEAN_INPUT}, {"menu", XR_ACTION_TYPE_BOOLEAN_INPUT}, {"buzz", XR_ACTION_TYPE_VIBRATION_OUTPUT}};
    XrActionSetCreateInfo s = {XR_TYPE_ACTION_SET_CREATE_INFO};
    strcpy(s.actionSetName, "game"), strcpy(s.localizedActionSetName, "Juego");
    if (bad(xr.CreateActionSet(v.instance, &s, &v.set), "no se pudieron preparar los controles")) return false;
    v.sides[0] = path("/user/hand/left"), v.sides[1] = path("/user/hand/right");
    for (int i = 0; i < ACTIONS; i++) {
        XrActionCreateInfo a = {XR_TYPE_ACTION_CREATE_INFO};
        strcpy(a.actionName, kinds[i].name), strcpy(a.localizedActionName, kinds[i].name);
        a.actionType = kinds[i].type, a.countSubactionPaths = 2, a.subactionPaths = v.sides;
        if (bad(xr.CreateAction(v.set, &a, &v.actions[i]), "no se pudieron preparar los controles")) return false;
    }
#define ROWS(control, ...) do { static const char *const r[][2] = {__VA_ARGS__}; suggest(control, r, sizeof r / sizeof *r); } while (0)
#define SAME {"0", "input/grip/pose"}, {"1", "input/aim/pose"}, {"9", "output/haptic"}
    ROWS("/interaction_profiles/khr/simple_controller", SAME, {"2", "input/select/click"}, {"8", "input/menu/click"});
    ROWS("/interaction_profiles/oculus/touch_controller", SAME, {"2", "input/trigger/value"}, {"3", "input/squeeze/value"}, {"4", "input/thumbstick"}, {"7", "input/thumbstick/click"},
         {"5", "<input/x/click"}, {"5", ">input/a/click"}, {"6", "<input/y/click"}, {"6", ">input/b/click"}, {"8", "<input/menu/click"});
    ROWS("/interaction_profiles/valve/index_controller", SAME, {"2", "input/trigger/value"}, {"3", "input/squeeze/value"}, {"4", "input/thumbstick"}, {"7", "input/thumbstick/click"}, {"5", "input/a/click"}, {"6", "input/b/click"});
    ROWS("/interaction_profiles/htc/vive_controller", SAME, {"2", "input/trigger/value"}, {"3", "input/squeeze/click"}, {"4", "input/trackpad"}, {"7", "input/trackpad/click"}, {"8", "input/menu/click"});
    ROWS("/interaction_profiles/microsoft/motion_controller", SAME, {"2", "input/trigger/value"}, {"3", "input/squeeze/click"}, {"4", "input/thumbstick"}, {"7", "input/thumbstick/click"}, {"5", "input/trackpad/click"}, {"8", "input/menu/click"});
    XrSessionActionSetsAttachInfo a = {XR_TYPE_SESSION_ACTION_SETS_ATTACH_INFO};
    a.countActionSets = 1, a.actionSets = &v.set;
    if (bad(xr.AttachSessionActionSets(v.session, &a), "no se pudieron conectar los controles")) return false;
    for (int h = 0; h < 2; h++)
        for (int k = 0; k < POSES; k++) {
            XrActionSpaceCreateInfo p = {XR_TYPE_ACTION_SPACE_CREATE_INFO};
            p.action = v.actions[k], p.subactionPath = v.sides[h], p.poseInActionSpace = still();
            if (bad(xr.CreateActionSpace(v.session, &p, &v.hands[h][k]), "no se pudieron conectar los controles")) return false;
        }
    return true;
}

void vr_close(void) {
    if (v.session) xr.DestroySession(v.session);
    if (v.instance) xr.DestroyInstance(v.instance);
    free(v.pictures[0]), free(v.pictures[1]);
    void *library = v.library;
    memset(&v, 0, sizeof v), v.library = library;
}
static bool start(const char *game) {
    PFN_xrGetInstanceProcAddr get = (PFN_xrGetInstanceProcAddr)find(v.library, "xrGetInstanceProcAddr");
    if (!get) return snprintf(problem, sizeof problem, "la biblioteca del visor no sirve"), false;
    get(XR_NULL_HANDLE, "xrCreateInstance", (PFN_xrVoidFunction *)&xr.CreateInstance);
    XrInstanceCreateInfo c = {XR_TYPE_INSTANCE_CREATE_INFO};
    static const char *const needs[] = {"XR_KHR_opengl_enable", "XR_MNDX_egl_enable"};
    PFN_xrEnumerateInstanceExtensionProperties list = NULL;
    uint32_t count = 0;
    get(XR_NULL_HANDLE, "xrEnumerateInstanceExtensionProperties", (PFN_xrVoidFunction *)&list);
    if (list && !list(NULL, 0, &count, NULL) && count) {
        XrExtensionProperties *all = calloc(count, sizeof *all);
        for (uint32_t i = 0; i < count; i++) all[i].type = XR_TYPE_EXTENSION_PROPERTIES;
        if (!list(NULL, count, &count, all)) for (uint32_t i = 0; i < count; i++) knows_egl |= !strcmp(all[i].extensionName, needs[1]);
        free(all);
    }
    snprintf(c.applicationInfo.applicationName, sizeof c.applicationInfo.applicationName, "%s", *game ? game : "Vampire");
    strcpy(c.applicationInfo.engineName, "Vampire");
    c.applicationInfo.apiVersion = XR_MAKE_VERSION(1, 0, 0), c.enabledExtensionCount = 1 + knows_egl, c.enabledExtensionNames = needs;
    if (!xr.CreateInstance || bad(xr.CreateInstance(&c, &v.instance), "no hay ningún programa de visor listo: abre SteamVR o el del tuyo")) return false;
#define F(n) if (get(v.instance, "xr" #n, (PFN_xrVoidFunction *)&xr.n) || !xr.n) return snprintf(problem, sizeof problem, "al programa del visor le falta `xr%s`", #n), false;
    CALLS(F)
#undef F
    XrSystemGetInfo s = {XR_TYPE_SYSTEM_GET_INFO};
    s.formFactor = XR_FORM_FACTOR_HEAD_MOUNTED_DISPLAY;
    if (bad(xr.GetSystem(v.instance, &s, &v.system), "no se encuentra el visor: ¿está conectado y encendido?")) return false;
    XrSystemProperties about = {XR_TYPE_SYSTEM_PROPERTIES};
    if (!xr.GetSystemProperties(v.instance, v.system, &about)) memcpy(v.name, about.systemName, sizeof v.name);
    /* Es obligación preguntar qué OpenGL quiere antes de empezar. */
    XrResult (*ask)(XrInstance, XrSystemId, Needs *) = NULL;
    Needs n = {(XrStructureType)1000023005};
    get(v.instance, "xrGetOpenGLGraphicsRequirementsKHR", (PFN_xrVoidFunction *)&ask);
    if (!ask || bad(ask(v.instance, v.system, &n), "el visor no funciona con OpenGL")) return false;
    Binding b;
    if (!binding(&b)) return false;
    XrSessionCreateInfo o = {XR_TYPE_SESSION_CREATE_INFO, &b, 0, v.system};
    if (bad(xr.CreateSession(v.instance, &o, &v.session), "el visor no quiso empezar")) return false;
    /* De pie en el piso; si no sabe dónde está el piso, desde la cabeza. */
    XrReferenceSpaceCreateInfo r = {XR_TYPE_REFERENCE_SPACE_CREATE_INFO, NULL, XR_REFERENCE_SPACE_TYPE_STAGE, still()};
    v.floor = !xr.CreateReferenceSpace(v.session, &r, &v.room);
    r.referenceSpaceType = XR_REFERENCE_SPACE_TYPE_LOCAL;
    if (!v.floor && bad(xr.CreateReferenceSpace(v.session, &r, &v.room), "el visor no sabe dónde está")) return false;
    XrViewConfigurationView e[2] = {{XR_TYPE_VIEW_CONFIGURATION_VIEW}, {XR_TYPE_VIEW_CONFIGURATION_VIEW}};
    if (bad(xr.EnumerateViewConfigurationViews(v.instance, v.system, XR_VIEW_CONFIGURATION_TYPE_PRIMARY_STEREO, 2, &count, e), "el visor no tiene dos ojos")) return false;
    v.width = (int32_t)e[0].recommendedImageRectWidth, v.height = (int32_t)e[0].recommendedImageRectHeight;
    int64_t formats[64], pick = 0;
    if (xr.EnumerateSwapchainFormats(v.session, 64, &count, formats) || !count) count = 0;
    /* RGBA simple primero: los colores ya van como se ven. */
    for (uint32_t i = 0; i < count; i++) if (formats[i] == 0x8058 || (!pick && formats[i] == 0x8C43)) pick = formats[i];
    if (!pick && count) pick = formats[0];
    for (int i = 0; i < 2; i++) {
        XrSwapchainCreateInfo w = {XR_TYPE_SWAPCHAIN_CREATE_INFO};
        w.usageFlags = XR_SWAPCHAIN_USAGE_COLOR_ATTACHMENT_BIT | XR_SWAPCHAIN_USAGE_SAMPLED_BIT;
        w.format = pick, w.sampleCount = w.faceCount = w.arraySize = w.mipCount = 1, w.width = (uint32_t)v.width, w.height = (uint32_t)v.height;
        if (bad(xr.CreateSwapchain(v.session, &w, &v.screens[i]), "no se pudo usar la pantalla del visor")) return false;
        xr.EnumerateSwapchainImages(v.screens[i], 0, &count, NULL);
        v.pictures[i] = calloc(count + 1, sizeof *v.pictures[i]);
        for (uint32_t k = 0; k < count; k++) v.pictures[i][k].type = (XrStructureType)1000023004;
        if (bad(xr.EnumerateSwapchainImages(v.screens[i], count, &count, (XrSwapchainImageBaseHeader *)v.pictures[i]), "no se pudo usar la pantalla del visor")) return false;
    }
    return controls();
}
bool vr_open(const char *game) {
    if (v.session) return true;
    if (!v.library && !(v.library = open_library())) return snprintf(problem, sizeof problem, "este equipo no tiene ningún programa para visores: instala SteamVR, el de tu visor o Monado"), false;
    if (start(game)) return problem[0] = 0, true;
    return vr_close(), false;
}

/* Empieza un cuadro: 1 hay que dibujar, 0 no hace falta y -1 se terminó. Espera el ritmo del visor. */
int64_t vr_begin(void) {
    if (!v.session || v.closed) return -1;
    XrEventDataBuffer e = {XR_TYPE_EVENT_DATA_BUFFER};
    while (xr.PollEvent(v.instance, &e) == XR_SUCCESS) {
        if (e.type == XR_TYPE_EVENT_DATA_INSTANCE_LOSS_PENDING) return v.closed = true, -1;
        if (e.type == XR_TYPE_EVENT_DATA_SESSION_STATE_CHANGED) {
            XrSessionState s = ((XrEventDataSessionStateChanged *)&e)->state;
            v.visible = s == XR_SESSION_STATE_VISIBLE || s == XR_SESSION_STATE_FOCUSED;
            if (s == XR_SESSION_STATE_READY) {
                XrSessionBeginInfo b = {XR_TYPE_SESSION_BEGIN_INFO, NULL, XR_VIEW_CONFIGURATION_TYPE_PRIMARY_STEREO};
                v.running = !bad(xr.BeginSession(v.session, &b), "el visor no quiso empezar");
            }
            if (s == XR_SESSION_STATE_STOPPING) v.running = false, xr.EndSession(v.session);
            if (s == XR_SESSION_STATE_EXITING || s == XR_SESSION_STATE_LOSS_PENDING) return v.closed = true, -1;
        }
        memset(&e, 0, sizeof e), e.type = XR_TYPE_EVENT_DATA_BUFFER;
    }
    if (!v.running) return 0;
    XrFrameWaitInfo w = {XR_TYPE_FRAME_WAIT_INFO};
    XrFrameState f = {XR_TYPE_FRAME_STATE};
    XrFrameBeginInfo b = {XR_TYPE_FRAME_BEGIN_INFO};
    if (XR_FAILED(xr.WaitFrame(v.session, &w, &f)) || XR_FAILED(xr.BeginFrame(v.session, &b))) return 0;
    v.when = f.predictedDisplayTime, v.step = (double)f.predictedDisplayPeriod / 1e9, v.drawing = true;
    XrActiveActionSet a = {v.set, XR_NULL_PATH};
    XrActionsSyncInfo s = {XR_TYPE_ACTIONS_SYNC_INFO, NULL, 1, &a};
    xr.SyncActions(v.session, &s);
    XrViewLocateInfo l = {XR_TYPE_VIEW_LOCATE_INFO, NULL, XR_VIEW_CONFIGURATION_TYPE_PRIMARY_STEREO, v.when, v.room};
    XrViewState q = {XR_TYPE_VIEW_STATE};
    uint32_t n;
    v.eyes[0].type = v.eyes[1].type = XR_TYPE_VIEW, v.eyes[0].next = v.eyes[1].next = NULL;
    memset(v.shown, 0, sizeof v.shown);
    return f.shouldRender && XR_SUCCEEDED(xr.LocateViews(v.session, &l, &q, 2, &n, v.eyes)) && q.viewStateFlags & XR_VIEW_STATE_ORIENTATION_VALID_BIT;
}
/* Manda a un ojo lo que se pintó en una vista. */
bool vr_show(int64_t eye, int64_t view) {
    if (!v.drawing || eye < 0 || eye > 1) return false;
    XrSwapchainImageAcquireInfo a = {XR_TYPE_SWAPCHAIN_IMAGE_ACQUIRE_INFO};
    XrSwapchainImageWaitInfo w = {XR_TYPE_SWAPCHAIN_IMAGE_WAIT_INFO, NULL, 1000000000};
    XrSwapchainImageReleaseInfo r = {XR_TYPE_SWAPCHAIN_IMAGE_RELEASE_INFO};
    uint32_t i;
    if (XR_FAILED(xr.AcquireSwapchainImage(v.screens[eye], &a, &i))) return false;
    bool ok = xr.WaitSwapchainImage(v.screens[eye], &w) == XR_SUCCESS && r3_copy_view(view, v.pictures[eye][i].image, v.width, v.height);
    xr.ReleaseSwapchainImage(v.screens[eye], &r);
    if (!ok) return false;
    XrCompositionLayerProjectionView *p = &v.shown[eye];
    p->type = XR_TYPE_COMPOSITION_LAYER_PROJECTION_VIEW, p->pose = v.eyes[eye].pose, p->fov = v.eyes[eye].fov;
    p->subImage.swapchain = v.screens[eye], p->subImage.imageRect.extent.width = v.width, p->subImage.imageRect.extent.height = v.height;
    return true;
}
void vr_end(void) {
    if (!v.drawing) return;
    XrCompositionLayerProjection l = {XR_TYPE_COMPOSITION_LAYER_PROJECTION, NULL, 0, v.room, 2, v.shown};
    const XrCompositionLayerBaseHeader *all[] = {(XrCompositionLayerBaseHeader *)&l};
    XrFrameEndInfo e = {XR_TYPE_FRAME_END_INFO, NULL, v.when, XR_ENVIRONMENT_BLEND_MODE_OPAQUE, v.shown[0].type && v.shown[1].type, all};
    xr.EndFrame(v.session, &e), v.drawing = false;
}
/* 0 ancho y 1 alto de cada ojo, 2 si se ve, 3 si conoce el piso. */
int64_t vr_info(int64_t what) { return what == 0 ? v.width : what == 1 ? v.height : what == 2 ? v.visible : v.floor; }
double vr_step(void) { return v.step; }
const char *vr_name(void) { return v.name; }
/* De un ojo: 0 a 2 lugar, 3 a 6 giro y 7 a 10 sus bordes (izquierda, derecha, abajo y arriba). */
double vr_eye(int64_t eye, int64_t k) {
    const XrView *e = &v.eyes[eye];
    return k < 3 ? (&e->pose.position.x)[k] : k < 7 ? (&e->pose.orientation.x)[k - 3] : tan(k == 7 ? e->fov.angleLeft : k == 8 ? e->fov.angleRight : k == 9 ? e->fov.angleDown : e->fov.angleUp);
}
/* De una mano: `what` 0 donde se agarra y 1 hacia donde apunta. Con `k` en -1, si se ve. */
double vr_hand(int64_t hand, int64_t what, int64_t k) {
    static XrSpaceLocation l;
    if (k < 0) {
        memset(&l, 0, sizeof l), l.type = XR_TYPE_SPACE_LOCATION;
        return v.running && XR_SUCCEEDED(xr.LocateSpace(v.hands[hand][what], v.room, v.when, &l)) && l.locationFlags & XR_SPACE_LOCATION_POSITION_VALID_BIT;
    }
    return k < 3 ? (&l.pose.position.x)[k] : (&l.pose.orientation.x)[k - 3];
}
/* Los botones: el gatillo, el puño y la palanca van de 0 a 1 (o de -1 a 1); los demás son 0 o 1. */
double vr_button(int64_t hand, int64_t what, int64_t axis) {
    if (!v.running) return 0;
    XrActionStateGetInfo g = {XR_TYPE_ACTION_STATE_GET_INFO, NULL, v.actions[TRIGGER + what], v.sides[hand]};
    if (what < 2) {
        XrActionStateFloat s = {XR_TYPE_ACTION_STATE_FLOAT};
        return xr.GetActionStateFloat(v.session, &g, &s) || !s.isActive ? 0 : s.currentState;
    }
    if (what == 2) {
        XrActionStateVector2f s = {XR_TYPE_ACTION_STATE_VECTOR2F};
        return xr.GetActionStateVector2f(v.session, &g, &s) || !s.isActive ? 0 : axis ? s.currentState.y : s.currentState.x;
    }
    XrActionStateBoolean s = {XR_TYPE_ACTION_STATE_BOOLEAN};
    return !xr.GetActionStateBoolean(v.session, &g, &s) && s.isActive && s.currentState;
}
void vr_buzz(int64_t hand, double strength, double seconds) {
    if (!v.running) return;
    XrHapticVibration h = {XR_TYPE_HAPTIC_VIBRATION, NULL, (XrDuration)(seconds * 1e9), XR_FREQUENCY_UNSPECIFIED, (float)strength};
    XrHapticActionInfo i = {XR_TYPE_HAPTIC_ACTION_INFO, NULL, v.actions[BUZZ], v.sides[hand]};
    xr.ApplyHapticFeedback(v.session, &i, (XrHapticBaseHeader *)&h);
}
