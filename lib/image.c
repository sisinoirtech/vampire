/* Lector de imágenes PNG. Acepta todos los tipos de color, profundidades y el
 * entrelazado. Desconfía del archivo: ningún dato suyo se usa sin revisar que
 * quepa donde va. */
#include "asset.h"

typedef struct { int width, height; uint8_t *pixels; } Image;

static char message[512];

/* ---- Descompresión (RFC 1951) ---- */

typedef struct {
    const uint8_t *in;
    size_t in_len, in_pos;
    uint64_t bits;
    int bit_count;
    uint8_t *out;
    size_t out_len, out_pos;
} Inflate;

/* Tabla que lleva de los próximos 15 bits al símbolo y su largo. */
typedef struct { uint16_t entry[1 << 15]; } Codes;

static void fill_bits(Inflate *s) {
    while (s->bit_count <= 48 && s->in_pos < s->in_len) {
        s->bits |= (uint64_t)s->in[s->in_pos++] << s->bit_count;
        s->bit_count += 8;
    }
}

/* Entrega -1 si se acabaron los datos. */
static int take_bits(Inflate *s, int n) {
    fill_bits(s);
    if (s->bit_count < n) return -1;
    int v = (int)(s->bits & ((UINT64_C(1) << n) - 1));
    s->bits >>= n, s->bit_count -= n;
    return v;
}

static bool make_codes(Codes *c, const uint8_t *lengths, int count) {
    int per_length[16] = {0}, next[16] = {0}, code = 0, left = 1;
    for (int i = 0; i < count; i++) per_length[lengths[i]]++;
    per_length[0] = 0;
    for (int len = 1; len <= 15; len++) {
        left = left * 2 - per_length[len];
        if (left < 0) return false; /* hay más códigos de los que caben */
        code = (code + per_length[len - 1]) << 1;
        next[len] = code;
    }
    memset(c->entry, 0, sizeof c->entry);
    for (int i = 0; i < count; i++) {
        int len = lengths[i];
        if (!len) continue;
        /* Los códigos vienen con el primer bit adelante; la tabla, al revés. */
        unsigned value = (unsigned)next[len]++, reversed = 0;
        for (int b = 0; b < len; b++) reversed |= (value >> b & 1) << (len - 1 - b);
        for (unsigned k = reversed; k < 1u << 15; k += 1u << len) c->entry[k] = (uint16_t)(i << 4 | len);
    }
    return true;
}

static int take_symbol(Inflate *s, const Codes *c) {
    fill_bits(s);
    int e = c->entry[s->bits & 0x7FFF], len = e & 15;
    if (!len || len > s->bit_count) return -1;
    s->bits >>= len, s->bit_count -= len;
    return e >> 4;
}

static bool inflate_block(Inflate *s, const Codes *symbols, const Codes *distances) {
    static const uint16_t length_base[29] = {3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 15, 17, 19, 23, 27,
        31, 35, 43, 51, 59, 67, 83, 99, 115, 131, 163, 195, 227, 258};
    static const uint8_t length_extra[29] = {0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3,
        3, 3, 4, 4, 4, 4, 5, 5, 5, 5, 0};
    static const uint16_t far_base[30] = {1, 2, 3, 4, 5, 7, 9, 13, 17, 25, 33, 49, 65, 97, 129, 193,
        257, 385, 513, 769, 1025, 1537, 2049, 3073, 4097, 6145, 8193, 12289, 16385, 24577};
    for (;;) {
        int v = take_symbol(s, symbols);
        if (v < 0) return false;
        if (v < 256) {
            if (s->out_pos == s->out_len) return false;
            s->out[s->out_pos++] = (uint8_t)v;
            continue;
        }
        if (v == 256) return true;
        if (v > 285) return false;
        int extra = take_bits(s, length_extra[v - 257]);
        int d = extra < 0 ? -1 : take_symbol(s, distances);
        if (d < 0 || d > 29) return false;
        int far_extra = take_bits(s, d < 4 ? 0 : d / 2 - 1);
        if (far_extra < 0) return false;
        size_t len = (size_t)length_base[v - 257] + (size_t)extra, back = (size_t)far_base[d] + (size_t)far_extra;
        if (back > s->out_pos || len > s->out_len - s->out_pos) return false;
        /* De a uno, porque el origen puede alcanzar al destino. */
        for (uint8_t *to = s->out + s->out_pos, *end = to + len; to < end; to++) *to = to[-(ptrdiff_t)back];
        s->out_pos += len;
    }
}

