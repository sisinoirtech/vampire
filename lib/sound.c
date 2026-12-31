/* Sonido: un mezclador propio sobre la salida de audio de SDL 3.
 *
 * Cada sonido que suena es una "voz". Las voces entran a un canal, cada canal
 * aplica sus efectos, y todo termina en el canal 0. Si el equipo no tiene salida
 * de audio, el juego sigue en silencio. */
#include "asset.h"
#include <math.h>
#define STB_VORBIS_NO_PUSHDATA_API
#define STB_VORBIS_NO_STDIO
#include "third_party/stb_vorbis.h"
#undef L
#undef C
#undef R
#define DR_MP3_IMPLEMENTATION
#define DR_MP3_NO_STDIO
#define DRMP3_API static
#define DRMP3_PRIVATE static
#include "third_party/dr_mp3.h"
#define DR_FLAC_IMPLEMENTATION
#define DR_FLAC_NO_STDIO
#define DR_FLAC_NO_OGG
#define DRFLAC_API static
#define DRFLAC_PRIVATE static
#include "third_party/dr_flac.h"

typedef struct { uint32_t format; int channels, rate; } Spec;

enum { INIT_AUDIO = 0x10, FORMAT_F32 = 0x8120, FORMAT_S16 = 0x8010, RATE = 44100, VOICES = 128, BUSES = 16, BLOCK = 512, CHUNK = 4096, BANDS = 10, SHORT_MAX = RATE / 5, EAR = 128 };

#define SDL_FUNCTIONS(F) \
    F(bool, InitSubSystem, (uint32_t)) \
    F(const char *, GetError, (void)) \
    F(void *, OpenAudioDeviceStream, (uint32_t, const Spec *, void (*)(void *, void *, int, int), void *)) \
    F(bool, ResumeAudioStreamDevice, (void *)) \
    F(bool, PutAudioStreamData, (void *, const void *, int)) \
    F(int, GetAudioStreamData, (void *, void *, int)) \
    F(void, DestroyAudioStream, (void *)) \
    F(bool, LockAudioStream, (void *)) \
    F(bool, UnlockAudioStream, (void *)) \
    F(uint32_t *, GetAudioPlaybackDevices, (int *)) \
    F(const char *, GetAudioDeviceName, (uint32_t)) \
    F(void *, IOFromConstMem, (const void *, size_t)) \
    F(bool, LoadWAV_IO, (void *, bool, Spec *, uint8_t **, uint32_t *)) \
    F(bool, ConvertAudioSamples, (const Spec *, const uint8_t *, int, const Spec *, uint8_t **, int *)) \
    F(void, free, (void *))
#include "sdl.h"

/* Los cortos se guardan listos para sonar. Los OGG y MP3 largos se leen de a
 * poco. */
typedef struct Sound {
    int channels, rate;
    int64_t frames;
    int16_t *data;
    uint8_t *file;
    size_t file_len;
    bool mp3;
    struct Sound *next;
} Sound;

typedef struct {
    Sound *sound;
    int64_t number; /* distingue una voz de otra que después usó el mismo lugar */
    double at, speed;
    float volume, pan, left, right;
    float fade, fade_step; /* sube o baja de a poco */
    bool loop, paused, stop_after;
    int bus;
    stb_vorbis *ogg;
    drmp3 *mp3;
    int16_t *chunk; /* el trozo leído, y desde qué cuadro es */
    int64_t chunk_at;
    int chunk_len;
    int rank; /* qué tan importante es: si no caben todas, se corta la que menos */
    float dull, dull_l, dull_r; /* lo que apaga un muro */
    int hall; /* a qué canal manda una parte, y cuánta */
    float hall_mix;
    float back; /* cuánto suena atrás, con más de dos parlantes */
    /* El oído: cuánto tarda en llegar a cada lado, cuánto lo tapa la cabeza, y cuánto
     * brillo pierde si viene de atrás o de abajo. */
    bool ears;
    float late[2], shade[2], soft[2], dim, dim_now[2], *line;
    int line_at;
} Voice;

/* Un filtro sobre una zona de frecuencias, con lo último que pasó por él. */
typedef struct { float b0, b1, b2, a1, a2, x[2][2], y[2][2]; bool on; } Band;

typedef struct {
    float volume, now;
    int into;
    float low, high, low_l, low_r, high_l, high_r; /* filtros */
    float echo_time, echo_back, echo_mix;
    float *echo;
    int echo_pos;
    float room, room_mix, room_store[8];
    float *combs[8];
    int comb_pos[8];
    float drive;
    Band bands[BANDS];
    float *back; /* lo reciente, para coro, fase y tono */
    int back_pos;
    float chorus, chorus_rate, chorus_turn;
    float phase, phase_rate, phase_turn, phase_x[2][6];
    float pitch, pitch_at;
    float press_from, press_by, press_now, ceiling, width;
    float level;
    float mix[BLOCK * 2];
} Bus;

static Voice voices[VOICES];
static Bus buses[BUSES];
static int64_t voices_started;
static void *output;
static int speakers = 2; /* cuántos canales tiene la salida: 2, 6 u 8 */
static float rear[512 * 2];
static Sound *sounds;
static float heard[2048]; /* lo último que sonó, para mirarlo */
static int heard_at;

const char *snd_error(void) { return message; }

static const int comb_sizes[8] = {1557, 1617, 1491, 1422, 1277, 1356, 1188, 1116};
enum { ECHO_MAX = RATE * 2 };

