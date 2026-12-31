/* Lector de imágenes PNG. Acepta todos los tipos de color, profundidades y el
 * entrelazado. Desconfía del archivo: ningún dato suyo se usa sin revisar que
 * quepa donde va. */
#include "asset.h"
#include "deflate.h"
#define STBI_ONLY_JPEG
#define STBI_ONLY_BMP
#define STBI_ONLY_TGA
#define STBI_ONLY_GIF
#define STBI_NO_STDIO
#define STB_IMAGE_STATIC
#define STB_IMAGE_IMPLEMENTATION
#include "third_party/stb_image.h"
#define SIMPLEWEBP_DISABLE_STDIO
#define SIMPLEWEBP_IMPLEMENTATION
#include "third_party/simplewebp.h"
#define STBI_WRITE_NO_STDIO
#define STB_IMAGE_WRITE_STATIC
#define STB_IMAGE_WRITE_IMPLEMENTATION
#include "third_party/stb_image_write.h"
#include "inflate.h"

typedef struct { int width, height; uint8_t *pixels; } Image;

static char message[512];

/* Los datos de un PNG llevan además el encabezado de zlib. */
static bool inflate_zlib(Inflate *s) {
    /* Encabezado de zlib. */
    int method = take_bits(s, 8), flags = take_bits(s, 8);
    if (method < 0 || flags < 0 || (method & 15) != 8 || (method << 8 | flags) % 31 || flags & 32) return false;
    return inflate(s);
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
    if (!why && !inflate_zlib(&s)) why = "el archivo está dañado";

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

/* ---- WebP ---- */

static const char *decode_webp(const uint8_t *file, size_t len, Image *image) {
    simplewebp *w = NULL;
    size_t width = 0, height = 0;
    if (simplewebp_load_from_memory((void *)file, len, NULL, &w) != SIMPLEWEBP_NO_ERROR) return "el archivo está dañado";
    simplewebp_get_dimensions(w, &width, &height);
    const char *why = NULL;
    if (!width || !height || width > 16384 || height > 16384) why = "mide más de 16384 puntos por lado";
    image->pixels = why ? NULL : malloc(width * height * 4);
    if (!why && !image->pixels) why = "no queda memoria";
    if (!why && simplewebp_decode(w, image->pixels, NULL) != SIMPLEWEBP_NO_ERROR) why = "el archivo está dañado";
    simplewebp_unload(w);
    if (why) free(image->pixels), image->pixels = NULL;
    image->width = (int)width, image->height = (int)height;
    return why;
}

/* ---- Lo que usa Vampire ---- */

static Image *open_image(const uint8_t *file, size_t len, const char *path) {
    Image *image = calloc(1, sizeof *image);
    const char *why = "no queda memoria";
    if (image && len > 4 && memcmp(file, "\x89PNG", 4) == 0) why = decode(file, len, image);
    else if (image && len > 12 && memcmp(file, "RIFF", 4) == 0 && memcmp(file + 8, "WEBP", 4) == 0) why = decode_webp(file, len, image);
    else if (image) {
        /* JPG, BMP, TGA o el primer cuadro de un GIF. */
        int width, height, channels;
        uint8_t *p = len <= INT32_MAX ? stbi_load_from_memory(file, (int)len, &width, &height, &channels, 4) : NULL;
        image->pixels = p, image->width = width, image->height = height;
        why = p ? NULL : "no es un PNG, JPG, WebP, BMP, TGA o GIF que se pueda usar";
    }
    if (!why) return image;
    snprintf(message, sizeof message, "no se pudo abrir `%s`: %s", path, why);
    free(image);
    return NULL;
}

/* Entrega NULL si no se pudo; el motivo queda en `img_error`. */
Image *img_load(const char *path) {
    size_t len;
    uint8_t *file = asset_read(path, &len);
    if (!file) {
        snprintf(message, sizeof message, "no se pudo leer `%s`", path);
        return NULL;
    }
    Image *image = open_image(file, len, path);
    free(file);
    return image;
}

/* Una imagen que está dentro de otro archivo. */
Image *img_read(const void *data, int64_t len) { return open_image(data, (size_t)len, "la imagen"); }
Image *img_bytes(const int64_t *bytes, int64_t len) {
    uint8_t *data = malloc((size_t)len + 1);
    for (int64_t i = 0; data && i < len; i++) data[i] = (uint8_t)bytes[i];
    Image *image = data ? open_image(data, (size_t)len, "la imagen") : NULL;
    free(data);
    return image;
}

const char *img_error(void) { return message; }
int64_t img_width(Image *image) { return image->width; }
int64_t img_height(Image *image) { return image->height; }
void *img_pixels(Image *image) { return image->pixels; }
void img_free(Image *image) { free(image->pixels), free(image); }

/* El color de un punto como 0xRRGGBBAA. */
int64_t img_at(Image *image, int64_t i) {
    if (i < 0 || i >= (int64_t)image->width * image->height) return 0;
    const uint8_t *p = image->pixels + i * 4;
    return (int64_t)p[0] << 24 | (int64_t)p[1] << 16 | (int64_t)p[2] << 8 | p[3];
}

/* ---- Guardar PNG ---- */

static uint32_t crc(const uint8_t *p, size_t len, uint32_t c) {
    for (size_t i = 0; i < len; i++) {
        c ^= p[i];
        for (int k = 0; k < 8; k++) c = c >> 1 ^ (c & 1 ? 0xEDB88320 : 0);
    }
    return c;
}

static void put_all(Out *o, const void *data, size_t len) {
    for (size_t i = 0; i < len; i++) put_byte(o, ((const uint8_t *)data)[i]);
}

static void chunk(Out *f, const char *kind, const uint8_t *data, size_t len) {
    uint8_t head[8] = {(uint8_t)(len >> 24), (uint8_t)(len >> 16), (uint8_t)(len >> 8), (uint8_t)len};
    memcpy(head + 4, kind, 4);
    uint32_t c = ~crc(data, len, crc(head + 4, 4, 0xFFFFFFFF));
    uint8_t end[4] = {(uint8_t)(c >> 24), (uint8_t)(c >> 16), (uint8_t)(c >> 8), (uint8_t)c};
    put_all(f, head, 8), put_all(f, data, len), put_all(f, end, 4);
}

static void put_jpg(void *out, void *data, int len) { put_all(out, data, (size_t)len); }

/* El último archivo armado en la memoria. */
static Out encoded;
int64_t img_encoded(int64_t i) { return i >= 0 && (size_t)i < encoded.len ? encoded.data[i] : 0; }

/* Con `quality` de 1 a 100 arma un JPG, y con 0 un PNG. Colores 0xRRGGBBAA.
 * Entrega cuántos bytes ocupa, o 0. */
int64_t img_encode(const int64_t *colors, int64_t count, int64_t width, int64_t height, int64_t quality) {
    free(encoded.data), encoded = (Out){0};
    if (width < 1 || height < 1 || count != width * height) return 0;
    if (quality > 0) {
        uint8_t *p = malloc((size_t)count * 3);
        if (!p) return 0;
        for (int64_t i = 0; i < count; i++)
            for (int c = 0; c < 3; c++) p[i * 3 + c] = (uint8_t)(colors[i] >> (24 - c * 8));
        stbi_write_jpg_to_func(put_jpg, &encoded, (int)width, (int)height, 3, p, (int)quality);
        free(p);
        return (int64_t)encoded.len;
    }
    size_t row = (size_t)width * 4 + 1, len = row * (size_t)height;
    uint8_t *raw = malloc(len);
    if (!raw) return 0;
    uint32_t a = 1, b = 0;
    for (int64_t y = 0; y < height; y++) {
        uint8_t *line = raw + (size_t)y * row;
        line[0] = 1; /* cada punto, como diferencia con el de su izquierda */
        for (int64_t x = 0; x < width * 4; x++) {
            uint8_t v = (uint8_t)(colors[y * width + x / 4] >> (24 - x % 4 * 8));
            uint8_t left = x < 4 ? 0 : (uint8_t)(colors[y * width + x / 4 - 1] >> (24 - x % 4 * 8));
            line[x + 1] = (uint8_t)(v - left);
        }
    }
    for (size_t i = 0; i < len; i++) a = (a + raw[i]) % 65521, b = (b + a) % 65521;
    Out o = {0};
    put_byte(&o, 0x78), put_byte(&o, 0x9C);
    Out packed = deflate(raw, (int64_t)len);
    for (size_t i = 0; i < packed.len; i++) put_byte(&o, packed.data[i]);
    uint32_t sum = b << 16 | a;
    for (int i = 0; i < 4; i++) put_byte(&o, (uint8_t)(sum >> (24 - i * 8)));
    free(raw), free(packed.data);
    uint8_t info[13] = {(uint8_t)(width >> 24), (uint8_t)(width >> 16), (uint8_t)(width >> 8), (uint8_t)width,
        (uint8_t)(height >> 24), (uint8_t)(height >> 16), (uint8_t)(height >> 8), (uint8_t)height, 8, 6};
    put_all(&encoded, "\x89PNG\r\n\x1a\n", 8);
    chunk(&encoded, "IHDR", info, 13), chunk(&encoded, "IDAT", o.data, o.len), chunk(&encoded, "IEND", info, 0);
    free(o.data);
    return (int64_t)encoded.len;
}

bool img_save(const char *path, const int64_t *colors, int64_t count, int64_t width, int64_t height, int64_t quality) {
    if (!img_encode(colors, count, width, height, quality)) return false;
#ifdef _WIN32
    static wchar_t wide[ASSET_PATH];
    FILE *f = MultiByteToWideChar(CP_UTF8, 0, path, -1, wide, ASSET_PATH) ? _wfopen(wide, L"wb") : NULL;
#else
    FILE *f = fopen(path, "wb");
#endif
    bool ok = f && fwrite(encoded.data, 1, encoded.len, f) == encoded.len;
    if (f && fclose(f)) ok = false;
    return ok;
}

/* ---- Imágenes con movimiento ---- */

typedef struct { int count, width, height; uint8_t *pixels; int *delays; } Film;

static void film_free(Film *f) {
    if (f) free(f->pixels), free(f->delays), free(f);
}

/* Los cuadros de un PNG animado, cada uno ya puesto sobre los anteriores. */
static Film *read_apng(const uint8_t *file, size_t len) {
    Film *f = calloc(1, sizeof *f);
    size_t at = 8, base = 0, head_len = 0;
    uint8_t *head = malloc(len + 64), *part = malloc(len + 64), *canvas = NULL, *before = NULL;
    uint8_t control[26] = {0};
    size_t part_len = 0;
    bool open = false, ok = f && head && part;
    while (ok && at + 12 <= len) {
        size_t size = big32(file + at);
        const uint8_t *kind = file + at + 4, *data = file + at + 8;
        if (size > len - at - 12) break;
        bool frame = !memcmp(kind, "fcTL", 4), end = !memcmp(kind, "IEND", 4);
        if ((frame || end) && open && part_len) {
            /* Arma un PNG suelto con este cuadro. */
            uint8_t *one = malloc(base + part_len + 64);
            Image image = {0};
            if (!one) break;
            memcpy(one, head, base);
            memcpy(one + 16, control + 4, 8); /* su propio ancho y alto */
            memcpy(one + base, part, part_len);
            memcpy(one + base + part_len, "\0\0\0\0IEND\xAE\x42\x60\x82", 12);
            const char *why = decode(one, base + part_len + 12, &image);
            free(one);
            uint32_t x = big32(control + 12), y = big32(control + 16);
            if (why || x + (uint64_t)image.width > (uint64_t)f->width || y + (uint64_t)image.height > (uint64_t)f->height) {
                free(image.pixels), ok = false;
                break;
            }
            size_t bytes = (size_t)f->width * f->height * 4;
            memcpy(before, canvas, bytes);
            for (int j = 0; j < image.height; j++)
                for (int i = 0; i < image.width; i++) {
                    uint8_t *d = canvas + ((y + j) * (size_t)f->width + x + i) * 4;
                    const uint8_t *s = image.pixels + (j * (size_t)image.width + i) * 4;
                    int a = s[3], b = d[3] * (255 - a) / 255, sum = a + b;
                    if (control[25] == 0) memcpy(d, s, 4);
                    else if (sum) for (int c = 0; c < 3; c++) d[c] = (uint8_t)((s[c] * a + d[c] * b) / sum);
                    if (control[25]) d[3] = (uint8_t)sum;
                }
            uint8_t *more = realloc(f->pixels, bytes * (size_t)(f->count + 1));
            int *times = realloc(f->delays, sizeof(int) * (size_t)(f->count + 1));
            if (more) f->pixels = more;
            if (times) f->delays = times;
            ok = more && times;
            if (ok) {
                memcpy(f->pixels + bytes * (size_t)f->count, canvas, bytes);
                int up = control[20] << 8 | control[21], down = control[22] << 8 | control[23];
                f->delays[f->count++] = up * 1000 / (down ? down : 100);
            }
            if (control[24] == 1)
                for (int j = 0; j < image.height; j++) memset(canvas + ((y + j) * (size_t)f->width + x) * 4, 0, (size_t)image.width * 4);
            if (control[24] == 2) memcpy(canvas, before, bytes);
            free(image.pixels);
            part_len = 0;
        }
        if (end) break;
        if (frame && size >= 26) memcpy(control, data, 26), open = true;
        else if (!memcmp(kind, "IDAT", 4) && open) memcpy(part + part_len, file + at, size + 12), part_len += size + 12;
        else if (!memcmp(kind, "fdAT", 4) && size > 4) {
            uint8_t *p = part + part_len;
            uint32_t n = (uint32_t)size - 4;
            p[0] = (uint8_t)(n >> 24), p[1] = (uint8_t)(n >> 16), p[2] = (uint8_t)(n >> 8), p[3] = (uint8_t)n;
            memcpy(p + 4, "IDAT", 4), memcpy(p + 8, data + 4, n), memset(p + 8 + n, 0, 4);
            part_len += n + 12;
        } else if (!memcmp(kind, "IHDR", 4) || !memcmp(kind, "PLTE", 4) || !memcmp(kind, "tRNS", 4)) {
            if (!base) memcpy(head, file, 8), base = 8;
            memcpy(head + base, file + at, size + 12), base += size + 12;
            if (!memcmp(kind, "IHDR", 4)) {
                f->width = (int)big32(data), f->height = (int)big32(data + 4);
                ok = f->width > 0 && f->height > 0 && f->width <= 8192 && f->height <= 8192;
                if (ok) canvas = calloc((size_t)f->width * f->height, 4), before = calloc((size_t)f->width * f->height, 4), ok = canvas && before;
            }
        }
        at += size + 12;
    }
    (void)head_len;
    free(head), free(part), free(canvas), free(before);
    if (ok && f->count) return f;
    film_free(f);
    return NULL;
}

/* Un GIF o PNG animado. `NULL` si no se pudo. */
Film *img_film(const char *path) {
    size_t len;
    uint8_t *file = asset_read(path, &len);
    if (!file) return snprintf(message, sizeof message, "no se pudo leer `%s`", path), NULL;
    Film *f = NULL;
    if (len > 8 && !memcmp(file, "\x89PNG", 4)) f = read_apng(file, len);
    else if (len <= INT32_MAX && len > 6) {
        int width, height, count, channels, *delays = NULL;
        uint8_t *p = stbi_load_gif_from_memory(file, (int)len, &delays, &width, &height, &count, &channels, 4);
        f = p ? calloc(1, sizeof *f) : NULL;
        if (f) *f = (Film){count, width, height, p, delays};
    }
    free(file);
    if (!f) snprintf(message, sizeof message, "`%s` no es un GIF o PNG con movimiento que se pueda usar", path);
    return f;
}
/* 0 cuántos cuadros, 1 ancho y 2 alto. */
int64_t img_film_info(Film *f, int64_t what) { return what == 0 ? f->count : what == 1 ? f->width : f->height; }
double img_film_delay(Film *f, int64_t i) { return i >= 0 && i < f->count && f->delays && f->delays[i] > 0 ? f->delays[i] / 1000.0 : 0.1; }
void *img_film_frame(Film *f, int64_t i) { return f->pixels + (size_t)f->width * f->height * 4 * (size_t)(i % f->count); }
void img_film_free(Film *f) { film_free(f); }
int64_t img_point(void *pixels, int64_t i) {
    const uint8_t *p = (const uint8_t *)pixels + i * 4;
    return (int64_t)p[0] << 24 | (int64_t)p[1] << 16 | (int64_t)p[2] << 8 | p[3];
}