/* Lee los códigos propios de un bloque. */
static bool read_codes(Inflate *s, Codes *symbols, Codes *distances) {
    static const uint8_t order[19] = {16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15};
    uint8_t lengths[320] = {0};
    int symbol_count = take_bits(s, 5) + 257, far_count = take_bits(s, 5) + 1, code_count = take_bits(s, 4) + 4;
    if (symbol_count < 257 || far_count < 1 || code_count < 4 || symbol_count > 286) return false;
    for (int i = 0; i < code_count; i++) {
        int v = take_bits(s, 3);
        if (v < 0) return false;
        lengths[order[i]] = (uint8_t)v;
    }
    if (!make_codes(symbols, lengths, 19)) return false;
    memset(lengths, 0, sizeof lengths);
    int total = symbol_count + far_count;
    for (int i = 0; i < total;) {
        int v = take_symbol(s, symbols), repeat = 1, value = v;
        if (v < 0 || v > 18) return false;
        if (v >= 16) {
            int n = take_bits(s, v == 16 ? 2 : v == 17 ? 3 : 7);
            if (n < 0 || (v == 16 && i == 0)) return false;
            repeat = n + (v == 18 ? 11 : 3);
            value = v == 16 ? lengths[i - 1] : 0;
        }
        if (repeat > total - i) return false;
        while (repeat--) lengths[i++] = (uint8_t)value;
    }
    return make_codes(symbols, lengths, symbol_count) && make_codes(distances, lengths + symbol_count, far_count);
}

static bool inflate(Inflate *s) {
    /* Encabezado de zlib. */
    int method = take_bits(s, 8), flags = take_bits(s, 8);
    if (method < 0 || flags < 0 || (method & 15) != 8 || (method << 8 | flags) % 31 || flags & 32) return false;
    Codes *symbols = malloc(2 * sizeof *symbols), *distances = symbols + 1;
    if (!symbols) return false;
    bool ok = true, last = false;
    while (ok && !last) {
        int head = take_bits(s, 3);
        if (head < 0) {
            ok = false;
            break;
        }
        last = head & 1;
        if (head >> 1 == 0) {
            take_bits(s, s->bit_count & 7);
            int len = take_bits(s, 16), check = take_bits(s, 16);
            ok = len >= 0 && check >= 0 && (len ^ 0xFFFF) == check;
            for (; ok && len; len--) {
                int v = take_bits(s, 8);
                ok = v >= 0 && s->out_pos < s->out_len;
                if (ok) s->out[s->out_pos++] = (uint8_t)v;
            }
            continue;
        }
        if (head >> 1 == 1) {
            uint8_t lengths[288];
            for (int i = 0; i < 288; i++) lengths[i] = i < 144 ? 8 : i < 256 ? 9 : i < 280 ? 7 : 8;
            ok = make_codes(symbols, lengths, 288);
            memset(lengths, 5, 30);
            ok = ok && make_codes(distances, lengths, 30);
        } else {
            ok = head >> 1 == 2 && read_codes(s, symbols, distances);
        }
        ok = ok && inflate_block(s, symbols, distances);
    }
    free(symbols);
    return ok && s->out_pos == s->out_len;
}

/* ---- PNG ---- */

static uint32_t big32(const uint8_t *p) {
    return (uint32_t)p[0] << 24 | (uint32_t)p[1] << 16 | (uint32_t)p[2] << 8 | p[3];
}

typedef struct {
    int depth, type, channels;
    uint8_t palette[256][4];
    int palette_count;
    /* Color que se vuelve transparente en las imágenes sin opacidad. */
    int clear[3];
} Format;