/* Lo que sonó hace `ago` muestras. */
static float recent(const Bus *b, int c, float ago) {
    float at = (float)b->back_pos - ago;
    while (at < 0) at += SHORT_MAX;
    int i = (int)at % SHORT_MAX, j = (i + 1) % SHORT_MAX;
    float t = at - floorf(at);
    return b->back[i * 2 + c] * (1 - t) + b->back[j * 2 + c] * t;
}

static void more_effects(Bus *b, int n) {
    float *m = b->mix;
    for (int k = 0; k < BANDS; k++) {
        Band *f = &b->bands[k];
        for (int i = 0; f->on && i < n * 2; i++) {
            int c = i & 1;
            float x = m[i], y = f->b0 * x + f->b1 * f->x[c][0] + f->b2 * f->x[c][1] - f->a1 * f->y[c][0] - f->a2 * f->y[c][1];
            f->x[c][1] = f->x[c][0], f->x[c][0] = x, f->y[c][1] = f->y[c][0], f->y[c][0] = y;
            m[i] = y;
        }
    }
    bool shift = b->pitch > 0 && b->pitch != 1;
    for (int i = 0; b->back && (shift || b->chorus > 0) && i < n; i++) {
        b->back[b->back_pos * 2] = m[i * 2], b->back[b->back_pos * 2 + 1] = m[i * 2 + 1];
        if (shift) {
            /* Dos lecturas que se alejan a otra velocidad y se turnan. */
            enum { WINDOW = 2048 };
            b->pitch_at = fmodf(b->pitch_at + 1 - b->pitch + WINDOW, WINDOW);
            float a = b->pitch_at, z = fmodf(a + WINDOW / 2, WINDOW), k = 1 - fabsf(a / WINDOW * 2 - 1);
            for (int c = 0; c < 2; c++) m[i * 2 + c] = recent(b, c, a + 1) * k + recent(b, c, z + 1) * (1 - k);
        }
        if (b->chorus > 0) {
            b->chorus_turn = fmodf(b->chorus_turn + b->chorus_rate / RATE, 1);
            for (int c = 0; c < 2; c++) {
                float w = sinf(6.2831853f * (b->chorus_turn + (float)c * 0.25f));
                m[i * 2 + c] = m[i * 2 + c] * (1 - b->chorus * 0.35f) + recent(b, c, (0.018f + 0.006f * w) * RATE) * b->chorus * 0.7f;
            }
        }
        b->back_pos = (b->back_pos + 1) % SHORT_MAX;
    }
    for (int i = 0; b->phase > 0 && i < n; i++) {
        b->phase_turn = fmodf(b->phase_turn + b->phase_rate / RATE, 1);
        float d = 0.35f + 0.3f * sinf(6.2831853f * b->phase_turn);
        for (int c = 0; c < 2; c++) {
            float x = m[i * 2 + c];
            for (int k = 0; k < 6; k++) {
                float y = b->phase_x[c][k] - d * x;
                b->phase_x[c][k] = x + d * y, x = y;
            }
            m[i * 2 + c] += x * b->phase;
        }
    }
    for (int i = 0; b->press_by > 1 && i < n; i++) {
        float loud = fmaxf(fabsf(m[i * 2]), fabsf(m[i * 2 + 1]));
        b->press_now += (loud - b->press_now) * (loud > b->press_now ? 0.01f : 0.0002f);
        if (b->press_now > b->press_from) {
            float k = powf(b->press_now / b->press_from, 1 / b->press_by - 1);
            m[i * 2] *= k, m[i * 2 + 1] *= k;
        }
    }
    for (int i = 0; b->width > 0 && i < n; i++) {
        float middle = (m[i * 2] + m[i * 2 + 1]) / 2, side = (m[i * 2] - m[i * 2 + 1]) / 2 * b->width;
        m[i * 2] = middle + side, m[i * 2 + 1] = middle - side;
    }
    for (int i = 0; b->ceiling > 0 && i < n * 2; i++) m[i] = m[i] > b->ceiling ? b->ceiling : m[i] < -b->ceiling ? -b->ceiling : m[i];
}

static void effects(Bus *b, int n) {
    float *m = b->mix;
    more_effects(b, n);
    if (b->drive > 0)
        for (int i = 0; i < n * 2; i++) m[i] = tanhf(m[i] * (1 + b->drive * 10)) / tanhf(1 + b->drive * 3);
    for (int i = 0; i < n && b->low > 0; i++) {
        b->low_l += (m[i * 2] - b->low_l) * b->low, b->low_r += (m[i * 2 + 1] - b->low_r) * b->low;
        m[i * 2] = b->low_l, m[i * 2 + 1] = b->low_r;
    }
    for (int i = 0; i < n && b->high > 0; i++) {
        b->high_l += (m[i * 2] - b->high_l) * b->high, b->high_r += (m[i * 2 + 1] - b->high_r) * b->high;
        m[i * 2] -= b->high_l, m[i * 2 + 1] -= b->high_r;
    }
    if (b->echo && b->echo_mix > 0) {
        int back = (int)(b->echo_time * RATE);
        for (int i = 0; i < n; i++) {
            int from = (b->echo_pos - back + ECHO_MAX) % ECHO_MAX;
            for (int c = 0; c < 2; c++) {
                float old = b->echo[from * 2 + c];
                b->echo[b->echo_pos * 2 + c] = m[i * 2 + c] + old * b->echo_back;
                m[i * 2 + c] += old * b->echo_mix;
            }
            b->echo_pos = (b->echo_pos + 1) % ECHO_MAX;
        }
    }
    if (b->combs[0] && b->room_mix > 0) {
        for (int i = 0; i < n; i++) {
            float in = (m[i * 2] + m[i * 2 + 1]) * 0.03f, out[2] = {0, 0};
            for (int k = 0; k < 8; k++) {
                float *cell = &b->combs[k][b->comb_pos[k]], old = *cell;
                b->room_store[k] = old * 0.8f + b->room_store[k] * 0.2f;
                *cell = in + b->room_store[k] * b->room;
                b->comb_pos[k] = (b->comb_pos[k] + 1) % comb_sizes[k];
                out[k & 1] += old;
            }
            m[i * 2] += out[0] * b->room_mix * 4, m[i * 2 + 1] += out[1] * b->room_mix * 4;
        }
    }
}

