/* Sonido, sobre SDL 3.
 *
 * Cada sonido que suena es una "voz" con su propio canal, y SDL las mezcla. Si
 * el equipo no tiene salida de audio, el juego sigue en silencio. */
#include "asset.h"

typedef struct { uint32_t format; int channels, rate; } Spec;

enum { INIT_AUDIO = 0x10, FORMAT_F32 = 0x8120, DEFAULT_DEVICE = -1, VOICES = 64 };

#define SDL_FUNCTIONS(F) \
    F(bool, InitSubSystem, (uint32_t)) \
    F(const char *, GetError, (void)) \
    F(uint32_t, OpenAudioDevice, (uint32_t, const Spec *)) \
    F(void *, CreateAudioStream, (const Spec *, const Spec *)) \
    F(void, DestroyAudioStream, (void *)) \
    F(bool, BindAudioStream, (uint32_t, void *)) \
    F(bool, PutAudioStreamData, (void *, const void *, int)) \
    F(bool, FlushAudioStream, (void *)) \
    F(int, GetAudioStreamAvailable, (void *)) \
    F(bool, SetAudioStreamGain, (void *, float)) \
    F(bool, SetAudioStreamFrequencyRatio, (void *, float)) \
    F(bool, SetAudioStreamGetCallback, (void *, void (*)(void *, void *, int, int), void *)) \
    F(void *, IOFromConstMem, (const void *, size_t)) \
    F(bool, LoadWAV_IO, (void *, bool, Spec *, uint8_t **, uint32_t *))
#include "sdl.h"

typedef struct Sound { Spec spec; const void *data; int size; double seconds; struct Sound *next; } Sound;
/* `number` distingue una voz de otra que después usó el mismo lugar. */
typedef struct { void *stream; int64_t number; bool loop; } Voice;

static Voice voices[VOICES];
static int64_t voices_started;
static uint32_t device;
/* Todos los sonidos; duran lo que dura el programa. */
static Sound *sounds;

const char *snd_error(void) { return message; }

static Sound *add(Spec spec, const void *data, uint32_t size) {
    int frame = spec.channels * (int)(spec.format & 0xFF) / 8;
    Sound *s = calloc(1, sizeof *s);
    if (!s || frame < 1 || spec.rate < 1 || size > INT32_MAX) {
        snprintf(message, sizeof message, "este sonido no se puede usar");
        free(s);
        return NULL;
    }
    s->spec = spec, s->data = data, s->size = (int)size;
    s->seconds = (double)size / frame / spec.rate;
    s->next = sounds, sounds = s;
    return s;
}

/* Entrega NULL si no se pudo; el motivo queda en `snd_error`. */
Sound *snd_load(const char *path) {
    if (!sdl_load()) return NULL;
    size_t len;
    uint8_t *file = asset_read(path, &len), *data = NULL;
    if (!file) {
        snprintf(message, sizeof message, "no se pudo leer `%s`", path);
        return NULL;
    }
    Spec spec;
    uint32_t size;
    void *io = sdl.IOFromConstMem(file, len);
    bool ok = io && sdl.LoadWAV_IO(io, true, &spec, &data, &size);
    free(file);
    if (ok) return add(spec, data, size);
    snprintf(message, sizeof message, "no se pudo abrir `%s`: tiene que ser un sonido WAV (%s)", path, sdl.GetError());
    return NULL;
}

/* Un sonido de un canal a partir de sus valores, de -1 a 1. */
Sound *snd_from(const double *samples, int64_t count, int64_t rate) {
    if (!sdl_load()) return NULL;
    if (count < 1 || count > INT32_MAX / 4 || rate < 1000 || rate > 384000) {
        snprintf(message, sizeof message, "un sonido necesita al menos un valor, y entre 1000 y 384000 por segundo");
        return NULL;
    }
    float *data = malloc((size_t)count * sizeof *data);
    if (!data) return NULL;
    for (int64_t i = 0; i < count; i++) data[i] = (float)samples[i];
    return add((Spec){FORMAT_F32, 1, (int)rate}, data, (uint32_t)count * 4);
}

double snd_seconds(Sound *s) { return s->seconds; }

/* SDL la llama desde su propio hilo cuando a una voz que se repite le quedan
 * pocos datos. */
static void repeat(void *sound, void *stream, int needed, int total) {
    (void)total;
    const Sound *s = sound;
    for (; needed > 0; needed -= s->size) sdl.PutAudioStreamData(stream, s->data, s->size);
}

static void end(Voice *v) {
    if (v->stream) sdl.DestroyAudioStream(v->stream);
    v->stream = NULL;
}

/* Entrega el número de la voz, o 0 si no suena. */
int64_t snd_play(Sound *s, double volume, double pitch, bool loop) {
    static bool tried;
    if (!tried) {
        tried = true;
        if (sdl.InitSubSystem(INIT_AUDIO)) device = sdl.OpenAudioDevice((uint32_t)DEFAULT_DEVICE, NULL);
    }
    if (!device) return 0;
    Voice *free_voice = NULL, *oldest = &voices[0];
    for (Voice *v = voices; v < voices + VOICES; v++) {
        if (v->stream && sdl.GetAudioStreamAvailable(v->stream) == 0) end(v);
        if (!v->stream && !free_voice) free_voice = v;
        /* Lo que se repite, como la música, es lo último en cortarse. */
        if (v->loop != oldest->loop ? oldest->loop : v->number < oldest->number) oldest = v;
    }
    /* Con todo ocupado, se corta la que lleva más tiempo. */
    Voice *v = free_voice ? free_voice : oldest;
    end(v);
    v->stream = sdl.CreateAudioStream(&s->spec, NULL);
    if (!v->stream) return 0;
    v->number = ++voices_started, v->loop = loop;
    sdl.SetAudioStreamGain(v->stream, (float)volume);
    sdl.SetAudioStreamFrequencyRatio(v->stream, (float)pitch);
    /* Se conecta antes de llenarla: así SDL ya sabe a qué formato convertir. */
    if (!sdl.BindAudioStream(device, v->stream)) {
        end(v);
        return 0;
    }
    sdl.PutAudioStreamData(v->stream, s->data, s->size);
    if (loop && s->size > 0) sdl.SetAudioStreamGetCallback(v->stream, repeat, s);
    else sdl.FlushAudioStream(v->stream);
    return v->number;
}

static Voice *find(int64_t number) {
    for (Voice *v = voices; v < voices + VOICES; v++)
        if (v->stream && v->number == number) return v;
    return NULL;
}

void snd_stop(int64_t number) {
    Voice *v = find(number);
    if (v) end(v);
}

void snd_stop_all(void) {
    for (Voice *v = voices; v < voices + VOICES; v++) end(v);
}

void snd_volume(int64_t number, double volume) {
    Voice *v = find(number);
    if (v) sdl.SetAudioStreamGain(v->stream, (float)volume);
}

bool snd_playing(int64_t number) {
    Voice *v = find(number);
    return v && sdl.GetAudioStreamAvailable(v->stream) > 0;
}
