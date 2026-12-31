/* Video MPEG-1, y cámaras web sobre SDL 3. */
#include "asset.h"
#define PL_MPEG_IMPLEMENTATION
#define PLM_NO_STDIO
#include "third_party/pl_mpeg.h"

#define SDL_FUNCTIONS(F) \
    F(bool, InitSubSystem, (uint32_t)) \
    F(const char *, GetError, (void)) \
    F(uint32_t *, GetCameras, (int *)) \
    F(const char *, GetCameraName, (uint32_t)) \
    F(void *, OpenCamera, (uint32_t, const void *)) \
    F(void, CloseCamera, (void *)) \
    F(int, GetCameraPermissionState, (void *)) \
    F(void *, AcquireCameraFrame, (void *, uint64_t *)) \
    F(void, ReleaseCameraFrame, (void *, void *)) \
    F(void *, ConvertSurface, (void *, uint32_t)) \
    F(void, DestroySurface, (void *)) \
    F(void, free, (void *))
#include "sdl.h"

int64_t vw_image(void *pixels, int64_t width, int64_t height);
bool vw_replace(int64_t id, const void *pixels, int64_t width);
void vw_smooth(int64_t id, bool on);
void vw_free(int64_t id);
void *snd_stereo(const float *samples, int64_t frames, int64_t rate);

typedef struct { plm_t *mpeg; uint8_t *file, *pixels; size_t len; int64_t image; double at; } Movie;

const char *vid_problem(void) { return message; }

Movie *vid_open(const char *path) {
    Movie *m = calloc(1, sizeof *m);
    if (!m) return NULL;
    m->file = asset_read(path, &m->len);
    if (!m->file) return snprintf(message, sizeof message, "no se pudo leer `%s`", path), free(m), NULL;
    m->mpeg = plm_create_with_memory(m->file, m->len, 0);
    int w = m->mpeg && plm_has_headers(m->mpeg) ? plm_get_width(m->mpeg) : 0, h = w ? plm_get_height(m->mpeg) : 0;
    if (w < 1 || h < 1 || w > 4096 || h > 4096 || !(m->pixels = malloc((size_t)w * (size_t)h * 4))) {
        snprintf(message, sizeof message, "`%s` no es un video MPEG-1", path);
        if (m->mpeg) plm_destroy(m->mpeg);
        free(m->file), free(m);
        return NULL;
    }
    memset(m->pixels, 255, (size_t)w * (size_t)h * 4);
    return m;
}
int64_t vid_info(Movie *m, int64_t what) { return what ? plm_get_height(m->mpeg) : plm_get_width(m->mpeg); }
double vid_seconds(Movie *m) {
    double step = 1 / plm_get_framerate(m->mpeg), t = plm_get_duration(m->mpeg);
    /* En los muy cortos no se puede saber sin leerlo entero. */
    plm_t *p = t > 0 ? NULL : plm_create_with_memory(m->file, m->len, 0);
    for (plm_frame_t *f; p && (f = plm_decode_video(p));) t = f->time;
    if (p) plm_destroy(p);
    return t + step;
}
double vid_rate(Movie *m) { return plm_get_framerate(m->mpeg); }

/* Todo el sonido, o NULL si no tiene. */
void *vid_sound(Movie *m) {
    plm_t *p = plm_create_with_memory(m->file, m->len, 0);
    if (!p) return NULL;
    plm_set_video_enabled(p, 0);
    int64_t len = 0, cap = 0;
    float *all = NULL;
    plm_samples_t *part;
    while (plm_get_num_audio_streams(p) > 0 && (part = plm_decode_audio(p)) && len < 44100LL * 3600) {
        if (len + (int64_t)part->count > cap) {
            cap = cap ? cap * 2 : 1 << 16;
            float *more = realloc(all, (size_t)cap * 8);
            if (!more) break;
            all = more;
        }
        memcpy(all + len * 2, part->interleaved, part->count * 8), len += part->count;
    }
    int rate = plm_get_samplerate(p);
    plm_destroy(p);
    void *s = len ? snd_stereo(all, len, rate) : NULL;
    free(all);
    return s;
}