/* Un cuadro de un sonido largo; se lee el trozo que lo contiene. */
static const int16_t *frame_at(Voice *v, int64_t i) {
    Sound *s = v->sound;
    if (s->data) return s->data + i * s->channels;
    if (i < v->chunk_at || i >= v->chunk_at + v->chunk_len) {
        bool jump = i != v->chunk_at + v->chunk_len;
        v->chunk_at = i;
        if (v->mp3) {
            if (jump) drmp3_seek_to_pcm_frame(v->mp3, (drmp3_uint64)i);
            v->chunk_len = (int)drmp3_read_pcm_frames_s16(v->mp3, CHUNK, v->chunk);
        } else {
            if (jump) stb_vorbis_seek(v->ogg, (unsigned)i);
            v->chunk_len = stb_vorbis_get_samples_short_interleaved(v->ogg, s->channels, v->chunk, CHUNK * s->channels);
        }
        if (v->chunk_len <= 0) return NULL;
    }
    return v->chunk + (i - v->chunk_at) * s->channels;
}

static void end(Voice *v) {
    if (v->ogg) stb_vorbis_close(v->ogg);
    if (v->mp3) drmp3_uninit(v->mp3), free(v->mp3);
    free(v->chunk), free(v->line);
    memset(v, 0, sizeof *v);
}

static void mix_voice(Voice *v, int n) {
    Sound *s = v->sound;
    float *m = buses[v->bus].mix, *hall = v->hall > 0 && v->hall_mix > 0 ? buses[v->hall].mix : NULL;
    /* Pan de igual potencia: al centro suena parejo. */
    float angle = (v->pan + 1) * 0.785398163f, want_l = cosf(angle) * 1.41421356f * v->volume, want_r = sinf(angle) * 1.41421356f * v->volume;
    double step = v->speed * s->rate / RATE;
    for (int i = 0; i < n; i++) {
        int64_t a = (int64_t)v->at;
        if (a >= s->frames) {
            if (!v->loop) return end(v);
            v->at = fmod(v->at, (double)s->frames), a = (int64_t)v->at;
        }
        const int16_t *p = frame_at(v, a);
        if (!p) return end(v);
        float l0 = p[0], r0 = p[s->channels - 1], t = (float)(v->at - (double)a), l1 = l0, r1 = r0;
        int64_t b = a + 1 < s->frames ? a + 1 : v->loop && s->data ? 0 : a;
        if (b != a && (s->data || b < v->chunk_at + v->chunk_len)) {
            const int16_t *q = s->data ? s->data + b * s->channels : v->chunk + (b - v->chunk_at) * s->channels;
            l1 = q[0], r1 = q[s->channels - 1];
        }
        v->fade += v->fade_step;
        if (v->fade <= 0 && v->fade_step < 0) {
            v->fade = 0, v->fade_step = 0;
            if (v->stop_after) return end(v);
        }
        if (v->fade >= 1 && v->fade_step > 0) v->fade = 1, v->fade_step = 0;
        /* El volumen cambia de a poco: de golpe se oiría un chasquido. */
        v->left += (want_l - v->left) * 0.005f, v->right += (want_r - v->right) * 0.005f;
        float l = (l0 + (l1 - l0) * t) / 32768 * v->fade, r = (r0 + (r1 - r0) * t) / 32768 * v->fade;
        if (v->dull > 0) v->dull_l += (l - v->dull_l) * v->dull, v->dull_r += (r - v->dull_r) * v->dull, l = v->dull_l, r = v->dull_r;
        if (v->ears && v->line) {
            /* Un solo sonido que llega a cada oído a distinto tiempo y con distinto brillo. */
            v->line[v->line_at] = (l + r) / 2;
            float out[2];
            for (int c = 0; c < 2; c++) {
                float back = (float)v->line_at - v->late[c];
                if (back < 0) back += EAR;
                int j = (int)back % EAR, k = (j + 1) % EAR;
                float x = v->line[j] + (v->line[k] - v->line[j]) * (back - floorf(back));
                v->soft[c] += (x - v->soft[c]) * v->shade[c];
                v->dim_now[c] += (v->soft[c] - v->dim_now[c]) * 0.35f;
                out[c] = v->soft[c] * (1 - v->dim) + v->dim_now[c] * v->dim;
            }
            v->line_at = (v->line_at + 1) % EAR;
            l = out[0], r = out[1];
        }
        l *= v->left, r *= v->right;
        if (v->back > 0 && speakers > 2) rear[i * 2] += l * v->back, rear[i * 2 + 1] += r * v->back, l *= 1 - v->back, r *= 1 - v->back;
        m[i * 2] += l, m[i * 2 + 1] += r;
        if (hall) hall[i * 2] += l * v->hall_mix, hall[i * 2 + 1] += r * v->hall_mix;
        v->at += step;
    }
}