/* Deshace el filtro de una línea. `up` es la anterior, o NULL en la primera. */
static bool unfilter(uint8_t *line, const uint8_t *up, size_t len, size_t step, int filter) {
    for (size_t i = 0; i < len; i++) {
        int left = i >= step ? line[i - step] : 0, above = up ? up[i] : 0, corner = up && i >= step ? up[i - step] : 0;
        int guess;
        switch (filter) {
            case 0: return true;
            case 1: guess = left; break;
            case 2: guess = above; break;
            case 3: guess = (left + above) / 2; break;
            case 4: {
                int p = left + above - corner, a = abs(p - left), b = abs(p - above), c = abs(p - corner);
                guess = a <= b && a <= c ? left : b <= c ? above : corner;
                break;
            }
            default: return false;
        }
        line[i] = (uint8_t)(line[i] + guess);
    }
    return filter <= 4;
}

/* Lee la muestra número `i` de una línea, sin cambiar su profundidad. */
static int sample(const uint8_t *line, size_t i, int depth) {
    if (depth == 8) return line[i];
    if (depth == 16) return line[i * 2] << 8 | line[i * 2 + 1];
    int per_byte = 8 / depth, shift = (per_byte - 1 - (int)(i % (size_t)per_byte)) * depth;
    return line[i / (size_t)per_byte] >> shift & ((1 << depth) - 1);
}

static bool pixel(const Format *f, const uint8_t *line, size_t x, uint8_t *out) {
    int v[4];
    for (int c = 0; c < f->channels; c++) v[c] = sample(line, x * (size_t)f->channels + (size_t)c, f->depth);
    if (f->type == 3) {
        if (v[0] >= f->palette_count) return false;
        memcpy(out, f->palette[v[0]], 4);
        return true;
    }
    bool color = f->type & 2;
    int alpha = 255;
    if (f->type & 4) alpha = f->depth == 16 ? v[f->channels - 1] >> 8 : v[f->channels - 1];
    else if (f->clear[0] == v[0] && (!color || (f->clear[1] == v[1] && f->clear[2] == v[2]))) alpha = 0;
    for (int c = 0; c < 3; c++) {
        int s = v[color ? c : 0];
        out[c] = (uint8_t)(f->depth == 16 ? s >> 8 : s * 255 / ((1 << f->depth) - 1));
    }
    out[3] = (uint8_t)alpha;
    return true;
}

static size_t line_bytes(const Format *f, size_t width) {
    return (width * (size_t)f->channels * (size_t)f->depth + 7) / 8;
}

/* Las imágenes entrelazadas vienen en siete pasadas, cada vez más finas. */
static const uint8_t passes[8][4] = {
    {0, 0, 8, 8}, {4, 0, 8, 8}, {0, 4, 4, 8}, {2, 0, 4, 4}, {0, 2, 2, 4}, {1, 0, 2, 2}, {0, 1, 1, 2}, {0, 0, 1, 1}};

