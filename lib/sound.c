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

typedef struct { uint32_t format; int channels, rate; } Spec;

enum { INIT_AUDIO = 0x10, FORMAT_F32 = 0x8120, FORMAT_S16 = 0x8010, RATE = 44100, VOICES = 128, BUSES = 16, BLOCK = 512, CHUNK = 4096 };

#define SDL_FUNCTIONS(F) \
    F(bool, InitSubSystem, (uint32_t)) \
    F(const char *, GetError, (void)) \
    F(void *, OpenAudioDeviceStream, (uint32_t, const Spec *, void (*)(void *, void *, int, int), void *)) \
    F(bool, ResumeAudioStreamDevice, (void *)) \
    F(bool, PutAudioStreamData, (void *, const void *, int)) \
    F(bool, LockAudioStream, (void *)) \
    F(bool, UnlockAudioStream, (void *)) \
    F(void *, IOFromConstMem, (const void *, size_t)) \
    F(bool, LoadWAV_IO, (void *, bool, Spec *, uint8_t **, uint32_t *)) \
    F(bool, ConvertAudioSamples, (const Spec *, const uint8_t *, int, const Spec *, uint8_t **, int *)) \
    F(void, free, (void *))
#include "sdl.h"

/* Los cortos se guardan listos para sonar. Los OGG largos se leen de a poco. */
typedef struct Sound {
    int channels, rate;
    int64_t frames;
    int16_t *data;
    uint8_t *file;
    size_t file_len;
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
    stb_vorbis *stream;
    int16_t *chunk; /* el trozo leído, y desde qué cuadro es */
    int64_t chunk_at;
    int chunk_len;
} Voice;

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
    float level;
    float mix[BLOCK * 2];
} Bus;

static Voice voices[VOICES];
static Bus buses[BUSES];
static int64_t voices_started;
static void *output;
static Sound *sounds;
static float heard[2048]; /* lo último que sonó, para mirarlo */
static int heard_at;

const char *snd_error(void) { return message; }

static const int comb_sizes[8] = {1557, 1617, 1491, 1422, 1277, 1356, 1188, 1116};
enum { ECHO_MAX = RATE * 2 };

static void effects(Bus *b, int n) {
    float *m = b->mix;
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
        if (i != v->chunk_at + v->chunk_len) stb_vorbis_seek(v->stream, (unsigned)i);
        v->chunk_at = i;
        v->chunk_len = stb_vorbis_get_samples_short_interleaved(v->stream, s->channels, v->chunk, CHUNK * s->channels);
        if (v->chunk_len <= 0) return NULL;
    }
    return v->chunk + (i - v->chunk_at) * s->channels;
}

static void end(Voice *v) {
    if (v->stream) stb_vorbis_close(v->stream);
    free(v->chunk);
    memset(v, 0, sizeof *v);
}

static void mix_voice(Voice *v, int n) {
    Sound *s = v->sound;
    float *m = buses[v->bus].mix;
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
        m[i * 2] += (l0 + (l1 - l0) * t) / 32768 * v->left * v->fade;
        m[i * 2 + 1] += (r0 + (r1 - r0) * t) / 32768 * v->right * v->fade;
        v->at += step;
    }
}

static void mix(float *out, int n) {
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
    for (int i = 0; i < n; i++) heard[heard_at] = (out[i * 2] + out[i * 2 + 1]) / 2, heard_at = (heard_at + 1) % 2048;
}

static void feed(void *unused, void *stream, int need, int total) {
    (void)unused, (void)total;
    static float out[BLOCK * 2];
    for (int left = need / 8; left > 0; left -= BLOCK) {
        int n = left < BLOCK ? left : BLOCK;
        mix(out, n);
        sdl.PutAudioStreamData(stream, out, n * 8);
    }
}

static void start(void) {
    static bool tried;
    if (tried) return;
    tried = true;
    for (int i = 0; i < BUSES; i++) buses[i].volume = buses[i].now = 1;
    if (!sdl_load() || !sdl.InitSubSystem(INIT_AUDIO)) return;
    Spec spec = {FORMAT_F32, 2, RATE};
    output = sdl.OpenAudioDeviceStream(0xFFFFFFFFu, &spec, feed, NULL);
    if (output) sdl.ResumeAudioStreamDevice(output);
}
static void hold(void) { start(), output ? (void)sdl.LockAudioStream(output) : (void)0; }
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

/* Entrega NULL si no se pudo; el motivo queda en `snd_error`. */
Sound *snd_load(const char *path) {
    size_t len;
    uint8_t *file = asset_read(path, &len), *data = NULL, *ready = NULL;
    if (!file) {
        snprintf(message, sizeof message, "no se pudo leer `%s`", path);
        return NULL;
    }
    if (len > 4 && memcmp(file, "OggS", 4) == 0) return load_vorbis(file, len, path);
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

double snd_seconds(Sound *s) { return (double)s->frames / s->rate; }

/* Entrega el número de la voz, o 0 si no suena. */
int64_t snd_play(Sound *s, double volume, double pitch, double pan, int64_t bus, bool loop, double fade, double from) {
    hold();
    Voice *v = NULL, *oldest = &voices[0];
    for (int i = 0; i < VOICES && !v; i++) {
        Voice *x = &voices[i];
        if (!x->sound) v = x;
        /* Lo que se repite, como la música, es lo último en cortarse. */
        else if (x->loop != oldest->loop ? oldest->loop : x->number < oldest->number) oldest = x;
    }
    if (!v) end(oldest), v = oldest;
    if (output) {
        v->sound = s, v->number = ++voices_started, v->speed = pitch, v->volume = (float)volume, v->pan = (float)pan;
        v->bus = bus >= 0 && bus < BUSES ? (int)bus : 0, v->loop = loop;
        v->at = from > 0 ? fmin(from * s->rate, (double)s->frames) : 0;
        v->fade = fade > 0 ? 0 : 1, v->fade_step = fade > 0 ? (float)(1 / (fade * RATE)) : 0;
        float angle = (v->pan + 1) * 0.785398163f;
        v->left = cosf(angle) * 1.41421356f * v->volume, v->right = sinf(angle) * 1.41421356f * v->volume;
        if (!s->data) {
            v->stream = stb_vorbis_open_memory(s->file, (int)s->file_len, NULL, NULL);
            v->chunk = malloc(CHUNK * 2 * sizeof *v->chunk);
            if (!v->stream || !v->chunk) end(v);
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

/* 0 volumen, 1 tono, 2 lado, 3 pausa, 4 momento, 5 apagar en tantos segundos y
 * 6 llegar a un volumen pleno en tantos segundos. */
void snd_set(int64_t number, int64_t what, double value) {
    hold();
    Voice *v = find(number);
    if (v) {
        if (what == 0) v->volume = (float)value;
        if (what == 1) v->speed = value;
        if (what == 2) v->pan = (float)value;
        if (what == 3) v->paused = value != 0;
        if (what == 4) v->at = fmin(fmax(value * v->sound->rate, 0), (double)v->sound->frames);
        if (what == 5) {
            if (value <= 0) end(v);
            else v->stop_after = true, v->fade_step = (float)(-1 / (value * RATE));
        }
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
    if (what == 10) b->low = b->high = b->echo_mix = b->room_mix = b->drive = 0;
    let_go();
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