/* Lo que se está grabando de la mezcla: hasta diez minutos. */
enum { TAPE_MAX = RATE * 600 };
static int16_t *tape;
static int tape_len;

static void mix(float *out, int n) {
    memset(rear, 0, sizeof rear);
    for (int b = 0; b < BUSES; b++) memset(buses[b].mix, 0, (size_t)n * 2 * sizeof(float));
    for (int i = 0; i < VOICES; i++)
        if (voices[i].sound && !voices[i].paused) mix_voice(&voices[i], n);
    /* Un canal solo puede ir a uno anterior: así no hay vueltas. */
    for (int b = BUSES - 1; b >= 0; b--) {
        Bus *u = &buses[b];
        effects(u, n);
        float *to = b ? buses[u->into].mix : out, level = 0;
        for (int i = 0; i < n * 2; i++) {
            u->now += (u->volume - u->now) * 0.002f;
            float x = u->mix[i] * u->now;
            level = fmaxf(level, fabsf(x));
            to[i] = b ? to[i] + x : x > 1 ? 1 : x < -1 ? -1 : x;
        }
        u->level = fmaxf(level, u->level * 0.9f);
    }
    if (tape && tape_len + n <= TAPE_MAX) {
        for (int i = 0; i < n * 2; i++) tape[tape_len * 2 + i] = (int16_t)(out[i] * 32767);
        tape_len += n;
    }
    for (int i = 0; i < n; i++) heard[heard_at] = (out[i * 2] + out[i * 2 + 1]) / 2, heard_at = (heard_at + 1) % 2048;
}

static void feed(void *unused, void *stream, int need, int total) {
    (void)unused, (void)total;
    static float out[BLOCK * 2];
    for (int left = need / (4 * speakers); left > 0; left -= BLOCK) {
        int n = left < BLOCK ? left : BLOCK;
        mix(out, n);
        if (speakers == 2) {
            sdl.PutAudioStreamData(stream, out, n * 8);
            continue;
        }
        /* Adelante, centro, graves, atrás y a los lados, en el orden de SDL. */
        static float all[BLOCK * 8], deep;
        for (int i = 0; i < n; i++) {
            float l = out[i * 2], r = out[i * 2 + 1], *a = all + i * speakers, master = buses[0].now;
            deep += ((l + r) / 2 - deep) * 0.012f;
            a[0] = l, a[1] = r, a[2] = (l + r) * 0.35f, a[3] = deep, a[4] = rear[i * 2] * master, a[5] = rear[i * 2 + 1] * master;
            if (speakers == 8) a[6] = (l + a[4]) * 0.5f, a[7] = (r + a[5]) * 0.5f;
        }
        sdl.PutAudioStreamData(stream, all, n * 4 * speakers);
    }
}

static bool open_output(uint32_t device, int channels) {
    void *old = output;
    output = NULL;
    if (old) sdl.DestroyAudioStream(old);
    speakers = channels;
    Spec spec = {FORMAT_F32, channels, RATE};
    output = sdl.OpenAudioDeviceStream(device, &spec, feed, NULL);
    if (output) sdl.ResumeAudioStreamDevice(output);
    return output != NULL;
}

static void start(void) {
    static bool tried;
    if (tried) return;
    tried = true;
    for (int i = 0; i < BUSES; i++) buses[i].volume = buses[i].now = 1;
    if (!sdl_load() || !sdl.InitSubSystem(INIT_AUDIO)) return;
    open_output(0xFFFFFFFFu, 2);
}
static void hold(void) { start(), output ? (void)sdl.LockAudioStream(output) : (void)0; }
static void let_go(void);

/* ---- Parlantes ---- */

static uint32_t places[32];
int64_t snd_devices(void) {
    start();
    int n = 0;
    uint32_t *all = sdl_load() ? sdl.GetAudioPlaybackDevices(&n) : NULL;
    for (int i = 0; i < n && i < 32; i++) places[i] = all[i];
    if (all) sdl.free(all);
    return n < 32 ? n : 32;
}
const char *snd_device(int64_t i) {
    const char *name = i >= 0 && i < 32 && places[i] ? sdl.GetAudioDeviceName(places[i]) : NULL;
    return name ? name : "";
}
/* Con -1 vuelve al que elija el sistema. Lo que suena sigue sonando. */
bool snd_use_device(int64_t i, int64_t channels) {
    start();
    if (!sdl_load() || i >= 32) return false;
    int c = channels >= 8 ? 8 : channels >= 6 ? 6 : 2;
    if (open_output(i < 0 ? 0xFFFFFFFFu : places[i], c)) return true;
    snprintf(message, sizeof message, "no se pudo usar esa salida de sonido: %s", sdl.GetError());
    open_output(0xFFFFFFFFu, 2);
    return false;
}

static void let_go(void) { if (output) sdl.UnlockAudioStream(output); }