/* Avanza hasta un momento y pinta el cuadro que toca. `false` si terminó. */
bool vid_show(Movie *m, double time) {
    if (time < m->at - 0.5 || time > m->at + 2) {
        plm_frame_t *f = plm_seek_frame(m->mpeg, time, 0);
        if (f) plm_frame_to_rgba(f, m->pixels, (int)f->width * 4), m->at = f->time;
    }
    bool fresh = !m->image;
    plm_frame_t *last = NULL;
    double step = 1 / plm_get_framerate(m->mpeg);
    while (m->at + step <= time || !m->image) {
        plm_frame_t *f = plm_decode_video(m->mpeg);
        if (!f) break;
        m->at = f->time, last = f;
        if (!m->image) break;
    }
    if (last) plm_frame_to_rgba(last, m->pixels, (int)last->width * 4), fresh = true;
    int w = plm_get_width(m->mpeg), h = plm_get_height(m->mpeg);
    if (fresh && (!m->image || !vw_replace(m->image, m->pixels, w))) {
        m->image = vw_image(m->pixels, w, h);
        if (m->image) vw_smooth(m->image, true);
    }
    return !plm_has_ended(m->mpeg);
}
int64_t vid_image(Movie *m) { return m->image; }
void vid_close(Movie *m) {
    plm_destroy(m->mpeg);
    if (m->image) vw_free(m->image);
    free(m->file), free(m->pixels), free(m);
}

/* ---- Cámara web ---- */

typedef struct { void *camera; int64_t image; int width, height; uint8_t *pixels; } Webcam;

static uint32_t *cameras(int *count) {
    *count = 0;
    return sdl_load() && sdl.InitSubSystem(0x10000) ? sdl.GetCameras(count) : NULL;
}
int64_t cam_count(void) {
    int n;
    uint32_t *all = cameras(&n);
    if (all) sdl.free(all);
    return n;
}
const char *cam_name(int64_t i) {
    static char name[256];
    int n;
    uint32_t *all = cameras(&n);
    const char *found = all && i >= 0 && i < n ? sdl.GetCameraName(all[i]) : NULL;
    snprintf(name, sizeof name, "%s", found ? found : "");
    if (all) sdl.free(all);
    return name;
}
Webcam *cam_open(int64_t i) {
    int n;
    uint32_t *all = cameras(&n);
    if (!all || i < 0 || i >= n) {
        if (all) sdl.free(all);
        return snprintf(message, sizeof message, "no hay una cámara con ese número"), NULL;
    }
    Webcam *c = calloc(1, sizeof *c);
    if (c) c->camera = sdl.OpenCamera(all[i], NULL);
    sdl.free(all);
    if (c && c->camera) return c;
    snprintf(message, sizeof message, "no se pudo abrir la cámara: %s", sdl.GetError());
    return free(c), NULL;
}
/* 1 si se puede usar, 0 si falta que el jugador responda y -1 si dijo que no. */
int64_t cam_allowed(Webcam *c) { return sdl.GetCameraPermissionState(c->camera); }
/* Pinta lo último que vio. `true` si había algo nuevo. */
bool cam_show(Webcam *c) {
    uint64_t when;
    void *seen = sdl.AcquireCameraFrame(c->camera, &when);
    if (!seen) return false;
    const uint32_t one = 1;
    void *s = sdl.ConvertSurface(seen, *(const uint8_t *)&one ? 0x16762004 : 0x16462004);
    sdl.ReleaseCameraFrame(c->camera, seen);
    if (!s) return false;
    const int32_t *info = s;
    int w = info[2], h = info[3], pitch = info[4];
    const uint8_t *from = *(uint8_t **)((char *)s + (sizeof(void *) == 8 ? 24 : 20));
    uint8_t *pixels = malloc((size_t)w * (size_t)h * 4);
    for (int y = 0; pixels && y < h; y++) memcpy(pixels + (size_t)y * w * 4, from + (size_t)y * pitch, (size_t)w * 4);
    sdl.DestroySurface(s);
    if (!pixels) return false;
    if (w != c->width || h != c->height || !vw_replace(c->image, pixels, w)) {
        if (c->image) vw_free(c->image);
        c->image = vw_image(pixels, w, h), c->width = w, c->height = h;
        if (c->image) vw_smooth(c->image, true);
    }
    /* Se guarda para quien quiera mirar los puntos. */
    free(c->pixels), c->pixels = pixels;
    return c->image != 0;
}
const uint8_t *cam_pixels(Webcam *c) { return c->pixels; }
int64_t cam_info(Webcam *c, int64_t what) { return what == 0 ? c->image : what == 1 ? c->width : c->height; }
void cam_close(Webcam *c) {
    sdl.CloseCamera(c->camera);
    if (c->image) vw_free(c->image);
    free(c->pixels), free(c);
}
