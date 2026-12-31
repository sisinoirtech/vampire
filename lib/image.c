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

/* ---- Lo que usa Vampire ---- */

static Image *open_image(const uint8_t *file, size_t len, const char *path) {
    Image *image = calloc(1, sizeof *image);
    const char *why = "no queda memoria";
    if (image && len > 4 && memcmp(file, "\x89PNG", 4) == 0) why = decode(file, len, image);
    else if (image) {
        /* JPG, BMP, TGA o el primer cuadro de un GIF. */
        int width, height, channels;
        uint8_t *p = len <= INT32_MAX ? stbi_load_from_memory(file, (int)len, &width, &height, &channels, 4) : NULL;
        image->pixels = p, image->width = width, image->height = height;
        why = p ? NULL : "no es un PNG, JPG, BMP, TGA o GIF que se pueda usar";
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

static bool chunk(FILE *f, const char *kind, const uint8_t *data, size_t len) {
    uint8_t head[8] = {(uint8_t)(len >> 24), (uint8_t)(len >> 16), (uint8_t)(len >> 8), (uint8_t)len};
    memcpy(head + 4, kind, 4);
    uint32_t c = ~crc(data, len, crc(head + 4, 4, 0xFFFFFFFF));
    uint8_t end[4] = {(uint8_t)(c >> 24), (uint8_t)(c >> 16), (uint8_t)(c >> 8), (uint8_t)c};
    return fwrite(head, 1, 8, f) == 8 && fwrite(data, 1, len, f) == len && fwrite(end, 1, 4, f) == 4;
}

/* `f` se abrió para escribir. Colores 0xRRGGBBAA. */
bool img_save(const char *path, const int64_t *colors, int64_t count, int64_t width, int64_t height) {
    if (width < 1 || height < 1 || count != width * height) return false;
    size_t row = (size_t)width * 4 + 1, len = row * (size_t)height;
    uint8_t *raw = malloc(len);
    if (!raw) return false;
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
#ifdef _WIN32
    static wchar_t wide[ASSET_PATH];
    FILE *f = MultiByteToWideChar(CP_UTF8, 0, path, -1, wide, ASSET_PATH) ? _wfopen(wide, L"wb") : NULL;
#else
    FILE *f = fopen(path, "wb");
#endif
    uint8_t info[13] = {(uint8_t)(width >> 24), (uint8_t)(width >> 16), (uint8_t)(width >> 8), (uint8_t)width,
        (uint8_t)(height >> 24), (uint8_t)(height >> 16), (uint8_t)(height >> 8), (uint8_t)height, 8, 6};
    bool ok = f && fwrite("\x89PNG\r\n\x1a\n", 1, 8, f) == 8 && chunk(f, "IHDR", info, 13) && chunk(f, "IDAT", o.data, o.len) && chunk(f, "IEND", info, 0);
    if (f && fclose(f)) ok = false;
    free(o.data);
    return ok;
}