static Sound *add(int channels, int rate, int64_t frames) {
    Sound *s = calloc(1, sizeof *s);
    if (!s) return NULL;
    s->channels = channels, s->rate = rate, s->frames = frames;
    s->next = sounds, sounds = s;
    return s;
}

static Sound *load_vorbis(uint8_t *file, size_t len, const char *path) {
    int error = 0;
    stb_vorbis *v = len > INT32_MAX ? NULL : stb_vorbis_open_memory(file, (int)len, &error, NULL);
    if (!v) {
        snprintf(message, sizeof message, "no se pudo abrir `%s`: el OGG está dañado", path);
        free(file);
        return NULL;
    }
    stb_vorbis_info info = stb_vorbis_get_info(v);
    int channels = info.channels > 1 ? 2 : 1;
    int64_t frames = stb_vorbis_stream_length_in_samples(v);
    Sound *s = frames > 0 ? add(channels, (int)info.sample_rate, frames) : NULL;
    if (s && frames > (int64_t)info.sample_rate * 12) {
        s->file = file, s->file_len = len;
    } else {
        if (s) {
            s->data = calloc((size_t)frames, (size_t)channels * 2);
            if (s->data) s->frames = stb_vorbis_get_samples_short_interleaved(v, channels, s->data, (int)(frames * channels)), s->frames = frames;
        }
        free(file);
    }
    stb_vorbis_close(v);
    if (!s) snprintf(message, sizeof message, "no se pudo abrir `%s`: está vacío", path);
    return s;
}

static Sound *load_mp3(uint8_t *file, size_t len, const char *path) {
    drmp3 d;
    if (!drmp3_init_memory(&d, file, len, NULL)) {
        snprintf(message, sizeof message, "no se pudo abrir `%s`: el MP3 está dañado", path);
        free(file);
        return NULL;
    }
    int64_t frames = (int64_t)drmp3_get_pcm_frame_count(&d);
    Sound *s = frames > 0 && d.channels <= 2 ? add((int)d.channels, (int)d.sampleRate, frames) : NULL;
    if (!s) snprintf(message, sizeof message, "no se pudo abrir `%s`: está vacío", path);
    if (s && frames > (int64_t)d.sampleRate * 12) {
        s->file = file, s->file_len = len, s->mp3 = true;
    } else {
        if (s && (s->data = calloc((size_t)frames, (size_t)d.channels * 2))) drmp3_read_pcm_frames_s16(&d, (drmp3_uint64)frames, s->data);
        free(file);
    }
    drmp3_uninit(&d);
    return s;
}

static Sound *load_flac(uint8_t *file, size_t len, const char *path) {
    unsigned channels = 0, rate = 0;
    drflac_uint64 frames = 0;
    int16_t *data = drflac_open_memory_and_read_pcm_frames_s16(file, len, &channels, &rate, &frames, NULL);
    free(file);
    Sound *s = data && frames && channels && channels <= 2 ? add((int)channels, (int)rate, (int64_t)frames) : NULL;
    if (s && (s->data = malloc((size_t)frames * channels * 2))) memcpy(s->data, data, (size_t)frames * channels * 2);
    drflac_free(data, NULL);
    if (!s || !s->data) return snprintf(message, sizeof message, "no se pudo abrir `%s`: el FLAC está dañado o tiene más de dos canales", path), NULL;
    return s;
}

/* Entrega NULL si no se pudo; el motivo queda en `snd_error`. */
Sound *snd_load(const char *path) {
    size_t len;
    uint8_t *file = asset_read(path, &len), *data = NULL, *ready = NULL;
    if (!file) {
        snprintf(message, sizeof message, "no se pudo leer `%s`", path);
        return NULL;
    }
    if (len > 4 && memcmp(file, "OggS", 4) == 0) return load_vorbis(file, len, path);
    if (len > 4 && memcmp(file, "fLaC", 4) == 0) return load_flac(file, len, path);
    if (len > 4 && (memcmp(file, "ID3", 3) == 0 || (file[0] == 0xFF && (file[1] & 0xE6) == 0xE2))) return load_mp3(file, len, path);
    if (!sdl_load()) return free(file), NULL;
    Spec spec;
    uint32_t size;
    int bytes = 0;
    bool ok = sdl.LoadWAV_IO(sdl.IOFromConstMem(file, len), true, &spec, &data, &size);
    free(file);
    if (ok) {
        Spec want = {FORMAT_S16, spec.channels > 1 ? 2 : 1, spec.rate};
        ok = sdl.ConvertAudioSamples(&spec, data, (int)size, &want, &ready, &bytes);
        sdl.free(data);
        int frame = want.channels * 2;
        Sound *s = ok && bytes >= frame ? add(want.channels, spec.rate, bytes / frame) : NULL;
        if (s && (s->data = malloc((size_t)bytes))) memcpy(s->data, ready, (size_t)bytes);
        if (ok) sdl.free(ready);
        if (s && s->data) return s;
    }
    snprintf(message, sizeof message, "no se pudo abrir `%s`: %s", path, sdl.GetError());
    return NULL;
}

Sound *snd_from(const double *samples, int64_t count, int64_t rate) {
    if (count < 1 || count > INT32_MAX / 4 || rate < 1000 || rate > 384000) {
        snprintf(message, sizeof message, "este sonido no se puede usar");
        return NULL;
    }
    Sound *s = add(1, (int)rate, count);
    if (!s || !(s->data = malloc((size_t)count * 2))) return NULL;
    for (int64_t i = 0; i < count; i++) {
        double v = samples[i];
        s->data[i] = (int16_t)(v > 1 ? 32767 : v < -1 ? -32767 : v * 32767);
    }
    return s;
}

