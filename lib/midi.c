/* Música en MIDI, tocada con los instrumentos de un archivo SoundFont. */
#include "asset.h"
#define TSF_IMPLEMENTATION
#define TSF_NO_STDIO
#define TSF_STATIC
#include "third_party/tsf.h"
#define TML_IMPLEMENTATION
#define TML_NO_STDIO
#define TML_STATIC
#include "third_party/tml.h"

static char problem[512];
const char *mid_error(void) { return problem; }

typedef struct { tml_message *first; double *rows; int count; } Song;

/* Las notas, de a seis números: canal, nota, fuerza, inicio, largo e instrumento. */
Song *mid_load(const char *path) {
    size_t len;
    uint8_t *file = asset_read(path, &len);
    if (!file) return snprintf(problem, sizeof problem, "no se pudo leer `%s`", path), NULL;
    Song *s = calloc(1, sizeof *s);
    if (s) s->first = len < INT32_MAX ? tml_load_memory(file, (int)len) : NULL;
    free(file);
    if (!s || !s->first) return free(s), snprintf(problem, sizeof problem, "`%s` no es un archivo MIDI", path), NULL;
    int total = 0, programs[16] = {0}, open[16][128];
    for (tml_message *m = s->first; m; m = m->next) total += m->type == TML_NOTE_ON;
    s->rows = malloc((size_t)(total + 1) * 6 * sizeof *s->rows);
    if (!s->rows) return snprintf(problem, sizeof problem, "no queda memoria"), NULL;
    memset(open, -1, sizeof open);
    unsigned last = 0;
    for (tml_message *m = s->first; m; m = m->next) {
        int c = m->channel & 15, k = m->key & 127;
        last = m->time;
        if (m->type == TML_PROGRAM_CHANGE) programs[c] = m->program;
        bool on = m->type == TML_NOTE_ON && m->velocity > 0, off = m->type == TML_NOTE_OFF || (m->type == TML_NOTE_ON && !m->velocity);
        if ((on || off) && open[c][k] >= 0) {
            double *r = s->rows + open[c][k] * 6;
            r[4] = m->time / 1000.0 - r[3], open[c][k] = -1;
        }
        if (on && s->count < total) {
            double r[6] = {c, k, m->velocity / 127.0, m->time / 1000.0, 0.5, programs[c]};
            memcpy(s->rows + s->count * 6, r, sizeof r), open[c][k] = s->count++;
        }
    }
    for (int c = 0; c < 16; c++)
        for (int k = 0; k < 128; k++)
            if (open[c][k] >= 0) s->rows[open[c][k] * 6 + 4] = last / 1000.0 - s->rows[open[c][k] * 6 + 3];
    return s;
}
void mid_free(Song *s) { tml_free(s->first), free(s->rows), free(s); }
int64_t mid_count(Song *s) { return s->count; }
double mid_at(Song *s, int64_t i, int64_t what) { return i >= 0 && i < s->count && what >= 0 && what < 6 ? s->rows[i * 6 + what] : 0; }
double mid_length(Song *s) { unsigned l = 0; tml_get_info(s->first, NULL, NULL, NULL, NULL, &l); return l / 1000.0; }

tsf *mid_font(const char *path) {
    size_t len;
    uint8_t *file = asset_read(path, &len);
    if (!file) return snprintf(problem, sizeof problem, "no se pudo leer `%s`", path), NULL;
    tsf *f = len < INT32_MAX ? tsf_load_memory(file, (int)len) : NULL;
    free(file);
    if (!f) snprintf(problem, sizeof problem, "`%s` no es un SoundFont", path);
    return f;
}

void *snd_stereo(const float *samples, int64_t frames, int64_t rate);
/* Toca la canción entera y entrega un sonido estéreo. */
void *mid_play(Song *s, tsf *f, double tail) {
    enum { RATE = 44100, BLOCK = 64 };
    int64_t frames = (int64_t)((mid_length(s) + tail) * RATE);
    if (frames < 1 || frames > (int64_t)RATE * 1800) return snprintf(problem, sizeof problem, "una canción dura hasta media hora"), NULL;
    float *out = malloc((size_t)(frames + BLOCK) * 2 * sizeof *out);
    if (!out) return snprintf(problem, sizeof problem, "no queda memoria"), NULL;
    tsf_reset(f), tsf_set_output(f, TSF_STEREO_INTERLEAVED, RATE, -8);
    tsf_channel_set_bank_preset(f, 9, 128, 0);
    tml_message *m = s->first;
    for (int64_t at = 0; at < frames; at += BLOCK) {
        double now = (double)(at + BLOCK) * 1000 / RATE;
        for (; m && m->time <= now; m = m->next) {
            if (m->type == TML_PROGRAM_CHANGE) tsf_channel_set_presetnumber(f, m->channel, m->program, m->channel == 9);
            if (m->type == TML_NOTE_ON) tsf_channel_note_on(f, m->channel, m->key, (float)m->velocity / 127);
            if (m->type == TML_NOTE_OFF) tsf_channel_note_off(f, m->channel, m->key);
            if (m->type == TML_PITCH_BEND) tsf_channel_set_pitchwheel(f, m->channel, m->pitch_bend);
            if (m->type == TML_CONTROL_CHANGE) tsf_channel_midi_control(f, m->channel, m->control, m->control_value);
        }
        tsf_render_float(f, out + at * 2, BLOCK, 0);
    }
    void *sound = snd_stereo(out, frames, RATE);
    free(out);
    return sound;
}