/* Entrega NULL si salió bien, o qué tiene de malo el archivo. */
static const char *decode(const uint8_t *file, size_t len, Image *image) {
    static const uint8_t mark[8] = {0x89, 'P', 'N', 'G', '\r', '\n', 0x1A, '\n'};
    if (len < 8 || memcmp(file, mark, 8)) return "no es una imagen PNG";
    Format f = {.clear = {-1, -1, -1}};
    size_t width = 0, height = 0, packed_len = 0;
    bool interlaced = false, ended = false;
    uint8_t *packed = malloc(len), *raw = NULL;
    if (!packed) return "no queda memoria";
    const char *why = NULL;

    for (size_t at = 8; !why && !ended;) {
        if (len - at < 12) { why = "el archivo está cortado"; break; }
        size_t size = big32(file + at);
        const uint8_t *kind = file + at + 4, *data = file + at + 8;
        if (size > len - at - 12) { why = "el archivo está cortado"; break; }
        at += size + 12;
        if (!width && memcmp(kind, "IHDR", 4)) { why = "el archivo está dañado"; break; }
        if (!memcmp(kind, "IHDR", 4)) {
            static const uint8_t channels[7] = {1, 0, 3, 1, 2, 0, 4};
            if (size != 13 || width) { why = "el archivo está dañado"; break; }
            width = big32(data), height = big32(data + 4);
            f.depth = data[8], f.type = data[9];
            f.channels = f.type < 7 ? channels[f.type] : 0;
            bool simple = f.depth == 8 || (f.depth == 16 && f.type != 3);
            bool small = (f.depth == 1 || f.depth == 2 || f.depth == 4) && (f.type == 0 || f.type == 3);
            if (!f.channels || !(simple || small) || data[10] || data[11] || data[12] > 1) why = "el archivo está dañado";
            else if (!width || !height || width > 16384 || height > 16384) why = "mide más de 16384 puntos por lado";
            interlaced = data[12];
        } else if (!memcmp(kind, "PLTE", 4)) {
            if (size % 3 || size > 768) { why = "el archivo está dañado"; break; }
            f.palette_count = (int)(size / 3);
            for (size_t i = 0; i < size / 3; i++) {
                memcpy(f.palette[i], data + i * 3, 3);
                f.palette[i][3] = 255;
            }
        } else if (!memcmp(kind, "tRNS", 4)) {
            if (f.type == 3)
                for (size_t i = 0; i < size && i < 256; i++) f.palette[i][3] = data[i];
            else if (!(f.type & 4))
                for (size_t i = 0; i < 3 && i * 2 + 1 < size; i++) f.clear[i] = data[i * 2] << 8 | data[i * 2 + 1];
        } else if (!memcmp(kind, "IDAT", 4)) {
            memcpy(packed + packed_len, data, size);
            packed_len += size;
        } else if (!memcmp(kind, "IEND", 4)) {
            ended = true;
        }
    }

    size_t raw_len = 0;
    int first = interlaced ? 0 : 7, last = interlaced ? 6 : 7;
    for (int p = first; !why && p <= last; p++) {
        size_t w = (width + passes[p][2] - 1 - passes[p][0]) / passes[p][2];
        size_t h = (height + passes[p][3] - 1 - passes[p][1]) / passes[p][3];
        if (w && h) raw_len += h * (line_bytes(&f, w) + 1);
    }
    if (!why) {
        raw = malloc(raw_len);
        image->pixels = malloc(width * height * 4);
        if (!raw || !image->pixels) why = "no queda memoria";
    }
    Inflate s = {.in = packed, .in_len = packed_len, .out = raw, .out_len = raw_len};
    if (!why && !inflate(&s)) why = "el archivo está dañado";

    uint8_t *line = raw;
    for (int p = first; !why && p <= last; p++) {
        size_t w = (width + passes[p][2] - 1 - passes[p][0]) / passes[p][2];
        size_t h = (height + passes[p][3] - 1 - passes[p][1]) / passes[p][3];
        if (!w || !h) continue;
        size_t bytes = line_bytes(&f, w), step = (size_t)(f.channels * f.depth + 7) / 8;
        for (size_t y = 0; !why && y < h; y++, line += bytes + 1) {
            if (!unfilter(line + 1, y ? line - bytes : NULL, bytes, step, line[0])) why = "el archivo está dañado";
            size_t to = (y * passes[p][3] + passes[p][1]) * width + passes[p][0];
            for (size_t x = 0; !why && x < w; x++)
                if (!pixel(&f, line + 1, x, image->pixels + (to + x * passes[p][2]) * 4)) why = "el archivo está dañado";
        }
    }
    free(packed), free(raw);
    if (why) free(image->pixels), image->pixels = NULL;
    image->width = (int)width, image->height = (int)height;
    return why;
}

/* ---- Lo que usa Vampire ---- */

/* Entrega NULL si no se pudo; el motivo queda en `img_error`. */
Image *img_load(const char *path) {
    size_t len;
    uint8_t *file = asset_read(path, &len);
    if (!file) {
        snprintf(message, sizeof message, "no se pudo leer `%s`", path);
        return NULL;
    }
    Image *image = calloc(1, sizeof *image);
    const char *why = image ? decode(file, len, image) : "no queda memoria";
    free(file);
    if (!why) return image;
    snprintf(message, sizeof message, "no se pudo abrir `%s`: %s", path, why);
    free(image);
    return NULL;
}

const char *img_error(void) { return message; }
int64_t img_width(Image *image) { return image->width; }
int64_t img_height(Image *image) { return image->height; }
void *img_pixels(Image *image) { return image->pixels; }
void img_free(Image *image) { free(image->pixels), free(image); }