/* Para el sonido de los videos. */
void *snd_stereo(const float *samples, int64_t frames, int64_t rate) {
    Sound *s = add(2, (int)rate, frames);
    if (!s || !(s->data = malloc((size_t)frames * 4))) return NULL;
    for (int64_t i = 0; i < frames * 2; i++) s->data[i] = (int16_t)(fminf(fmaxf(samples[i], -1), 1) * 32767);
    return s;
}

double snd_seconds(Sound *s) { return (double)s->frames / s->rate; }

/* Entrega el número de la voz, o 0 si no suena. */
int64_t snd_play(Sound *s, double volume, double pitch, double pan, int64_t bus, bool loop, double fade, double from, int64_t rank) {
    hold();
    Voice *v = NULL, *oldest = &voices[0];
    for (int i = 0; i < VOICES && !v; i++) {
        Voice *x = &voices[i];
        if (!x->sound) v = x;
        /* Lo que se repite, como la música, es lo último en cortarse. */
        else if (x->rank != oldest->rank ? x->rank < oldest->rank : x->loop != oldest->loop ? oldest->loop : x->number < oldest->number) oldest = x;
    }
    if (!v && oldest->rank > rank) return let_go(), 0;
    if (!v) end(oldest), v = oldest;
    if (output) {
        v->rank = (int)rank, v->sound = s, v->number = ++voices_started, v->speed = pitch, v->volume = (float)volume, v->pan = (float)pan;
        v->bus = bus >= 0 && bus < BUSES ? (int)bus : 0, v->loop = loop;
        v->at = from > 0 ? fmin(from * s->rate, (double)s->frames) : 0;
        v->fade = fade > 0 ? 0 : 1, v->fade_step = fade > 0 ? (float)(1 / (fade * RATE)) : 0;
        float angle = (v->pan + 1) * 0.785398163f;
        v->left = cosf(angle) * 1.41421356f * v->volume, v->right = sinf(angle) * 1.41421356f * v->volume;
        if (!s->data) {
            if (s->mp3) {
                v->mp3 = calloc(1, sizeof *v->mp3);
                if (v->mp3 && !drmp3_init_memory(v->mp3, s->file, s->file_len, NULL)) free(v->mp3), v->mp3 = NULL;
            } else {
                v->ogg = stb_vorbis_open_memory(s->file, (int)s->file_len, NULL, NULL);
            }
            v->chunk = malloc(CHUNK * 2 * sizeof *v->chunk);
            if ((!v->ogg && !v->mp3) || !v->chunk) end(v);
        }
    }
    int64_t number = v->sound ? v->number : 0;
    let_go();
    return number;
}

static Voice *find(int64_t number) {
    for (int i = 0; i < VOICES && number > 0; i++)
        if (voices[i].sound && voices[i].number == number) return &voices[i];
    return NULL;
}

bool snd_playing(int64_t number) {
    hold();
    bool on = find(number) != NULL;
    let_go();
    return on;
}

double snd_position(int64_t number) {
    hold();
    Voice *v = find(number);
    double t = v ? v->at / v->sound->rate : 0;
    let_go();
    return t;
}

/* 0 volumen, 1 tono, 2 lado, 3 pausa, 4 momento, 5 apagar en tantos segundos, 6
 * frecuencia hasta la que pasa un muro, 7 a qué canal manda eco, 8 cuánto, y 9 cuánto
 * suena atrás. */
void snd_set(int64_t number, int64_t what, double value) {
    hold();
    Voice *v = find(number);
    if (v) {
        if (what == 0) v->volume = (float)value;
        if (what == 1) v->speed = value;
        if (what == 2) v->pan = (float)value;
        if (what == 3) v->paused = value != 0;
        if (what == 4) v->at = fmin(fmax(value * v->sound->rate, 0), (double)v->sound->frames);
        if (what == 6) v->dull = value > 0 && value < 20000 ? (float)(1 - exp(-6.283185307 * value / RATE)) : 0;
        if (what == 7) v->hall = value > 0 && value < BUSES ? (int)value : 0;
        if (what == 8) v->hall_mix = (float)value;
        if (what == 9) v->back = (float)fmin(fmax(value, 0), 1);
        if (what == 5) {
            if (value <= 0) end(v);
            else v->stop_after = true, v->fade_step = (float)(-1 / (value * RATE));
        }
    }
    let_go();
}

/* Dónde está el sonido respecto de la cabeza, con largo 1: a la derecha, arriba y
 * adelante. El que está de lado llega antes a un oído, y la cabeza le quita brillo al
 * otro; atrás y abajo suena más opaco. */
void snd_ears(int64_t number, double x, double y, double z) {
    hold();
    Voice *v = find(number);
    if (v) {
        if (!v->line) v->line = calloc(EAR, sizeof *v->line);
        v->ears = v->line != NULL, v->pan = 0;
        for (int c = 0; c < 2; c++) {
            double side = c ? x : -x, angle = asin(fmin(fmax(side, -1), 1));
            /* La fórmula de Woodworth: una cabeza de 8.75 centímetros. */
            v->late[c] = (float)((0.0875 / 343) * (1.5707963 - angle * 0.5 - sin(angle) * 0.5) * RATE * 0.9);
            v->shade[c] = (float)(1 - exp(-6.283185307 * (side > 0 ? 16000 : 16000 * pow(0.14, -side)) / RATE));
        }
        v->dim = (float)fmin(fmax((z < 0 ? -z * 0.55 : 0) + (y < 0 ? -y * 0.3 : -y * 0.12), 0), 0.8);
    }
    let_go();
}

void snd_stop_all(void) {
    hold();
    for (int i = 0; i < VOICES; i++)
        if (voices[i].sound) end(&voices[i]);
    let_go();
}

/* 0 volumen, 1 a qué canal va, 2 y 3 filtros, 4 a 6 eco, 7 y 8 sala, 9
 * distorsión y 10 quitar todos los efectos. */
void snd_bus(int64_t bus, int64_t what, double value) {
    if (bus < 0 || bus >= BUSES) return;
    hold();
    Bus *b = &buses[bus];
    /* Cuánto se acerca el filtro a cada valor nuevo, según su frecuencia. */
    float cut = value > 0 ? (float)(1 - exp(-6.283185307 * value / RATE)) : 0;
    if (what == 0) b->volume = (float)value;
    if (what == 1 && value < bus) b->into = (int)value;
    if (what == 2) b->low = cut;
    if (what == 3) b->high = cut;
    if (what == 4) {
        b->echo_time = (float)fmin(fmax(value, 0.001), 1.99);
        if (!b->echo) b->echo = calloc(ECHO_MAX * 2, sizeof(float));
    }
    if (what == 5) b->echo_back = (float)fmin(fmax(value, 0), 0.95);
    if (what == 6) b->echo_mix = (float)value;
    if (what == 7) {
        b->room = (float)(0.7 + fmin(fmax(value, 0), 1) * 0.28);
        for (int k = 0; k < 8; k++)
            if (!b->combs[k]) b->combs[k] = calloc((size_t)comb_sizes[k], sizeof(float));
    }
    if (what == 8) b->room_mix = (float)value;
    if (what == 9) b->drive = (float)value;
    if (what >= 11 && what <= 15 && !b->back) b->back = calloc(SHORT_MAX * 2, sizeof(float));
    if (what == 11) b->chorus = (float)value;
    if (what == 12) b->chorus_rate = (float)value;
    if (what == 13) b->phase = (float)value;
    if (what == 14) b->phase_rate = (float)value;
    if (what == 15) b->pitch = (float)fmin(fmax(value, 0.25), 4);
    if (what == 16) b->press_from = (float)fmax(value, 0.001);
    if (what == 17) b->press_by = (float)value;
    if (what == 18) b->ceiling = (float)value;
    if (what == 19) b->width = (float)value;
    if (what == 10) memset(b->bands, 0, sizeof b->bands), b->chorus = b->phase = b->pitch = b->press_by = b->ceiling = b->width = 0;
    if (what == 10) b->low = b->high = b->echo_mix = b->room_mix = b->drive = 0;
    let_go();
}

/* Un filtro de los diez de cada canal. `kind`: 0 lo quita, 1 sube o baja una
 * zona, 2 los graves, 3 los agudos, 4 deja solo una zona y 5 la quita. Son las
 * fórmulas de Robert Bristow-Johnson. */
void snd_band(int64_t bus, int64_t i, int64_t kind, double hertz, double gain, double q) {
    if (bus < 0 || bus >= BUSES || i < 0 || i >= BANDS) return;
    double w = 6.283185307 * fmin(fmax(hertz, 10), RATE * 0.49) / RATE, a = pow(10, gain / 40), al = sin(w) / (2 * fmax(q, 0.05)), c = cos(w);
    double b0 = 1, b1 = 0, b2 = 0, a0 = 1, a1 = 0, a2 = 0, r = 2 * sqrt(a) * al;
    if (kind == 1) b0 = 1 + al * a, b1 = -2 * c, b2 = 1 - al * a, a0 = 1 + al / a, a1 = -2 * c, a2 = 1 - al / a;
    if (kind == 2) b0 = a * (a + 1 - (a - 1) * c + r), b1 = 2 * a * (a - 1 - (a + 1) * c), b2 = a * (a + 1 - (a - 1) * c - r),
        a0 = a + 1 + (a - 1) * c + r, a1 = -2 * (a - 1 + (a + 1) * c), a2 = a + 1 + (a - 1) * c - r;
    if (kind == 3) b0 = a * (a + 1 + (a - 1) * c + r), b1 = -2 * a * (a - 1 + (a + 1) * c), b2 = a * (a + 1 + (a - 1) * c - r),
        a0 = a + 1 - (a - 1) * c + r, a1 = 2 * (a - 1 - (a + 1) * c), a2 = a + 1 - (a - 1) * c - r;
    if (kind == 4) b0 = al, b1 = 0, b2 = -al, a0 = 1 + al, a1 = -2 * c, a2 = 1 - al;
    if (kind == 5) b0 = 1, b1 = -2 * c, b2 = 1, a0 = 1 + al, a1 = -2 * c, a2 = 1 - al;
    hold();
    Band *f = &buses[bus].bands[i];
    f->b0 = (float)(b0 / a0), f->b1 = (float)(b1 / a0), f->b2 = (float)(b2 / a0), f->a1 = (float)(a1 / a0), f->a2 = (float)(a2 / a0);
    f->on = kind != 0;
    let_go();
}

/* Deja varias voces en el mismo instante. */
void snd_sync(const int64_t *ids, int64_t count) {
    hold();
    Voice *first = count > 0 ? find(ids[0]) : NULL;
    for (int64_t i = 0; first && i < count; i++) {
        Voice *v = find(ids[i]);
        if (v) v->at = first->at / first->sound->rate * v->sound->rate, v->paused = false;
    }
    let_go();
}

/* ---- Grabar ---- */

/* Graba lo que suena, hasta `snd_tape_end`. */
bool snd_tape(void) {
    int16_t *more = malloc((size_t)TAPE_MAX * 4);
    if (!more) return false;
    hold();
    free(tape);
    tape = more, tape_len = 0;
    let_go();
    return true;
}
Sound *snd_tape_end(void) {
    hold();
    int16_t *data = tape;
    int n = tape_len;
    tape = NULL, tape_len = 0;
    let_go();
    if (!data || !n) return free(data), snprintf(message, sizeof message, "no se grabó nada"), NULL;
    Sound *s = add(2, RATE, n);
    int16_t *fit = realloc(data, (size_t)n * 4);
    if (s) s->data = fit ? fit : data;
    return s;
}

static void *mic;
static float *mic_data;
static int mic_len;
bool snd_mic(bool on) {
    if (mic) sdl.DestroyAudioStream(mic), mic = NULL;
    if (!on) return true;
    start();
    if (!sdl_load() || !sdl.InitSubSystem(INIT_AUDIO)) return false;
    Spec spec = {FORMAT_F32, 1, RATE};
    mic = sdl.OpenAudioDeviceStream(0xFFFFFFFEu, &spec, NULL, NULL);
    if (!mic) return snprintf(message, sizeof message, "no se pudo usar el micrófono: %s", sdl.GetError()), false;
    sdl.ResumeAudioStreamDevice(mic);
    return true;
}
/* Cuánto llegó desde la última vez; se lee con `snd_mic_at`. */
int64_t snd_mic_read(void) {
    if (!mic_data) mic_data = malloc(RATE * sizeof *mic_data);
    int n = mic && mic_data ? sdl.GetAudioStreamData(mic, mic_data, RATE * (int)sizeof *mic_data) : 0;
    return mic_len = n > 0 ? n / (int)sizeof *mic_data : 0;
}
double snd_mic_at(int64_t i) { return i >= 0 && i < mic_len ? mic_data[i] : 0; }

int64_t snd_frames(Sound *s) { return s->data ? s->frames : 0; }
int64_t snd_rate(Sound *s) { return s->rate; }
double snd_sample(Sound *s, int64_t i, bool right) { return s->data && i >= 0 && i < s->frames ? s->data[i * s->channels + (right ? s->channels - 1 : 0)] / 32768.0 : 0; }

static void little(uint8_t *p, uint32_t n) { for (int i = 0; i < 4; i++) p[i] = (uint8_t)(n >> i * 8); }
bool snd_save(Sound *s, const char *path) {
    if (!s->data) return false;
    uint32_t bytes = (uint32_t)(s->frames * s->channels * 2);
    uint8_t h[44] = "RIFF    WAVEfmt     \1\0";
    little(h + 4, bytes + 36), little(h + 16, 16), h[22] = (uint8_t)s->channels, little(h + 24, (uint32_t)s->rate);
    little(h + 28, (uint32_t)(s->rate * s->channels * 2)), h[32] = (uint8_t)(s->channels * 2), h[34] = 16;
    memcpy(h + 36, "data", 4), little(h + 40, bytes);
#ifdef _WIN32
    static wchar_t wide[ASSET_PATH];
    FILE *f = MultiByteToWideChar(CP_UTF8, 0, path, -1, wide, ASSET_PATH) ? _wfopen(wide, L"wb") : NULL;
#else
    FILE *f = fopen(path, "wb");
#endif
    bool ok = f && fwrite(h, 1, 44, f) == 44 && fwrite(s->data, 1, bytes, f) == bytes;
    if (f && fclose(f)) ok = false;
    return ok;
}

double snd_level(int64_t bus) { return bus >= 0 && bus < BUSES ? buses[bus].level : 0; }

/* Cuánto suena cerca de una frecuencia, de 0 a 1 más o menos. */
double snd_spectrum(double frequency) {
    double re = 0, im = 0, w = 6.283185307 * frequency / RATE;
    for (int i = 0; i < 2048; i++) {
        double x = heard[(heard_at + i) % 2048] * (0.5 - 0.5 * cos(6.283185307 * i / 2047));
        re += x * cos(w * i), im += x * sin(w * i);
    }
    return sqrt(re * re + im * im) / 512;
}

/* Para probar sin parlantes: mezcla y entrega el valor más alto de cada lado,
 * izquierda * 1000 + derecha. */
int64_t snd_probe(double seconds) {
    hold();
    float l = 0, r = 0;
    static float out[BLOCK * 2];
    for (int left = (int)(seconds * RATE); left > 0; left -= BLOCK) {
        int n = left < BLOCK ? left : BLOCK;
        mix(out, n);
        for (int i = 0; i < n; i++) l = fmaxf(l, fabsf(out[i * 2])), r = fmaxf(r, fabsf(out[i * 2 + 1]));
    }
    let_go();
    return (int64_t)(l * 999) * 1000 + (int64_t)(r * 999);
}
