/* Dibujo en 3D y efectos, con OpenGL 2.1: funciona en casi cualquier equipo.
 *
 * Usa la misma conexión que el dibujante de SDL. La escena se pinta en una
 * imagen aparte, que después se dibuja en la ventana como cualquier otra; así se
 * puede mezclar con menús, letras y figuras. */
#include <math.h>
#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

#ifdef _WIN32
#define GLAPI __stdcall
#else
#define GLAPI
#endif

#define SDL_FUNCTIONS(F) \
    F(const char *, GetError, (void)) \
    F(void *, GL_GetProcAddress, (const char *)) \
    F(bool, FlushRenderer, (void *)) \
    F(const char *, GetRendererName, (void *)) \
    F(uint32_t, CreateProperties, (void)) \
    F(void, DestroyProperties, (uint32_t)) \
    F(bool, SetNumberProperty, (uint32_t, const char *, int64_t)) \
    F(int64_t, GetNumberProperty, (uint32_t, const char *, int64_t)) \
    F(uint32_t, GetTextureProperties, (void *)) \
    F(void *, CreateTextureWithProperties, (void *, uint32_t)) \
    F(void *, GetRenderTarget, (void *)) \
    F(bool, SetRenderTarget, (void *, void *))
#include "sdl.h"

typedef unsigned int U;
#define GL_FUNCTIONS(F) \
    F(void, Enable, (U)) F(void, Disable, (U)) F(void, Viewport, (int, int, int, int)) F(void, ClearColor, (float, float, float, float)) \
    F(void, Clear, (U)) F(void, DepthMask, (uint8_t)) F(void, DepthFunc, (U)) F(void, CullFace, (U)) F(void, FrontFace, (U)) \
    F(void, BlendFunc, (U, U)) F(void, BlendFuncSeparate, (U, U, U, U)) F(void, ColorMask, (uint8_t, uint8_t, uint8_t, uint8_t)) F(void, PolygonOffset, (float, float)) \
    F(void, PolygonMode, (U, U)) F(void, GetIntegerv, (U, int *)) F(U, GetError, (void)) F(void, LineWidth, (float)) \
    F(void, GenTextures, (int, U *)) F(void, DeleteTextures, (int, const U *)) F(void, BindTexture, (U, U)) F(void, TexParameteri, (U, U, int)) \
    F(void, TexImage2D, (U, int, int, int, int, int, U, U, const void *)) F(void, ActiveTexture, (U)) F(void, GenerateMipmap, (U)) \
    F(void, GenBuffers, (int, U *)) F(void, DeleteBuffers, (int, const U *)) F(void, BindBuffer, (U, U)) \
    F(void, BufferData, (U, ptrdiff_t, const void *, U)) F(void, DrawElements, (U, int, U, const void *)) F(void, DrawArrays, (U, int, int)) \
    F(void, EnableVertexAttribArray, (U)) F(void, DisableVertexAttribArray, (U)) F(void, VertexAttribPointer, (U, int, U, uint8_t, int, const void *)) \
    F(U, CreateShader, (U)) F(void, ShaderSource, (U, int, const char *const *, const int *)) F(void, CompileShader, (U)) \
    F(void, GetShaderiv, (U, U, int *)) F(void, GetShaderInfoLog, (U, int, int *, char *)) F(void, DeleteShader, (U)) \
    F(U, CreateProgram, (void)) F(void, AttachShader, (U, U)) F(void, BindAttribLocation, (U, U, const char *)) F(void, LinkProgram, (U)) \
    F(void, GetProgramiv, (U, U, int *)) F(void, GetProgramInfoLog, (U, int, int *, char *)) F(void, UseProgram, (U)) \
    F(int, GetUniformLocation, (U, const char *)) F(void, Uniform1i, (int, int)) F(void, Uniform1f, (int, float)) \
    F(void, Uniform2f, (int, float, float)) F(void, Uniform3f, (int, float, float, float)) F(void, Uniform4f, (int, float, float, float, float)) \
    F(void, Uniform4fv, (int, int, const float *)) F(void, UniformMatrix4fv, (int, int, uint8_t, const float *)) \
    F(void, GenFramebuffers, (int, U *)) F(void, BindFramebuffer, (U, U)) F(void, FramebufferTexture2D, (U, U, U, U, int)) \
    F(U, CheckFramebufferStatus, (U)) F(void, GenRenderbuffers, (int, U *)) F(void, BindRenderbuffer, (U, U)) \
    F(void, RenderbufferStorage, (U, U, int, int)) F(void, FramebufferRenderbuffer, (U, U, U, U)) \
    F(void, DeleteFramebuffers, (int, const U *)) F(void, DeleteRenderbuffers, (int, const U *)) \
    F(void, TexSubImage2D, (U, int, int, int, int, int, U, U, const void *)) F(void, CopyTexSubImage2D, (U, int, int, int, int, int, int, int)) \
    F(void, ReadPixels, (int, int, int, int, U, U, void *)) F(int, GetAttribLocation, (U, const char *)) F(void, PixelStorei, (U, int)) \
    F(void, GetActiveUniform, (U, U, int, int *, int *, U *, char *))
#define F(ret, name, params) ret (GLAPI *name) params;
static struct { GL_FUNCTIONS(F) } gl;
#undef F
/* Dibujar muchas copias de una vez. No todos los equipos pueden: si faltan, se
 * dibujan de a una. */
static void (GLAPI *draw_copies)(U, int, U, const void *, int);
static void (GLAPI *per_copy)(U, U);
/* Suavizar bordes con varias muestras por punto. Tampoco es obligatorio. */
static void (GLAPI *many_samples)(U, int, U, int, int);
static void (GLAPI *blit)(int, int, int, int, int, int, int, int, U, U);

enum {
    TEX2D = 0x0DE1, FRAMEBUFFER = 0x8D40, RENDERBUFFER = 0x8D41, COLOR0 = 0x8CE0, DEPTH_AT = 0x8D00, ARRAY = 0x8892, ELEMENTS = 0x8893,
    DEPTH = 0x0B71, CULL = 0x0B44, BLENDING = 0x0BE2, SCISSOR = 0x0C11, OFFSET = 0x8037, FLOATS = 0x1406, INDEX = 0x1405, BYTES = 0x1401, RGBA = 0x1908,
    TEX0 = 0x84C0, LINEAR_ = 0x2601, NEAREST_ = 0x2600, MIPMAPS = 0x2703, MIN = 0x2801, MAG = 0x2800, WRAP_S = 0x2802, WRAP_T = 0x2803,
    CLAMP_ = 0x812F, REPEAT = 0x2901, LIGHTS = 256, LIGHT_ROW = 24, TILES_X = 32, TILES_Y = 18, PER_TILE = 32,
    SHADOW = 2048, LAMP = 512, LAMP_ROWS = 4, BONES = 96, STRIDE = 12, SKIN = 8, COPY = 16, CUBE = 0x8513, CUBE_FACE = 0x8515, PROBES = 64, VIEWS = 32,
    BASIC = 29, FULL = 70, KINDS = 256, LOOKS = 128, KNOBS = 16
};

void *vw_renderer(void);
int64_t vw_adopt(void *texture);
void *vw_texture(int64_t id);
int vw_traits(int64_t id);
int64_t vw_generation(void);

/* Cada esquina: lugar, normal, dibujo y color. */
typedef struct { U vertices, order, skin; int count; float low[3], high[3]; bool used; } Mesh;
/* Lo que solo llevan los materiales con más cosas que color y aspereza. */
typedef struct {
    int64_t maps[4], mirror, extra[5];
    float bump, height, triplanar, coat[4], under[4], glass[3], grow, bounce[12];
    int layer, look, knobs, knob_at; /* los valores del código propio, en `given` */
    bool front, bounced;
} More;
typedef struct {
    float model[16], color[4], glow[3], rough, metal, cut, tile[2];
    int64_t image;
    int mesh, bones, kind, more; /* `kind`: qué programa usa; `more`: su lugar en `mores`, o -1 */
    float sway;
    int copies, copy_at; /* en `crowd`, si son muchas */
    bool unlit, see_through, two_sided, casts, receives, wires;
    float away, adds; /* cuánta luz suma a lo de atrás, o 0 */
} Item;
typedef struct { U program; int key, where[80], knobs[KNOBS]; U kinds[KNOBS]; } Program;
typedef struct {
    U color, frame, depth;
    U many, many_color, many_depth; /* con varias muestras por punto */
    U behind, behind_depth; /* una copia de lo ya pintado, para vidrios y agua */
    int width, height, samples;
    int64_t image;
    bool used, wide, seen;
    float now[16], before[16], eye[3], lens[2];
} View;
/* Código propio de un juego para los materiales. */
typedef struct { char *vertex, *surface, *names; } Look;

static bool ready;
static int64_t generation;
static char problem[2048];
static Mesh *meshes;
static int mesh_count, mesh_cap;
static Item *items;
static int item_count, item_cap;
static float *bones;
static int bone_count, bone_cap;
static View views[VIEWS];
static More *mores;
static int more_count, more_cap;
static float *given;
static int given_count, given_cap;
static Program sky, kinds[KINDS];
static int kind_count;
static Look looks[LOOKS];
static int look_count;
typedef struct { U cube, frame, depth; int size; } Probe;
static Probe probes[PROBES];
static int probe_count;
static float *crowd, *near_ones;
static int crowd_count, crowd_cap, near_cap;
static U copies_buffer;
static U square, shadow_map, shadow_frame, lamp_map, lamp_frame, light_data, light_tiles, white, bone_data;
static int bone_rows; /* cuántos esqueletos caben en `bone_data` */
static bool bones_new;

static struct {
    float view[16], projection[16], eye[3];
    float sun_way[3], sun_color[3], ambient[3], ground[3], fog[3], sky_top[3], sky_low[3];
    float fog_density, shadow_size, shadow_strength, exposure;
    float lights[LIGHTS][LIGHT_ROW];
    int light_count, cascades;
    int64_t cookies[2];
    float fog_top, time, lens[2], shadow_soft, air, clouds, stars, moon[3], cloud_color[3], spots[4][16];
    int64_t panorama, probe;
    bool sky, hollow;
} scene;

const char *r3_problem(void) { return problem; }

static bool fail(const char *what) { return snprintf(problem, sizeof problem, "%s", what), false; }

#include "render3d_shaders.h"

/* Una copia de `code` con `hook` cambiado por `with`. */
static char *hooked(const char *code, const char *hook, const char *with) {
    const char *at = with ? strstr(code, hook) : NULL;
    size_t len = strlen(code), h = strlen(hook), w = at ? strlen(with) : 0;
    char *out = malloc(len + w + 1);
    if (!out) return NULL;
    if (!at) return memcpy(out, code, len + 1), out;
    size_t first = (size_t)(at - code);
    memcpy(out, code, first), memcpy(out + first, with, w), memcpy(out + first + w, at + h, len - first - h + 1);
    return out;
}

/* En teléfonos y navegadores se habla OpenGL ES 3: las mismas palabras con otros
 * nombres. El código se escribe para OpenGL 2 y aquí se traduce. */
static bool es;
static const char *ES_BOTH = "#version 300 es\nprecision highp float; precision highp int; precision highp sampler2D; precision highp samplerCube; precision highp sampler2DShadow;\n"
    "#define texture2D texture\n#define textureCube texture\n#define shadow2D(s, p) vec4(texture(s, p))\n#define texture2DLod textureLod\n";
static const char *ES_VERTEX = "#define ES\n#define attribute in\n#define varying out\n";
static const char *ES_FRAGMENT = "#define varying in\n#define gl_FragColor frag_color_\nout vec4 frag_color_;\n";

static U build(const char *start, const char *vertex, const char *fragment) {
    U program = gl.CreateProgram(), parts[2];
    const char *code[2] = {vertex, fragment};
    int ok = 0;
    for (int i = 0; i < 2; i++) {
        parts[i] = gl.CreateShader(i ? 0x8B30 : 0x8B31);
        const char *first = start, *second = code[i];
        const size_t version = sizeof "#version 120\n" - 1;
        if (es) {
            if (!strncmp(first, "#version 120\n", version)) first += version;
            else if (!strncmp(second, "#version 120\n", version)) second += version;
        }
        const char *all[5] = {es ? ES_BOTH : "", es ? i ? ES_FRAGMENT : ES_VERTEX : "", first, second};
        gl.ShaderSource(parts[i], 4, all, NULL);
        gl.CompileShader(parts[i]);
        gl.GetShaderiv(parts[i], 0x8B81, &ok);
        if (!ok) return gl.GetShaderInfoLog(parts[i], sizeof problem, NULL, problem), 0;
        gl.AttachShader(program, parts[i]);
        gl.DeleteShader(parts[i]);
    }
    static const char *const names[10] = {"at", "normal", "uv", "color", "joints", "weights", "row0", "row1", "row2", "tint"};
    for (U i = 0; i < 10; i++) gl.BindAttribLocation(program, i, names[i]);
    gl.LinkProgram(program);
    gl.GetProgramiv(program, 0x8B82, &ok);
    if (!ok) return gl.GetProgramInfoLog(program, sizeof problem, NULL, problem), 0;
    return program;
}

/* Los nombres de lo que recibe cada programa, en el orden de `where`. Los primeros son
 * imágenes, y su número es el lugar donde se ponen. */
#define PLACES(F) \
    F(image) F(shadow_map) F(around_us) F(normal_map) F(surface_map) F(glow_map) F(height_map) F(mirror) F(behind) F(behind_depth) \
    F(lamp_shadow) F(light_data) F(light_tiles) F(cookie_a) F(cookie_b) F(extra) F(extra1) F(extra2) F(extra3) F(extra4) \
    F(model) F(view) F(projection) F(shadow) F(bones) F(skinned) F(tile) F(eye) F(sun_way) F(sun_color) F(ambient) F(ground) F(fog) F(glow) \
    F(fog_density) F(rough) F(metal) F(unlit) F(cut) F(shadow_strength) F(exposure) F(color) F(back) F(top) F(low) F(sway) F(time) F(has_probe) \
    F(fog_top) F(has_image) F(grow) F(raw) F(shadow_count) F(shadow_soft) F(light_any) F(layer) F(has_bounce) F(bounce) F(lens) F(screen) \
    F(has_maps) F(bump) F(height_amount) F(triplanar) F(coat) F(under) F(glass) F(moon) F(cloud_color) F(mode)
#define F(name) at_##name,
enum { PLACES(F) WHERE };
#undef F
#define F(name) #name,
static const char *const NAMES[WHERE] = {PLACES(F)};
#undef F
enum { BONE_UNIT = 16 };
enum { MANY = 1, DARK = 2, MAPS = 4, EXTRA = 8, CUSTOM = 16, LOOK = 5 }; /* desde el bit 5, el número del código propio */

static bool make(Program *p, const char *start, const char *vertex, const char *fragment) {
    p->program = build(start, vertex, fragment);
    if (!p->program) return false;
    for (int i = 0; i < WHERE; i++) p->where[i] = gl.GetUniformLocation(p->program, NAMES[i]);
    gl.UseProgram(p->program);
    for (int i = 0; i < at_model; i++) gl.Uniform1i(p->where[i], i <= at_extra ? i : 3 + i - at_extra1);
    if (es) gl.Uniform1i(gl.GetUniformLocation(p->program, "bone_data"), BONE_UNIT);
    return true;
}

/* Un valor propio de uno a cuatro números. Cuántos son lo dice el código. */
static void give(int where, U type, const float *q) {
    if (where < 0) return;
    switch (type) {
        case 0x1406: gl.Uniform1f(where, q[0]); break;
        case 0x8B50: gl.Uniform2f(where, q[0], q[1]); break;
        case 0x8B51: gl.Uniform3f(where, q[0], q[1], q[2]); break;
        case 0x8B52: gl.Uniform4f(where, q[0], q[1], q[2], q[3]); break;
        case 0x1404: case 0x8B56: gl.Uniform1i(where, (int)q[0]); break;
    }
}
/* Dónde va un valor de un programa, y de qué tipo es. Se recuerda: preguntarlo es
 * lento en un navegador. */
static int spot_of(U program, const char *name, U *type) {
    static struct { U program; char name[48]; int at; U type; int64_t when; } spots[512];
    static int count;
    for (int i = 0; i < count; i++)
        if (spots[i].program == program && spots[i].when == vw_generation() && !strcmp(spots[i].name, name)) return *type = spots[i].type, spots[i].at;
    *type = 0;
    int all = 0, at = gl.GetUniformLocation(program, name);
    gl.GetProgramiv(program, 0x8B86, &all);
    for (int i = 0; i < all; i++) {
        char found[96];
        int size, len;
        U kind;
        gl.GetActiveUniform(program, (U)i, sizeof found, &len, &size, &kind, found);
        if (!strcmp(found, name)) *type = kind;
    }
    if (count < 512 && strlen(name) < sizeof spots[0].name) {
        spots[count].program = program, spots[count].at = at, spots[count].type = *type, spots[count].when = vw_generation();
        strcpy(spots[count++].name, name);
    }
    return at;
}

/* El programa que hace falta, y si no existe, lo arma. */
static Program *kind_of(int key) {
    static int last;
    if (last < kind_count && kinds[last].key == key) return &kinds[last];
    for (int i = 0; i < kind_count; i++)
        if (kinds[i].key == key) return last = i, &kinds[i];
    if (kind_count == KINDS) return fail("hay demasiadas clases de materiales a la vez"), NULL;
    const Look *l = key & CUSTOM ? &looks[key >> LOOK] : NULL;
    char start[160];
    snprintf(start, sizeof start, "#version 120\n%s%s%s%s", key & MANY ? "#define MANY\n" : "", key & MAPS ? "#define MAPS\n" : "", key & EXTRA ? "#define EXTRA\n" : "", l ? "#define CUSTOM\n" : "");
    char *vertex = hooked(LIT_VERTEX, "HOOK_VERTEX", l ? *l->vertex ? l->vertex : "void move(inout vec3 p, inout vec3 n, inout vec2 at, inout vec4 dye, mat4 full) {}" : NULL);
    char *middle = hooked(key & DARK ? DARK_FRAGMENT : LIT_FRAGMENT, "HOOK_SURFACE", l ? *l->surface ? l->surface : "void surface(inout Surface s) {}" : NULL);
    size_t room = middle ? strlen(SURFACE) + strlen(middle) + 1 : 0;
    char *fragment = room ? malloc(room) : NULL;
    Program p = {.key = key};
    bool ok = vertex && fragment;
    if (ok) {
        strcpy(fragment, SURFACE), strcat(fragment, middle);
        ok = make(&p, start, vertex, fragment);
    } else fail("no queda memoria");
    free(vertex), free(middle), free(fragment);
    if (!ok) return NULL;
    const char *names = l ? l->names : "";
    for (int i = 0; i < KNOBS; i++) {
        char name[64];
        size_t n = strcspn(names, " ");
        p.knobs[i] = -1;
        if (n && n < sizeof name) memcpy(name, names, n), name[n] = 0, p.knobs[i] = spot_of(p.program, name, &p.kinds[i]);
        names += n;
        while (*names == ' ') names++;
    }
    kinds[kind_count] = p;
    return last = kind_count++, &kinds[last];
}

static void put_image(U unit, U kind, U texture) { gl.ActiveTexture(TEX0 + unit), gl.BindTexture(kind, texture); }

/* Deja todo como lo espera el dibujante de SDL. */
static void hand_back(void) {
    gl.BindFramebuffer(FRAMEBUFFER, 0);
    gl.UseProgram(0);
    for (U i = 0; i < 10; i++) gl.DisableVertexAttribArray(i);
    /* En su versión chica, SDL enciende estas dos solo al abrir. */
    if (es) gl.EnableVertexAttribArray(0), gl.EnableVertexAttribArray(1);
    gl.BindBuffer(ARRAY, 0), gl.BindBuffer(ELEMENTS, 0);
    if (es) put_image(BONE_UNIT, TEX2D, 0);
    for (U i = 15; i < 16; i--) put_image(i, i == 2 ? CUBE : TEX2D, 0);
    gl.Disable(DEPTH), gl.Disable(CULL), gl.Disable(OFFSET);
    gl.FrontFace(0x0901), gl.CullFace(0x0405), gl.DepthMask(1), gl.ColorMask(1, 1, 1, 1);
    /* SDL no vuelve a pedir el lugar donde dibuja si cree que no cambió. */
    void *r = vw_renderer(), *target = sdl.GetRenderTarget(r);
    sdl.FlushRenderer(r);
    static void *other;
    static int64_t made;
    if (!other || made != generation) {
        uint32_t set = sdl.CreateProperties();
        sdl.SetNumberProperty(set, "SDL.texture.create.format", 0x16762004);
        sdl.SetNumberProperty(set, "SDL.texture.create.access", 2);
        sdl.SetNumberProperty(set, "SDL.texture.create.width", 1);
        sdl.SetNumberProperty(set, "SDL.texture.create.height", 1);
        other = sdl.CreateTextureWithProperties(r, set), made = generation;
        sdl.DestroyProperties(set);
    }
    sdl.SetRenderTarget(r, other);
    sdl.SetRenderTarget(r, target);
}

enum { PLAIN = 0x8058, HALF = 0x881A, WHOLE = 0x8814, DISTANCE = 0x81A6 };
static U texture_as(int kind, int width, int height, const void *pixels) {
    U t;
    gl.GenTextures(1, &t);
    gl.BindTexture(TEX2D, t);
    gl.TexImage2D(TEX2D, 0, kind, width, height, 0, kind == DISTANCE ? 0x1902 : RGBA, kind == PLAIN ? BYTES : kind == DISTANCE ? INDEX : FLOATS, pixels);
    int soft = kind == DISTANCE || kind == WHOLE ? NEAREST_ : LINEAR_;
    gl.TexParameteri(TEX2D, MIN, soft), gl.TexParameteri(TEX2D, MAG, soft);
    gl.TexParameteri(TEX2D, WRAP_S, CLAMP_), gl.TexParameteri(TEX2D, WRAP_T, CLAMP_);
    return t;
}

static U new_texture(int width, int height, const void *pixels) { return texture_as(PLAIN, width, height, pixels); }

/* Una imagen que guarda distancias y contesta si algo queda en la sombra. */
static bool shadow_canvas(U *map, U *frame, int width, int height) {
    *map = texture_as(DISTANCE, width, height, NULL);
    gl.TexParameteri(TEX2D, MIN, LINEAR_), gl.TexParameteri(TEX2D, MAG, LINEAR_);
    gl.TexParameteri(TEX2D, 0x884C, 0x884E), gl.TexParameteri(TEX2D, 0x884D, 0x0203);
    /* Algunos equipos exigen un color aunque solo interese la profundidad. */
    U color = new_texture(width, height, NULL);
    gl.GenFramebuffers(1, frame), gl.BindFramebuffer(FRAMEBUFFER, *frame);
    gl.FramebufferTexture2D(FRAMEBUFFER, COLOR0, TEX2D, color, 0);
    gl.FramebufferTexture2D(FRAMEBUFFER, DEPTH_AT, TEX2D, *map, 0);
    return gl.CheckFramebufferStatus(FRAMEBUFFER) == 0x8CD5;
}

/* Prepara todo para la ventana actual. Lo creado para una anterior ya no sirve. */
static bool begin(void) {
    void *r = vw_renderer();
    if (!r) return fail("primero abre una ventana con `render3d.open`");
    if (ready && generation == vw_generation()) {
        sdl.FlushRenderer(r);
        /* SDL deja anotado el largo de fila de la última imagen que subió, como las letras. */
        gl.PixelStorei(0x0CF2, 0), gl.PixelStorei(0x0CF5, 4);
        return true;
    }
    if (!sdl_load()) return fail(message);
    const char *name = sdl.GetRendererName(r);
    es = name && !strcmp(name, "opengles2");
    if (!name || (!es && strcmp(name, "opengl") != 0)) return fail("la ventana no usa OpenGL; ábrela con `render3d.open`");
#define F(ret, id, params) \
    *(void **)&gl.id = sdl.GL_GetProcAddress("gl" #id); \
    if (!gl.id) *(void **)&gl.id = sdl.GL_GetProcAddress("gl" #id "EXT"); \
    if (!gl.id && strcmp(#id, "PolygonMode")) return fail("a este equipo le falta gl" #id "; actualiza el controlador de video");
    GL_FUNCTIONS(F)
#undef F
    static const char *const ends[] = {"", "ARB", "EXT"};
    char full[64];
    draw_copies = NULL, per_copy = NULL;
    for (int i = 0; i < 3; i++) {
        snprintf(full, sizeof full, "glDrawElementsInstanced%s", ends[i]);
        if (!draw_copies) *(void **)&draw_copies = sdl.GL_GetProcAddress(full);
        snprintf(full, sizeof full, "glVertexAttribDivisor%s", ends[i]);
        if (!per_copy) *(void **)&per_copy = sdl.GL_GetProcAddress(full);
        snprintf(full, sizeof full, "glRenderbufferStorageMultisample%s", ends[i]);
        if (!many_samples) *(void **)&many_samples = sdl.GL_GetProcAddress(full);
        snprintf(full, sizeof full, "glBlitFramebuffer%s", ends[i]);
        if (!blit) *(void **)&blit = sdl.GL_GetProcAddress(full);
    }
    sdl.FlushRenderer(r);
    generation = vw_generation(), ready = false, bone_data = 0, bone_rows = 0;
    mesh_count = item_count = bone_count = crowd_count = probe_count = kind_count = look_count = more_count = given_count = 0;
    memset(views, 0, sizeof views);
    size_t room = strlen(SURFACE) + strlen(SKY_FRAGMENT) + 32;
    char *all = malloc(room);
    if (!all) return fail("no queda memoria");
    snprintf(all, room, "#version 120\n%s%s", SURFACE, SKY_FRAGMENT);
    bool made = make(&sky, "", SKY_VERTEX, all);
    free(all);
    if (!made || !kind_of(0) || !kind_of(DARK)) return false;
    static const float corners[] = {-1, -1, 0, 3, -1, 0, -1, 3, 0};
    gl.GenBuffers(1, &square), gl.BindBuffer(ARRAY, square), gl.BufferData(ARRAY, sizeof corners, corners, 0x88E4);
    gl.GenBuffers(1, &copies_buffer);
    white = new_texture(1, 1, "\xFF\xFF\xFF\xFF");
    int before;
    gl.GetIntegerv(0x8CA6, &before);
    bool ok = shadow_canvas(&shadow_map, &shadow_frame, SHADOW * 2, SHADOW * 2) && shadow_canvas(&lamp_map, &lamp_frame, LAMP * 6, LAMP * LAMP_ROWS);
    gl.BindFramebuffer(FRAMEBUFFER, (U)before);
    light_data = texture_as(WHOLE, LIGHTS, 8, NULL), light_tiles = texture_as(WHOLE, TILES_X * PER_TILE / 4, TILES_Y, NULL);
    if (gl.GetError()) return fail("a este equipo le falta guardar decimales en imágenes; actualiza el controlador de video");
    ready = ok;
    return ok || fail("este equipo no puede dibujar sombras");
}

bool r3_start(void) {
    bool ok = begin();
    if (ok) hand_back();
    return ok;
}

/* ---- Mallas ---- */

/* `data` trae por esquina: x y z, normal, u v y color de 0 a 1. */
int64_t r3_mesh(int64_t old, const double *data, int64_t data_len, const int64_t *order, int64_t order_len, const double *skin, int64_t skin_len) {
    if (!begin()) return 0;
    int64_t count = data_len / STRIDE;
    for (int64_t i = 0; i < order_len; i++)
        if (order[i] < 0 || order[i] >= count) return fail("la malla usa una esquina que no existe"), 0;
    if (skin_len && skin_len != count * SKIN) return fail("cada esquina necesita cuatro huesos y cuatro pesos"), 0;
    int id = (int)(old & 0xFFFFFFFF) - 1;
    if (old && (old >> 32 != generation || id < 0 || id >= mesh_count)) return fail("esa malla ya no existe"), 0;
    if (!old) {
        if (mesh_count == mesh_cap) {
            int cap = mesh_cap ? mesh_cap * 2 : 64;
            Mesh *more = realloc(meshes, (size_t)cap * sizeof *more);
            if (!more) return fail("no queda memoria"), 0;
            meshes = more, mesh_cap = cap;
        }
        id = mesh_count++;
        meshes[id] = (Mesh){0};
        gl.GenBuffers(1, &meshes[id].vertices), gl.GenBuffers(1, &meshes[id].order);
    }
    Mesh *m = &meshes[id];
    float *v = malloc((size_t)data_len * 4 + 1), *s = malloc((size_t)skin_len * 4 + 1);
    uint32_t *o = malloc((size_t)order_len * 4 + 1);
    if (v && o && s) {
        for (int k = 0; k < 3; k++) m->low[k] = 1e30f, m->high[k] = -1e30f;
        for (int64_t i = 0; i < data_len; i++) {
            v[i] = (float)data[i];
            int k = (int)(i % STRIDE);
            if (k < 3) m->low[k] = fminf(m->low[k], v[i]), m->high[k] = fmaxf(m->high[k], v[i]);
        }
        for (int64_t i = 0; i < order_len; i++) o[i] = (uint32_t)order[i];
        for (int64_t i = 0; i < skin_len; i++) s[i] = (float)skin[i];
        U use = old ? 0x88E8 : 0x88E4;
        gl.BindBuffer(ARRAY, m->vertices), gl.BufferData(ARRAY, (ptrdiff_t)data_len * 4, v, use);
        gl.BindBuffer(ELEMENTS, m->order), gl.BufferData(ELEMENTS, (ptrdiff_t)order_len * 4, o, use);
        if (skin_len) {
            if (!m->skin) gl.GenBuffers(1, &m->skin);
            gl.BindBuffer(ARRAY, m->skin), gl.BufferData(ARRAY, (ptrdiff_t)skin_len * 4, s, use);
        }
        m->count = (int)order_len, m->used = true;
    }
    free(v), free(o), free(s);
    hand_back();
    return generation << 32 | (id + 1);
}

static Mesh *mesh_at(int64_t id) {
    int i = (int)(id & 0xFFFFFFFF) - 1;
    return ready && id >> 32 == generation && i >= 0 && i < mesh_count && meshes[i].used ? &meshes[i] : NULL;
}

void r3_free_mesh(int64_t id) {
    Mesh *m = mesh_at(id);
    if (!m || !begin()) return;
    gl.DeleteBuffers(1, &m->vertices), gl.DeleteBuffers(1, &m->order);
    if (m->skin) gl.DeleteBuffers(1, &m->skin);
    m->used = false;
    hand_back();
}

/* ---- Vistas ---- */

static bool make_view(View *v) {
    int before, color = v->wide ? HALF : PLAIN;
    gl.GetIntegerv(0x8CA6, &before);
    v->color = texture_as(color, v->width, v->height, NULL), v->depth = texture_as(DISTANCE, v->width, v->height, NULL);
    gl.GenFramebuffers(1, &v->frame), gl.BindFramebuffer(FRAMEBUFFER, v->frame);
    gl.FramebufferTexture2D(FRAMEBUFFER, COLOR0, TEX2D, v->color, 0);
    gl.FramebufferTexture2D(FRAMEBUFFER, DEPTH_AT, TEX2D, v->depth, 0);
    bool ok = gl.CheckFramebufferStatus(FRAMEBUFFER) == 0x8CD5;
    if (ok && v->samples > 1 && many_samples && blit) {
        int most = 0;
        gl.GetIntegerv(0x8D57, &most);
        if (v->samples > most) v->samples = most;
        gl.GenRenderbuffers(1, &v->many_color), gl.BindRenderbuffer(RENDERBUFFER, v->many_color), many_samples(RENDERBUFFER, v->samples, (U)color, v->width, v->height);
        gl.GenRenderbuffers(1, &v->many_depth), gl.BindRenderbuffer(RENDERBUFFER, v->many_depth), many_samples(RENDERBUFFER, v->samples, DISTANCE, v->width, v->height);
        gl.GenFramebuffers(1, &v->many), gl.BindFramebuffer(FRAMEBUFFER, v->many);
        gl.FramebufferRenderbuffer(FRAMEBUFFER, COLOR0, RENDERBUFFER, v->many_color), gl.FramebufferRenderbuffer(FRAMEBUFFER, DEPTH_AT, RENDERBUFFER, v->many_depth);
        /* Si no se puede, se dibuja como siempre. */
        if (gl.CheckFramebufferStatus(FRAMEBUFFER) != 0x8CD5) gl.DeleteFramebuffers(1, &v->many), v->many = 0;
    }
    while (gl.GetError()) {}
    gl.BindFramebuffer(FRAMEBUFFER, (U)before);
    return ok;
}

/* Una imagen de la ventana que en realidad es una pintura de OpenGL. */
static int64_t adopt(U texture, int width, int height, bool wide) {
    uint32_t set = sdl.CreateProperties();
    (void)wide; /* SDL solo la dibuja: le da lo mismo cuánto guarda cada punto */
    sdl.SetNumberProperty(set, "SDL.texture.create.format", 0x16762004);
    sdl.SetNumberProperty(set, "SDL.texture.create.width", width);
    sdl.SetNumberProperty(set, "SDL.texture.create.height", height);
    sdl.SetNumberProperty(set, es ? "SDL.texture.create.opengles2.texture" : "SDL.texture.create.opengl.texture", texture);
    void *t = sdl.CreateTextureWithProperties(vw_renderer(), set);
    sdl.DestroyProperties(set);
    if (!t) return snprintf(problem, sizeof problem, "%s", sdl.GetError()), 0;
    return vw_adopt(t);
}

/* Entrega el número de la vista, o 0. `wide` guarda más luz de la que muestra una
 * pantalla, y `samples` suaviza los bordes. */
int64_t r3_view(int64_t width, int64_t height, bool wide, int64_t samples) {
    if (width < 1 || height < 1 || width > 8192 || height > 8192) return fail("el tamaño de una vista va de 1 a 8192"), 0;
    if (!begin()) return 0;
    int i = 0;
    while (i < VIEWS && views[i].used) i++;
    if (i == VIEWS) return fail("hay demasiadas vistas; caben 32"), 0;
    View *v = &views[i];
    *v = (View){.width = (int)width, .height = (int)height, .wide = wide, .samples = (int)samples};
    bool ok = make_view(v);
    hand_back();
    v->image = ok ? adopt(v->color, v->width, v->height, wide) : 0;
    if (!ok) fail("este equipo no puede dibujar en una imagen");
    v->used = v->image != 0;
    return v->used ? generation << 32 | (i + 1) : 0;
}

static View *view_at(int64_t id) {
    int i = (int)(id & 0xFFFFFFFF) - 1;
    return ready && id >> 32 == generation && i >= 0 && i < VIEWS && views[i].used ? &views[i] : NULL;
}
/* Copia una vista a una pintura de otro: la pantalla de un visor. */
bool r3_copy_view(int64_t id, uint32_t texture, int width, int height) {
    static U to;
    View *v = view_at(id);
    int before;
    if (!v || !blit) return false;
    gl.GetIntegerv(0x8CA6, &before);
    if (!to) gl.GenFramebuffers(1, &to);
    gl.BindFramebuffer(0x8CA9, to), gl.FramebufferTexture2D(0x8CA9, COLOR0, TEX2D, texture, 0);
    gl.BindFramebuffer(0x8CA8, v->frame);
    gl.Disable(SCISSOR);
    /* Las vistas se guardan de arriba hacia abajo. */
    blit(0, 0, v->width, v->height, 0, height, width, 0, 0x4000, LINEAR_);
    gl.FramebufferTexture2D(0x8CA9, COLOR0, TEX2D, 0, 0);
    gl.BindFramebuffer(FRAMEBUFFER, (U)before);
    return !gl.GetError();
}
int64_t r3_view_image(int64_t id) { return view_at(id) ? view_at(id)->image : 0; }

/* La devuelve. La imagen de SDL queda, pero vacía. */
void r3_free_view(int64_t id) {
    View *v = view_at(id);
    if (!v || !begin()) return;
    gl.DeleteFramebuffers(1, &v->frame), gl.DeleteTextures(1, &v->depth);
    if (v->many) gl.DeleteFramebuffers(1, &v->many), gl.DeleteRenderbuffers(1, &v->many_color), gl.DeleteRenderbuffers(1, &v->many_depth);
    if (v->behind) gl.DeleteTextures(1, &v->behind), gl.DeleteTextures(1, &v->behind_depth);
    v->used = false;
    hand_back();
}

/* Código propio para los materiales. Entrega su número, o 0. */
int64_t r3_look(const char *vertex, const char *surface, const char *names) {
    if (!begin()) return 0;
    if (look_count == LOOKS) return fail("hay demasiados materiales con código propio; caben 128"), 0;
    Look l = {strdup(vertex), strdup(surface), strdup(names)};
    if (!l.vertex || !l.surface || !l.names) return fail("no queda memoria"), 0;
    looks[look_count] = l;
    bool ok = kind_of(CUSTOM | look_count << LOOK) != NULL;
    hand_back();
    return ok ? ++look_count : 0;
}

/* ---- La escena ---- */

/* Las matrices llegan por filas, y OpenGL las quiere por columnas. */
static void turn(float *to, const double *from) {
    for (int i = 0; i < 16; i++) to[i % 4 * 4 + i / 4] = (float)from[i];
}

void r3_camera(const double *v, int64_t n) {
    if (n != 37) return;
    turn(scene.view, v), turn(scene.projection, v + 16);
    /* La primera fila de una imagen es la de arriba. */
    for (int i = 0; i < 4; i++) scene.projection[i * 4 + 1] *= -1;
    for (int i = 0; i < 3; i++) scene.eye[i] = (float)v[32 + i];
    scene.lens[0] = (float)v[35], scene.lens[1] = (float)v[36];
    item_count = bone_count = crowd_count = more_count = given_count = 0;
    scene.light_count = 0, scene.cookies[0] = scene.cookies[1] = 0;
}

void r3_world(const double *v, int64_t n) {
    if (n != 41) return;
    float *to[8] = {scene.sun_way, scene.sun_color, scene.ambient, scene.ground, scene.fog, scene.sky_top, scene.sky_low};
    for (int k = 0; k < 7; k++)
        for (int i = 0; i < 3; i++) to[k][i] = (float)v[k * 3 + i];
    scene.fog_density = (float)v[21], scene.shadow_size = (float)v[22], scene.shadow_strength = (float)v[23], scene.exposure = (float)v[24], scene.sky = v[25] == 1, scene.hollow = v[25] == 2;
    scene.fog_top = (float)v[26], scene.time = (float)v[27], scene.panorama = (int64_t)v[28], scene.probe = (int64_t)v[29];
    scene.cascades = (int)v[30], scene.shadow_soft = (float)v[31], scene.air = (float)v[32], scene.clouds = (float)v[33], scene.stars = (float)v[34];
    for (int i = 0; i < 3; i++) scene.moon[i] = (float)v[35 + i], scene.cloud_color[i] = (float)v[38 + i];
}

/* `v`: lugar y alcance; color y fuerza; hacia dónde y su borde; la otra punta y su
 * grosor; sombra, dibujo, capas y alto del panel; su derecha y su ancho. */
void r3_light(const double *v, int64_t n) {
    if (n != LIGHT_ROW || scene.light_count >= LIGHTS) return;
    float *l = scene.lights[scene.light_count];
    for (int k = 0; k < LIGHT_ROW; k++) l[k] = (float)v[k];
    /* Las que tienen sombra ocupan una fila cada una; las que no caben, van sin ella. */
    int row = 0;
    for (int i = 0; i < scene.light_count; i++) row += scene.lights[i][16] >= 0;
    l[16] = v[16] > 0 && row < LAMP_ROWS ? (float)row : -1;
    int64_t image = (int64_t)v[17];
    l[17] = 0;
    for (int i = 0; i < 2 && image && !l[17]; i++)
        if (!scene.cookies[i] || scene.cookies[i] == image) scene.cookies[i] = image, l[17] = (float)(i + 1);
    scene.light_count++;
}

/* Hace lugar en una lista que crece. */
static bool grow_to(void **list, int *cap, int want, size_t each) {
    if (want <= *cap) return true;
    int more = *cap ? *cap : 64;
    while (more < want) more *= 2;
    void *p = realloc(*list, (size_t)more * each);
    if (!p) return false;
    *list = p, *cap = more;
    return true;
}

static int more_of(Item *it, const double *v, int64_t n) {
    int knobs = (int)(n - FULL) / 4;
    if (knobs > KNOBS) knobs = KNOBS;
    if (!grow_to((void **)&mores, &more_cap, more_count + 1, sizeof *mores) || !grow_to((void **)&given, &given_cap, given_count + knobs * 4, sizeof *given)) return -1;
    More *m = &mores[more_count];
    for (int i = 0; i < 4; i++) m->maps[i] = (int64_t)v[29 + i], m->coat[i] = (float)v[36 + i], m->under[i] = (float)v[40 + i];
    m->bump = (float)v[33], m->height = (float)v[34], m->triplanar = (float)v[35];
    for (int i = 0; i < 3; i++) m->glass[i] = (float)v[44 + i];
    m->mirror = (int64_t)v[47], m->grow = (float)v[48], m->layer = (int)v[49], m->front = v[50] != 0;
    int look = (int)v[51];
    m->look = look >= 1 && look <= look_count ? look : 0;
    for (int i = 0; i < 5; i++) m->extra[i] = (int64_t)v[52 + i];
    m->bounced = v[57] != 0;
    for (int i = 0; i < 12; i++) m->bounce[i] = (float)v[58 + i];
    m->knobs = knobs, m->knob_at = given_count;
    for (int i = 0; i < knobs * 4; i++) given[given_count++] = (float)v[FULL + i];
    if (m->maps[0] || m->maps[1] || m->maps[2] || m->maps[3] || m->triplanar > 0) it->kind |= MAPS;
    if (m->coat[0] > 0 || m->coat[2] > 0 || m->coat[3] > 0 || m->under[3] > 0 || m->glass[0] > 0 || m->mirror) it->kind |= EXTRA;
    if (m->look) it->kind |= CUSTOM | (m->look - 1) << LOOK;
    return more_count++;
}

/* `v`: matriz, color, brillo propio, aspereza, metal, corte, repetición y viento; y si
 * trae más, lo que lee `more_of`. */
void r3_draw(int64_t mesh, int64_t image, const double *v, int64_t n, const double *pose, int64_t pose_len, int64_t flags) {
    Mesh *m = mesh_at(mesh);
    if (!m || (n != BASIC && n < FULL)) return;
    if (item_count == item_cap) {
        int cap = item_cap ? item_cap * 2 : 256;
        Item *more = realloc(items, (size_t)cap * sizeof *more);
        if (!more) return;
        items = more, item_cap = cap;
    }
    Item *it = &items[item_count++];
    turn(it->model, v);
    for (int i = 0; i < 4; i++) it->color[i] = (float)v[16 + i];
    for (int i = 0; i < 3; i++) it->glow[i] = (float)v[20 + i];
    it->rough = (float)v[23], it->metal = (float)v[24], it->cut = (float)v[25], it->tile[0] = (float)v[26], it->tile[1] = (float)v[27], it->sway = (float)v[28], it->copies = 0;
    it->image = image, it->mesh = (int)(m - meshes), it->bones = -1, it->kind = 0;
    it->more = n >= FULL ? more_of(it, v, n) : -1;
    it->unlit = flags & 1, it->see_through = flags & 2, it->two_sided = flags & 4, it->casts = flags & 8, it->receives = flags & 16, it->wires = flags & 32;
    it->adds = (float)(flags >> 6) / 16;
    float d[3];
    for (int k = 0; k < 3; k++) d[k] = it->model[12 + k] - scene.eye[k];
    it->away = d[0] * d[0] + d[1] * d[1] + d[2] * d[2];
    if (pose_len && pose_len <= BONES * 12 && m->skin) {
        if (bone_count + BONES * 12 > bone_cap) {
            int cap = bone_cap ? bone_cap * 2 : BONES * 12 * 16;
            float *more = realloc(bones, (size_t)cap * sizeof *more);
            if (!more) return;
            bones = more, bone_cap = cap;
        }
        it->bones = bone_count, bones_new = true;
        for (int i = 0; i < BONES * 12; i++) bones[bone_count + i] = i < pose_len ? (float)pose[i] : 0;
        bone_count += BONES * 12;
    }
}

/* Muchas copias de una malla. `v` es como en `r3_draw`, y cada copia trae tres
 * filas de su matriz y un color. */
void r3_draw_many(int64_t mesh, int64_t image, const double *v, int64_t n, const double *all, int64_t len, int64_t flags) {
    int count = (int)(len / COPY), before = item_count;
    if (count < 1) return;
    if (crowd_count + count > crowd_cap) {
        int cap = crowd_cap ? crowd_cap : 256;
        while (cap < crowd_count + count) cap *= 2;
        float *more = realloc(crowd, (size_t)cap * COPY * sizeof *more);
        if (!more) return;
        crowd = more, crowd_cap = cap;
    }
    r3_draw(mesh, image, v, n, NULL, 0, flags);
    if (item_count == before) return;
    Item *it = &items[item_count - 1];
    it->copies = count, it->copy_at = crowd_count;
    if (draw_copies && per_copy) it->kind |= MANY;
    for (int i = 0; i < count * COPY; i++) crowd[crowd_count * COPY + i] = (float)all[i];
    crowd_count += count;
}

static void multiply(float *o, const float *a, const float *b) {
    float r[16];
    for (int c = 0; c < 4; c++)
        for (int k = 0; k < 4; k++) r[c * 4 + k] = a[k] * b[c * 4] + a[4 + k] * b[c * 4 + 1] + a[8 + k] * b[c * 4 + 2] + a[12 + k] * b[c * 4 + 3];
    memcpy(o, r, sizeof r);
}

static bool invert(float *o, const float *m) {
    double a[4][8] = {{0}};
    for (int r = 0; r < 4; r++) {
        for (int c = 0; c < 4; c++) a[r][c] = m[c * 4 + r];
        a[r][4 + r] = 1;
    }
    for (int i = 0; i < 4; i++) {
        int p = i;
        for (int r = i + 1; r < 4; r++) if (fabs(a[r][i]) > fabs(a[p][i])) p = r;
        if (fabs(a[p][i]) < 1e-12) return false;
        for (int c = 0; c < 8; c++) { double t = a[i][c]; a[i][c] = a[p][c], a[p][c] = t; }
        double k = a[i][i];
        for (int c = 0; c < 8; c++) a[i][c] /= k;
        for (int r = 0; r < 4; r++) {
            if (r == i) continue;
            double f = a[r][i];
            for (int c = 0; c < 8; c++) a[r][c] -= a[i][c] * f;
        }
    }
    for (int r = 0; r < 4; r++) for (int c = 0; c < 4; c++) o[c * 4 + r] = (float)a[r][4 + c];
    return true;
}

/* La matriz con que el sol ve la escena, y otra que da lugares de 0 a 1. */
static void sun_camera(float size, float *see, float *spot) {
    float z[3] = {scene.sun_way[0], scene.sun_way[1], scene.sun_way[2]}, up[3] = {0, 1, 0}, x[3], y[3];
    if (fabsf(z[1]) > 0.99f) up[1] = 0, up[2] = 1;
    x[0] = up[1] * z[2] - up[2] * z[1], x[1] = up[2] * z[0] - up[0] * z[2], x[2] = up[0] * z[1] - up[1] * z[0];
    float l = sqrtf(x[0] * x[0] + x[1] * x[1] + x[2] * x[2]);
    for (int i = 0; i < 3; i++) x[i] /= l;
    y[0] = z[1] * x[2] - z[2] * x[1], y[1] = z[2] * x[0] - z[0] * x[2], y[2] = z[0] * x[1] - z[1] * x[0];
    /* Sigue a la cámara de a pasos enteros, para que el borde no tiemble. */
    float step = 2 * size / SHADOW, c[3];
    float forward[3] = {-scene.view[2], -scene.view[6], -scene.view[10]};
    for (int i = 0; i < 3; i++) c[i] = scene.eye[i] + forward[i] * size * 0.7f;
    float cx = x[0] * c[0] + x[1] * c[1] + x[2] * c[2], cy = y[0] * c[0] + y[1] * c[1] + y[2] * c[2], cz = z[0] * c[0] + z[1] * c[1] + z[2] * c[2];
    cx = floorf(cx / step) * step, cy = floorf(cy / step) * step;
    float depth = scene.shadow_size * 4 + 60;
    float m[16] = {x[0] / size, y[0] / size, -z[0] / depth, 0, x[1] / size, y[1] / size, -z[1] / depth, 0, x[2] / size, y[2] / size, -z[2] / depth, 0,
        -cx / size, -cy / size, cz / depth, 1};
    memcpy(see, m, sizeof m);
    static const float half[16] = {0.5f, 0, 0, 0, 0, 0.5f, 0, 0, 0, 0, 0.5f, 0, 0.5f, 0.5f, 0.5f, 1};
    multiply(spot, half, m);
}

/* Lo que ve una lámpara hacia un lado, con `t` de abertura. */
static void lamp_camera(const float *l, const float *f, const float *up, float t, float *see) {
    float r[3] = {f[1] * up[2] - f[2] * up[1], f[2] * up[0] - f[0] * up[2], f[0] * up[1] - f[1] * up[0]}, k = sqrtf(r[0] * r[0] + r[1] * r[1] + r[2] * r[2]);
    for (int i = 0; i < 3; i++) r[i] /= k > 0 ? k : 1;
    float u[3] = {r[1] * f[2] - r[2] * f[1], r[2] * f[0] - r[0] * f[2], r[0] * f[1] - r[1] * f[0]}, n = 0.05f, e = fmaxf(l[3], 0.1f);
    float a[3] = {0};
    for (int i = 0; i < 3; i++) a[0] -= r[i] * l[i], a[1] -= u[i] * l[i], a[2] += f[i] * l[i];
    float look[16] = {r[0], u[0], -f[0], 0, r[1], u[1], -f[1], 0, r[2], u[2], -f[2], 0, a[0], a[1], a[2], 1};
    float lens[16] = {1 / t, 0, 0, 0, 0, 1 / t, 0, 0, 0, 0, -(e + n) / (e - n), -1, 0, 0, -2 * e * n / (e - n), 0};
    multiply(see, lens, look);
}

/* Reparte las luces por zonas de la pantalla: cada punto mira solo las que le llegan. */
static void share_lights(const float *see, bool cube) {
    /* Los costados de cada columna y de cada fila de zonas, vistos desde la cámara. */
    float edge_x[TILES_X + 1][2], edge_y[TILES_Y + 1][2];
    bool deep = scene.projection[11] < -0.5f && !cube; /* con perspectiva */
    for (int i = 0; i <= TILES_X; i++) {
        float t = ((float)i / TILES_X * 2 - 1) / scene.projection[0], l = sqrtf(1 + t * t);
        edge_x[i][0] = 1 / l, edge_x[i][1] = t / l;
    }
    for (int i = 0; i <= TILES_Y; i++) {
        float t = ((float)i / TILES_Y * 2 - 1) / scene.projection[5], l = sqrtf(1 + t * t);
        edge_y[i][0] = 1 / l, edge_y[i][1] = t / l;
    }
    static float rows[8][LIGHTS][4], tiles[TILES_Y][TILES_X][PER_TILE];
    for (int i = 0; i < scene.light_count; i++)
        for (int k = 0; k < LIGHT_ROW; k++) rows[k / 4][i][k % 4] = scene.lights[i][k];
    for (int y = 0; y < TILES_Y; y++)
        for (int x = 0; x < TILES_X; x++)
            for (int k = 0; k < PER_TILE; k++) tiles[y][x][k] = -1;
    for (int i = 0; i < scene.light_count; i++) {
        const float *l = scene.lights[i];
        float low[2] = {1, 1}, high[2] = {-1, -1};
        /* El recuadro de una caja que rodea la luz; si pasa por detrás de la cámara,
         * toda la pantalla. */
        for (int k = 0; k < 8; k++) {
            float p[3], c[4];
            for (int j = 0; j < 3; j++) {
                float a = fminf(l[j], l[12 + j]) - l[3], b = fmaxf(l[j], l[12 + j]) + l[3];
                p[j] = k >> j & 1 ? b : a;
            }
            for (int j = 0; j < 4; j++) c[j] = see[j] * p[0] + see[4 + j] * p[1] + see[8 + j] * p[2] + see[12 + j];
            if (c[3] < 0.05f) { low[0] = low[1] = -1, high[0] = high[1] = 1; break; }
            for (int j = 0; j < 2; j++) low[j] = fminf(low[j], c[j] / c[3]), high[j] = fmaxf(high[j], c[j] / c[3]);
        }
        if (low[0] > 1 || low[1] > 1 || high[0] < -1 || high[1] < -1) continue;
        int x0 = (int)fmaxf((low[0] + 1) / 2 * TILES_X, 0), x1 = (int)fminf((high[0] + 1) / 2 * TILES_X, TILES_X - 1);
        int y0 = (int)fmaxf((low[1] + 1) / 2 * TILES_Y, 0), y1 = (int)fminf((high[1] + 1) / 2 * TILES_Y, TILES_Y - 1);
        /* Con el recuadro solo, una luz redonda ocuparía zonas a las que no llega. */
        float c[3], r = l[3], flip = scene.projection[5] < 0 ? -1.0f : 1.0f;
        for (int j = 0; j < 3; j++) {
            c[j] = scene.view[12 + j];
            for (int k = 0; k < 3; k++) c[j] += scene.view[k * 4 + j] * (l[k] + l[12 + k]) / 2;
        }
        for (int k = 0; k < 3; k++) r = fmaxf(r, l[3] + fabsf(l[k] - l[12 + k]));
        for (int y = y0; y <= y1; y++)
            for (int x = x0; x <= x1; x++) {
                if (deep && (c[0] * edge_x[x][0] + c[2] * edge_x[x][1] < -r || c[0] * edge_x[x + 1][0] + c[2] * edge_x[x + 1][1] > r ||
                    (c[1] * edge_y[y][0] + c[2] * edge_y[y][1]) * flip < -r || (c[1] * edge_y[y + 1][0] + c[2] * edge_y[y + 1][1]) * flip > r)) continue;
                for (int k = 0; k < PER_TILE; k++)
                    if (tiles[y][x][k] < 0) { tiles[y][x][k] = (float)i; break; }
            }
    }
    gl.ActiveTexture(TEX0);
    gl.BindTexture(TEX2D, light_data), gl.TexSubImage2D(TEX2D, 0, 0, 0, LIGHTS, 8, RGBA, FLOATS, rows);
    gl.BindTexture(TEX2D, light_tiles), gl.TexSubImage2D(TEX2D, 0, 0, 0, TILES_X * PER_TILE / 4, TILES_Y, RGBA, FLOATS, tiles);
}

/* Si la malla cae fuera de lo que se ve. */
static bool outside(const Item *it, const float *see) {
    const Mesh *m = &meshes[it->mesh];
    /* El código propio puede mover las esquinas a cualquier lado. */
    if (it->bones >= 0 || it->copies || (it->kind & CUSTOM && *looks[it->kind >> LOOK].vertex)) return false;
    float all[16];
    multiply(all, see, it->model);
    int out[6] = {0};
    for (int i = 0; i < 8; i++) {
        float p[3] = {i & 1 ? m->high[0] : m->low[0], i & 2 ? m->high[1] : m->low[1], i & 4 ? m->high[2] : m->low[2]}, r[4];
        for (int k = 0; k < 4; k++) r[k] = all[k] * p[0] + all[4 + k] * p[1] + all[8 + k] * p[2] + all[12 + k];
        for (int k = 0; k < 3; k++) out[k * 2] += r[k] < -r[3], out[k * 2 + 1] += r[k] > r[3];
    }
    for (int k = 0; k < 6; k++) if (out[k] == 8) return true;
    return false;
}

static U image_of(int64_t id) {
    void *t = id ? vw_texture(id) : NULL;
    return t ? (U)sdl.GetNumberProperty(sdl.GetTextureProperties(t), es ? "SDL.texture.opengles2.texture" : "SDL.texture.opengl.texture", 0) : 0;
}
/* Repite el dibujo, y de lejos usa copias más chicas: sin ellas lo que está lejos
 * hierve de puntitos. De costado lee varias, si la tarjeta sabe. */
static void tiled(int64_t id) {
    static float most = -1;
    gl.TexParameteri(TEX2D, WRAP_S, REPEAT), gl.TexParameteri(TEX2D, WRAP_T, REPEAT);
    int k = vw_traits(id);
    if (k & 4) return;
    if (!(k & 2)) gl.GenerateMipmap(TEX2D);
    gl.TexParameteri(TEX2D, MIN, k & 1 ? MIPMAPS : 0x2702), gl.TexParameteri(TEX2D, MAG, k & 1 ? LINEAR_ : NEAREST_);
    if (most < 0) {
        int n = 0;
        gl.GetIntegerv(0x84FF, &n);
        /* Las que no saben dejan un error anotado. */
        while (gl.GetError()) n = 0;
        most = n > 8 ? 8 : (float)n;
    }
    if (most > 1) gl.TexParameteri(TEX2D, 0x84FE, (int)most);
}

static void draw_item(const Program *p, const Item *it, int *mesh) {
    const Mesh *m = &meshes[it->mesh];
    const int *w = p->where;
    gl.UniformMatrix4fv(w[at_model], 1, 0, it->model);
    gl.Uniform4fv(w[at_color], 1, it->color);
    gl.Uniform2f(w[at_tile], it->tile[0], it->tile[1]);
    gl.Uniform1f(w[at_cut], it->cut), gl.Uniform1f(w[at_sway], it->sway);
    const More *more = it->more >= 0 ? &mores[it->more] : NULL;
    gl.Uniform1f(w[at_grow], more ? more->grow : 0);
    gl.CullFace(more && more->front ? 0x0404 : 0x0405);
    if (more && more->look) {
        for (int i = 0; i < more->knobs; i++) give(p->knobs[i], p->kinds[i], given + more->knob_at + i * 4);
        for (U i = 0; i < 5; i++) {
            U t = image_of(more->extra[i]);
            if (!t) continue;
            put_image(i ? 2 + i : 15, TEX2D, t), tiled(more->extra[i]);
        }
    }
    if (!(p->key & DARK)) {
        gl.Uniform1f(w[at_layer], more ? (float)more->layer : 0);
        bool bounced = more && more->bounced;
        gl.Uniform1f(w[at_has_bounce], bounced);
        if (bounced)
            for (int i = 0; i < 4; i++) {
                char name[16];
                snprintf(name, sizeof name, "bounce[%d]", i);
                gl.Uniform3f(gl.GetUniformLocation(p->program, name), more->bounce[i * 3], more->bounce[i * 3 + 1], more->bounce[i * 3 + 2]);
            }
        if (p->key & MAPS) {
            float has[4];
            for (U i = 0; i < 4; i++) {
                U t = image_of(more->maps[i]);
                has[i] = t != 0;
                if (t) put_image(3 + i, TEX2D, t), tiled(more->maps[i]);
            }
            gl.Uniform4fv(w[at_has_maps], 1, has);
            gl.Uniform1f(w[at_bump], more->bump), gl.Uniform1f(w[at_height_amount], more->height), gl.Uniform1f(w[at_triplanar], more->triplanar);
        }
        if (p->key & EXTRA) {
            U t = image_of(more->mirror);
            if (t) put_image(7, TEX2D, t);
            gl.Uniform4fv(w[at_coat], 1, more->coat), gl.Uniform4fv(w[at_under], 1, more->under);
            gl.Uniform4f(w[at_glass], more->glass[0], more->glass[1], more->glass[2], t != 0);
        }
        gl.Uniform3f(w[at_glow], it->glow[0], it->glow[1], it->glow[2]);
        gl.Uniform1f(w[at_rough], it->rough), gl.Uniform1f(w[at_metal], it->metal), gl.Uniform1f(w[at_unlit], it->adds > 0 ? 1 + it->adds : it->unlit);
        gl.Uniform1f(w[at_shadow_strength], it->receives ? scene.shadow_strength : 0);
    }
    gl.Uniform1f(w[at_skinned], it->bones >= 0 ? (float)(it->bones / (BONES * 12) + 1) : 0);
    if (it->bones >= 0 && !es) gl.Uniform4fv(w[at_bones], BONES * 3, bones + it->bones);
    U image = image_of(it->image);
    put_image(0, TEX2D, image ? image : white);
    if (image) tiled(it->image);
    it->two_sided ? gl.Disable(CULL) : gl.Enable(CULL);
    if (*mesh != it->mesh) {
        *mesh = it->mesh;
        gl.BindBuffer(ARRAY, m->vertices), gl.BindBuffer(ELEMENTS, m->order);
        gl.VertexAttribPointer(0, 3, FLOATS, 0, STRIDE * 4, (void *)0);
        gl.VertexAttribPointer(1, 3, FLOATS, 0, STRIDE * 4, (void *)12);
        gl.VertexAttribPointer(2, 2, FLOATS, 0, STRIDE * 4, (void *)24);
        gl.VertexAttribPointer(3, 4, FLOATS, 0, STRIDE * 4, (void *)32);
        if (m->skin) {
            gl.BindBuffer(ARRAY, m->skin);
            gl.VertexAttribPointer(4, 4, FLOATS, 0, SKIN * 4, (void *)0);
            gl.VertexAttribPointer(5, 4, FLOATS, 0, SKIN * 4, (void *)16);
            gl.EnableVertexAttribArray(4), gl.EnableVertexAttribArray(5);
        } else {
            gl.DisableVertexAttribArray(4), gl.DisableVertexAttribArray(5);
        }
    }
    if (it->wires && gl.PolygonMode)(0x0408, 0x1B01);
    if (!it->copies) {
        gl.DrawElements(4, m->count, INDEX, NULL);
    } else if (p->key & MANY) {
        gl.BindBuffer(ARRAY, copies_buffer);
        gl.BufferData(ARRAY, (ptrdiff_t)it->copies * COPY * 4, near_ones, 0x88E0);
        for (U i = 0; i < 4; i++) gl.EnableVertexAttribArray(6 + i), gl.VertexAttribPointer(6 + i, 4, FLOATS, 0, COPY * 4, (void *)(uintptr_t)(i * 16)), per_copy(6 + i, 1);
        draw_copies(4, m->count, INDEX, NULL, it->copies);
        for (U i = 0; i < 4; i++) per_copy(6 + i, 0), gl.DisableVertexAttribArray(6 + i);
    } else {
        for (int i = 0; i < it->copies; i++) {
            const float *c = near_ones + i * COPY;
            float full[16] = {c[0], c[4], c[8], 0, c[1], c[5], c[9], 0, c[2], c[6], c[10], 0, c[3], c[7], c[11], 1};
            gl.UniformMatrix4fv(w[at_model], 1, 0, full);
            gl.Uniform4f(w[at_color], it->color[0] * c[12], it->color[1] * c[13], it->color[2] * c[14], it->color[3] * c[15]);
            gl.DrawElements(4, m->count, INDEX, NULL);
        }
    }
    if (it->wires && gl.PolygonMode)(0x0408, 0x1B02);
}

/* Deja en `near_ones` las copias que se alcanzan a ver, y entrega cuántas. */
static int visible_copies(const Item *it, const float *see) {
    const Mesh *m = &meshes[it->mesh];
    float middle[3], r = 0;
    for (int k = 0; k < 3; k++) middle[k] = (m->low[k] + m->high[k]) / 2, r += (m->high[k] - m->low[k]) * (m->high[k] - m->low[k]) / 4;
    r = sqrtf(r);
    if (it->copies > near_cap) {
        float *more = realloc(near_ones, (size_t)it->copies * COPY * sizeof *more);
        if (!more) return 0;
        near_ones = more, near_cap = it->copies;
    }
    /* Los seis planos de lo que se ve. */
    float planes[6][4];
    for (int i = 0; i < 6; i++) {
        for (int k = 0; k < 4; k++) planes[i][k] = see[k * 4 + 3] + (i & 1 ? -1.0f : 1.0f) * see[k * 4 + i / 2];
        float l = sqrtf(planes[i][0] * planes[i][0] + planes[i][1] * planes[i][1] + planes[i][2] * planes[i][2]);
        for (int k = 0; k < 4 && l > 0; k++) planes[i][k] /= l;
    }
    int n = 0;
    for (int i = 0; i < it->copies; i++) {
        const float *c = crowd + (it->copy_at + i) * COPY;
        float p[3], size = 0;
        for (int k = 0; k < 3; k++) p[k] = c[k * 4] * middle[0] + c[k * 4 + 1] * middle[1] + c[k * 4 + 2] * middle[2] + c[k * 4 + 3];
        for (int k = 0; k < 3; k++) size = fmaxf(size, c[k] * c[k] + c[4 + k] * c[4 + k] + c[8 + k] * c[8 + k]);
        size = sqrtf(size) * r;
        bool in = true;
        for (int k = 0; k < 6 && in; k++) in = planes[k][0] * p[0] + planes[k][1] * p[1] + planes[k][2] * p[2] + planes[k][3] > -size;
        if (in) memcpy(near_ones + n++ * COPY, c, COPY * sizeof *c);
    }
    return n;
}

static int by_order(const void *a, const void *b) {
    const Item *x = a, *y = b;
    if (x->see_through != y->see_through) return x->see_through ? 1 : -1;
    /* Lo transparente, de atrás hacia adelante; el resto, junto por malla. */
    if (x->see_through) return x->away < y->away ? 1 : x->away > y->away ? -1 : 0;
    if (x->kind != y->kind) return x->kind - y->kind;
    if (x->mesh != y->mesh) return x->mesh - y->mesh;
    return x->away < y->away ? -1 : x->away > y->away ? 1 : 0;
}

static const float STILL[16] = {1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1};

/* Lo que cambia de una pasada a otra. */
typedef struct {
    const float *view, *projection, *see;
    bool shadows, clear; /* si guarda sombras, y si pinta lo transparente */
    int width, height;
    float raw;
    View *canvas;
} Pass;

/* Todo lo que comparten los objetos de una pasada. */
static void prepare(const Program *p, const Pass *q) {
    const int *w = p->where;
    gl.UseProgram(p->program);
    gl.UniformMatrix4fv(w[at_view], 1, 0, q->view), gl.UniformMatrix4fv(w[at_projection], 1, 0, q->projection);
    gl.Uniform1f(w[at_time], scene.time), gl.Uniform3f(w[at_eye], scene.eye[0], scene.eye[1], scene.eye[2]);
    if (q->shadows) return;
    gl.UniformMatrix4fv(w[at_shadow], 4, 0, scene.spots[0]);
    gl.Uniform1f(w[at_shadow_count], (float)scene.cascades), gl.Uniform1f(w[at_shadow_soft], scene.shadow_soft);
    gl.Uniform3f(w[at_sun_way], scene.sun_way[0], scene.sun_way[1], scene.sun_way[2]), gl.Uniform3f(w[at_sun_color], scene.sun_color[0], scene.sun_color[1], scene.sun_color[2]);
    gl.Uniform3f(w[at_ambient], scene.ambient[0], scene.ambient[1], scene.ambient[2]), gl.Uniform3f(w[at_ground], scene.ground[0], scene.ground[1], scene.ground[2]);
    gl.Uniform3f(w[at_fog], scene.fog[0], scene.fog[1], scene.fog[2]), gl.Uniform1f(w[at_fog_density], scene.fog_density), gl.Uniform1f(w[at_exposure], scene.exposure);
    gl.Uniform1f(w[at_fog_top], scene.fog_top), gl.Uniform1f(w[at_light_any], scene.light_count > 0), gl.Uniform1f(w[at_has_probe], scene.probe > 0);
    gl.Uniform1f(w[at_raw], q->raw), gl.Uniform2f(w[at_lens], scene.lens[0], scene.lens[1]), gl.Uniform2f(w[at_screen], (float)q->width, (float)q->height);
}

/* Copia lo pintado hasta ahora, para que se vea a través del vidrio. */
static void keep_behind(View *v) {
    if (!v->behind) v->behind = texture_as(v->wide ? HALF : PLAIN, v->width, v->height, NULL), v->behind_depth = texture_as(DISTANCE, v->width, v->height, NULL);
    if (v->many) {
        gl.BindFramebuffer(0x8CA8, v->many), gl.BindFramebuffer(0x8CA9, v->frame);
        blit(0, 0, v->width, v->height, 0, 0, v->width, v->height, 0x4100, NEAREST_);
        gl.BindFramebuffer(FRAMEBUFFER, v->frame);
    }
    if (es) {
        /* Aquí no todo se puede copiar así: se pasa de un lienzo a otro. */
        static U to;
        if (!to) gl.GenFramebuffers(1, &to);
        gl.BindFramebuffer(0x8CA9, to), gl.FramebufferTexture2D(0x8CA9, COLOR0, TEX2D, v->behind, 0), gl.FramebufferTexture2D(0x8CA9, DEPTH_AT, TEX2D, v->behind_depth, 0);
        gl.BindFramebuffer(0x8CA8, v->frame);
        blit(0, 0, v->width, v->height, 0, 0, v->width, v->height, 0x4100, NEAREST_);
        gl.FramebufferTexture2D(0x8CA9, COLOR0, TEX2D, 0, 0), gl.FramebufferTexture2D(0x8CA9, DEPTH_AT, TEX2D, 0, 0), gl.BindFramebuffer(FRAMEBUFFER, v->frame);
        put_image(8, TEX2D, v->behind), put_image(9, TEX2D, v->behind_depth);
    } else put_image(8, TEX2D, v->behind), gl.CopyTexSubImage2D(TEX2D, 0, 0, 0, 0, 0, v->width, v->height), put_image(9, TEX2D, v->behind_depth), gl.CopyTexSubImage2D(TEX2D, 0, 0, 0, 0, 0, v->width, v->height);
    if (v->many) gl.BindFramebuffer(FRAMEBUFFER, v->many);
}

/* Dibuja la lista en orden, cambiando de programa cuando hace falta. */
/* Lleva los esqueletos a la tarjeta, cada uno en una fila. */
static void send_bones(void) {
    int rows = bone_count / (BONES * 12);
    gl.ActiveTexture(TEX0 + BONE_UNIT);
    if (rows > bone_rows) {
        if (bone_data) gl.DeleteTextures(1, &bone_data);
        for (bone_rows = bone_rows ? bone_rows : 16; bone_rows < rows;) bone_rows *= 2;
        bone_data = texture_as(WHOLE, BONES * 3, bone_rows, NULL);
    }
    gl.BindTexture(TEX2D, bone_data);
    if (bones_new && rows) gl.TexSubImage2D(TEX2D, 0, 0, 0, BONES * 3, rows, RGBA, FLOATS, bones);
    bones_new = false, gl.ActiveTexture(TEX0);
}

static int64_t pass(const Pass *q) {
    if (es) send_bones();
    int64_t seen = 0;
    int mesh = -1;
    bool blending = false, adding = false;
    const Program *now = NULL;
    static int ready_kinds[KINDS], turn_;
    turn_++;
    for (int i = 0; i < item_count; i++) {
        Item it = items[i];
        if (q->shadows && !it.casts) continue;
        if (it.copies ? !(it.copies = visible_copies(&it, q->see)) : outside(&it, q->see)) continue;
        if (!q->shadows && it.see_through && !blending) {
            blending = true;
            if (q->canvas) keep_behind(q->canvas);
            gl.Enable(BLENDING), gl.BlendFuncSeparate(0x0302, 0x0303, 1, 0x0303), gl.DepthMask(0);
        }
        if (blending && adding != (it.adds > 0)) {
            adding = !adding;
            gl.BlendFuncSeparate(0x0302, adding ? 1 : 0x0303, adding ? 0 : 1, adding ? 1 : 0x0303);
        }
        int key = q->shadows ? (it.kind & ~(MAPS | EXTRA)) | DARK : it.kind;
        if (!now || now->key != key) {
            const Program *want = kind_of(key);
            if (!want) continue;
            now = want;
            int n = (int)(now - kinds);
            if (ready_kinds[n] != turn_) ready_kinds[n] = turn_, prepare(now, q);
            else gl.UseProgram(now->program);
        }
        draw_item(now, &it, &mesh);
        seen += it.copies ? it.copies : 1;
    }
    return seen;
}

static bool ordered;

/* Guarda qué tapa la luz del sol y la de las lámparas. */
static void cast_shadows(void) {
    static const float ways[6][3] = {{1, 0, 0}, {-1, 0, 0}, {0, 1, 0}, {0, -1, 0}, {0, 0, 1}, {0, 0, -1}};
    static const float part[4][4] = {{1}, {0.3f, 1}, {0.14f, 0.4f, 1}, {0.07f, 0.2f, 0.48f, 1}};
    int count = scene.cascades < 1 ? 1 : scene.cascades > 4 ? 4 : scene.cascades;
    scene.cascades = count;
    float see[16];
    gl.Enable(OFFSET), gl.PolygonOffset(1.5f, 2);
    if (scene.shadow_strength > 0) {
        gl.BindFramebuffer(FRAMEBUFFER, shadow_frame), gl.Clear(0x4100);
        for (int i = 0; i < count; i++) {
            sun_camera(scene.shadow_size * part[count - 1][i], see, scene.spots[i]);
            gl.Viewport(i % 2 * SHADOW, i / 2 * SHADOW, SHADOW, SHADOW);
            pass(&(Pass){.view = STILL, .projection = see, .see = see, .shadows = true});
        }
    }
    bool clean = false;
    for (int i = 0; i < scene.light_count; i++) {
        const float *l = scene.lights[i];
        if (l[16] < 0) continue;
        if (!clean) clean = true, gl.BindFramebuffer(FRAMEBUFFER, lamp_frame), gl.Clear(0x4100);
        bool one = l[11] > -1 || l[23] > 0;
        float edge = l[23] > 0 ? 0.35f : l[11], t = one ? sqrtf(fmaxf(1 - edge * edge, 0.0001f)) / fmaxf(edge, 0.05f) * 1.02f : 1.02f;
        for (int k = 0; k < (one ? 1 : 6); k++) {
            const float *f = one ? l + 8 : ways[k], up[3] = {0, 1, 0}, side[3] = {0, 0, 1};
            lamp_camera(l, f, (one ? fabsf(f[1]) > 0.99f : k == 2 || k == 3) ? side : up, t, see);
            gl.Viewport(k * LAMP, (int)l[16] * LAMP, LAMP, LAMP);
            pass(&(Pass){.view = STILL, .projection = see, .see = see, .shadows = true});
        }
    }
    gl.Disable(OFFSET);
}

/* Pinta la escena en un lugar. Los cubos de reflejo no van dados vuelta. */
static int64_t paint(View *v, U frame, int width, int height, bool cube) {
    if (!ordered) qsort(items, (size_t)item_count, sizeof *items, by_order), ordered = true;
    float see[16], back[16], raw = cube ? 2 : v && v->wide;
    multiply(see, scene.projection, scene.view);
    gl.Disable(SCISSOR), gl.Disable(BLENDING), gl.Enable(DEPTH), gl.DepthFunc(0x0203), gl.DepthMask(1), gl.ColorMask(1, 1, 1, 1);
    gl.Enable(CULL), gl.CullFace(0x0405), gl.FrontFace(0x0901);
    for (U i = 0; i < 4; i++) gl.EnableVertexAttribArray(i);
    gl.ActiveTexture(TEX0);
    cast_shadows();
    gl.CullFace(0x0405);
    if (scene.light_count) share_lights(see, cube);
    /* Un espejo ya viene dado vuelta: su matriz tiene el giro al revés. */
    float *a = scene.view, turned_ = a[0] * (a[5] * a[10] - a[6] * a[9]) - a[4] * (a[1] * a[10] - a[2] * a[9]) + a[8] * (a[1] * a[6] - a[2] * a[5]);
    gl.FrontFace(cube != (turned_ < 0) ? 0x0901 : 0x0900);
    gl.BindFramebuffer(FRAMEBUFFER, frame), gl.Viewport(0, 0, width, height);
    const float *f = scene.fog;
    scene.hollow ? gl.ClearColor(0, 0, 0, 0) : raw == 1 ? gl.ClearColor(f[0] * f[0], f[1] * f[1], f[2] * f[2], 1) : gl.ClearColor(f[0], f[1], f[2], 1);
    gl.Clear(0x4100), gl.ColorMask(1, 1, 1, scene.hollow);
    if (scene.sky && invert(back, see)) {
        const int *w = sky.where;
        gl.UseProgram(sky.program), gl.DepthMask(0), gl.Disable(CULL);
        gl.BindBuffer(ARRAY, square), gl.VertexAttribPointer(0, 3, FLOATS, 0, 12, NULL);
        for (U i = 1; i < 4; i++) gl.DisableVertexAttribArray(i);
        U image = image_of(scene.panorama);
        put_image(0, TEX2D, image ? image : white), gl.Uniform1f(w[at_has_image], image != 0);
        gl.UniformMatrix4fv(w[at_back], 1, 0, back), gl.Uniform1f(w[at_time], scene.time);
        gl.Uniform3f(w[at_top], scene.sky_top[0], scene.sky_top[1], scene.sky_top[2]), gl.Uniform3f(w[at_low], scene.sky_low[0], scene.sky_low[1], scene.sky_low[2]);
        gl.Uniform3f(w[at_sun_way], scene.sun_way[0], scene.sun_way[1], scene.sun_way[2]), gl.Uniform3f(w[at_sun_color], scene.sun_color[0], scene.sun_color[1], scene.sun_color[2]);
        gl.Uniform3f(w[at_moon], scene.moon[0], scene.moon[1], scene.moon[2]), gl.Uniform3f(w[at_cloud_color], scene.cloud_color[0], scene.cloud_color[1], scene.cloud_color[2]);
        gl.Uniform4f(w[at_mode], scene.air, scene.clouds, scene.stars, raw == 1);
        gl.DrawArrays(4, 0, 3);
        for (U i = 1; i < 4; i++) gl.EnableVertexAttribArray(i);
        gl.DepthMask(1), gl.Enable(CULL);
    }
    put_image(1, TEX2D, shadow_map), put_image(2, CUBE, scene.probe > 0 && scene.probe <= probe_count ? probes[scene.probe - 1].cube : 0);
    put_image(8, TEX2D, white), put_image(9, TEX2D, white), put_image(10, TEX2D, lamp_map), put_image(11, TEX2D, light_data), put_image(12, TEX2D, light_tiles);
    for (U i = 0; i < 2; i++) {
        U t = image_of(scene.cookies[i]);
        put_image(13 + i, TEX2D, t ? t : white);
    }
    gl.ActiveTexture(TEX0);
    return pass(&(Pass){.view = scene.view, .projection = scene.projection, .see = see, .width = width, .height = height, .raw = raw, .canvas = v});
}

/* Pinta todo lo pedido desde `r3_camera`. Entrega cuántas mallas se vieron. */
int64_t r3_render(int64_t id) {
    View *v = view_at(id);
    if (!v || !begin()) return -1;
    ordered = false;
    memcpy(v->before, v->now, sizeof v->now);
    multiply(v->now, scene.projection, scene.view);
    if (!v->seen) memcpy(v->before, v->now, sizeof v->now), v->seen = true;
    memcpy(v->eye, scene.eye, sizeof v->eye), memcpy(v->lens, scene.lens, sizeof v->lens);
    int64_t seen = paint(v, v->many ? v->many : v->frame, v->width, v->height, false);
    if (v->many) {
        gl.ColorMask(1, 1, 1, 1), gl.DepthMask(1);
        gl.BindFramebuffer(0x8CA8, v->many), gl.BindFramebuffer(0x8CA9, v->frame);
        blit(0, 0, v->width, v->height, 0, 0, v->width, v->height, 0x4100, NEAREST_);
    }
    hand_back();
    return seen;
}

/* Un cubo que guarda lo que se ve alrededor de un lugar. */
int64_t r3_probe(int64_t size) {
    if (!begin()) return 0;
    if (probe_count == PROBES || size < 8 || size > 2048) return fail("hay demasiados reflejos, o su tamaño no va de 8 a 2048"), 0;
    Probe *p = &probes[probe_count];
    *p = (Probe){.size = (int)size};
    gl.GenTextures(1, &p->cube), gl.BindTexture(CUBE, p->cube);
    for (U i = 0; i < 6; i++) gl.TexImage2D(CUBE_FACE + i, 0, HALF, p->size, p->size, 0, RGBA, FLOATS, NULL);
    gl.TexParameteri(CUBE, MIN, MIPMAPS), gl.TexParameteri(CUBE, MAG, LINEAR_);
    gl.TexParameteri(CUBE, WRAP_S, CLAMP_), gl.TexParameteri(CUBE, WRAP_T, CLAMP_), gl.TexParameteri(CUBE, 0x8072, CLAMP_);
    gl.GenRenderbuffers(1, &p->depth), gl.BindRenderbuffer(RENDERBUFFER, p->depth);
    gl.RenderbufferStorage(RENDERBUFFER, 0x81A6, p->size, p->size);
    gl.GenFramebuffers(1, &p->frame), gl.BindFramebuffer(FRAMEBUFFER, p->frame);
    gl.FramebufferRenderbuffer(FRAMEBUFFER, DEPTH_AT, RENDERBUFFER, p->depth);
    gl.FramebufferTexture2D(FRAMEBUFFER, COLOR0, CUBE_FACE, p->cube, 0);
    bool ok = gl.CheckFramebufferStatus(FRAMEBUFFER) == 0x8CD5;
    hand_back();
    return ok ? ++probe_count : (fail("este equipo no puede guardar reflejos"), 0);
}
/* Pinta una de las seis caras con la cámara actual. */
void r3_face(int64_t id, int64_t face) {
    if (id < 1 || id > probe_count || face < 0 || face > 5 || !begin()) return;
    Probe *p = &probes[id - 1];
    for (int i = 0; i < 4; i++) scene.projection[i * 4 + 1] *= -1;
    scene.probe = 0;
    gl.BindFramebuffer(FRAMEBUFFER, p->frame);
    gl.FramebufferTexture2D(FRAMEBUFFER, COLOR0, CUBE_FACE + (U)face, p->cube, 0);
    ordered = false;
    paint(NULL, p->frame, p->size, p->size, true);
    if (face == 5) gl.BindTexture(CUBE, p->cube), gl.GenerateMipmap(CUBE), gl.BindTexture(CUBE, 0);
    hand_back();
}

/* Cuánta luz llega a ese lugar desde cada lado: tres colores por cada uno de cuatro
 * números, que suman la luz para cualquier dirección. */
static double around[12];
bool r3_gather(int64_t id) {
    if (id < 1 || id > probe_count || !begin()) return false;
    Probe *p = &probes[id - 1];
    size_t count = (size_t)p->size * (size_t)p->size;
    float *pixels = malloc(count * 16);
    if (!pixels) return false;
    /* Hacia dónde mira cada cara, y para dónde crecen sus columnas y filas. */
    static const float f[6][9] = {{1, 0, 0, 0, 0, -1, 0, -1, 0}, {-1, 0, 0, 0, 0, 1, 0, -1, 0}, {0, 1, 0, 1, 0, 0, 0, 0, 1}, {0, -1, 0, 1, 0, 0, 0, 0, -1}, {0, 0, 1, 1, 0, 0, 0, -1, 0}, {0, 0, -1, -1, 0, 0, 0, -1, 0}};
    double sum[12] = {0}, all = 0;
    gl.BindFramebuffer(FRAMEBUFFER, p->frame);
    for (int k = 0; k < 6; k++) {
        gl.FramebufferTexture2D(FRAMEBUFFER, COLOR0, CUBE_FACE + (U)k, p->cube, 0);
        gl.ReadPixels(0, 0, p->size, p->size, RGBA, FLOATS, pixels);
        for (int y = 0; y < p->size; y++)
            for (int x = 0; x < p->size; x++) {
                double a = (x + 0.5) / p->size * 2 - 1, b = (y + 0.5) / p->size * 2 - 1, l = sqrt(1 + a * a + b * b), solid = 1 / (l * l * l), d[4] = {1};
                for (int i = 0; i < 3; i++) d[1 + i] = (f[k][i] + a * f[k][3 + i] + b * f[k][6 + i]) / l;
                const float *c = pixels + ((size_t)y * (size_t)p->size + (size_t)x) * 4;
                for (int i = 0; i < 12; i++) sum[i] += (double)c[i % 3] * c[i % 3] * d[i / 3] * solid;
                all += solid;
            }
    }
    free(pixels), hand_back();
    for (int i = 0; i < 12; i++) around[i] = sum[i] / all * (i < 3 ? 1 : 2);
    return true;
}
double r3_gathered(int64_t i) { return i >= 0 && i < 12 ? around[i] : 0; }

/* ---- Efectos ---- */

static U effects[256];
static int effect_count;
static int64_t effect_generation;

static const char *EFFECT_VERTEX = "#version 120\nattribute vec3 at; varying vec2 uv; void main() { uv = at.xy * 0.5 + 0.5; gl_Position = vec4(at.xy, 0.0, 1.0); }\n";

int64_t r3_effect(const char *code) {
    if (!begin()) return 0;
    if (effect_generation != generation) effect_count = 0, effect_generation = generation;
    if (effect_count == 256) return fail("hay demasiados efectos; caben 256"), 0;
    U program = build("", EFFECT_VERTEX, code);
    hand_back();
    if (!program) return 0;
    effects[effect_count] = program;
    return generation << 32 | ++effect_count;
}

/* Los valores de un efecto: `names` trae sus nombres separados por espacios, y `values`
 * cuatro números por cada uno. */
static void give_all(U p, const char *names, const double *values, int64_t count) {
    char name[64];
    for (int64_t k = 0; k * 4 + 3 < count; k++) {
        size_t n = strcspn(names, " ");
        if (n && n < sizeof name) {
            memcpy(name, names, n), name[n] = 0;
            float q[4];
            for (int i = 0; i < 4; i++) q[i] = (float)values[k * 4 + i];
            U type;
            int where = spot_of(p, name, &type);
            give(where, type, q);
        }
        names += n;
        while (*names == ' ') names++;
    }
}

/* Pinta en la vista `to` la imagen `from` pasada por el efecto. `scene_id` es la vista de
 * donde salen la distancia de cada punto y la cámara, o 0. */
bool r3_apply(int64_t id, int64_t from, int64_t second, int64_t to, const char *names, const double *values, int64_t count, int64_t scene_id) {
    View *v = view_at(to), *s = view_at(scene_id);
    int i = (int)(id & 0xFFFFFFFF) - 1;
    if (!v || id >> 32 != generation || i < 0 || i >= effect_count || !begin()) return fail("ese efecto o esa vista ya no existe");
    U image = image_of(from), other = image_of(second), p = effects[i];
    gl.Disable(SCISSOR), gl.Disable(BLENDING), gl.Disable(DEPTH), gl.Disable(CULL);
    gl.BindFramebuffer(FRAMEBUFFER, v->frame), gl.Viewport(0, 0, v->width, v->height);
    gl.UseProgram(p);
    put_image(3, TEX2D, shadow_map), put_image(2, TEX2D, s ? s->depth : white), put_image(1, TEX2D, other ? other : white), put_image(0, TEX2D, image ? image : white);
#define U_(name) gl.GetUniformLocation(p, name)
    gl.Uniform1i(U_("image"), 0), gl.Uniform1i(U_("other"), 1), gl.Uniform1i(U_("depth"), 2), gl.Uniform1i(U_("shadow_map"), 3);
    gl.Uniform2f(U_("size"), (float)v->width, (float)v->height), gl.Uniform1f(U_("time"), scene.time);
    if (s) {
        float back[16];
        if (invert(back, s->now)) gl.UniformMatrix4fv(U_("back"), 1, 0, back);
        gl.UniformMatrix4fv(U_("now"), 1, 0, s->now), gl.UniformMatrix4fv(U_("before"), 1, 0, s->before), gl.UniformMatrix4fv(U_("shadow"), 4, 0, scene.spots[0]);
        gl.Uniform1f(U_("shadow_count"), scene.shadow_strength > 0 ? (float)scene.cascades : 0), gl.Uniform2f(U_("lens"), s->lens[0], s->lens[1]);
        gl.Uniform3f(U_("eye"), s->eye[0], s->eye[1], s->eye[2]), gl.Uniform3f(U_("sun_way"), scene.sun_way[0], scene.sun_way[1], scene.sun_way[2]);
        gl.Uniform3f(U_("sun_color"), scene.sun_color[0], scene.sun_color[1], scene.sun_color[2]);
    }
    give_all(p, names, values, count);
    while (gl.GetError()) {}
    gl.EnableVertexAttribArray(0), gl.BindBuffer(ARRAY, square), gl.VertexAttribPointer(0, 3, FLOATS, 0, 12, NULL);
    gl.DrawArrays(4, 0, 3);
    hand_back();
    return true;
}

/* ---- Efectos en dibujos 2D ---- */

static const char *SPRITE_VERTEX = "#version 120\nattribute vec3 at; attribute vec2 uv_; varying vec2 uv; void main() { uv = uv_; gl_Position = vec4(at, 1.0); }\n";

int64_t r3_sprite_effect(const char *code) {
    if (!begin()) return 0;
    if (effect_generation != generation) effect_count = 0, effect_generation = generation;
    if (effect_count == 256) return fail("hay demasiados efectos; caben 256"), 0;
    U program = build("", SPRITE_VERTEX, code);
    hand_back();
    if (!program) return 0;
    effects[effect_count] = program;
    return generation << 32 | ++effect_count;
}

/* Dibuja una imagen en la ventana, o en el lienzo donde se esté dibujando. `corners` trae
 * `x y u v` de cuatro esquinas, en los puntos que usa la ventana (`width` por `height`). */
bool r3_sprite(int64_t id, int64_t from, int64_t second, const double *corners, int64_t corner_len, double width, double height, const char *names, const double *values, int64_t count, bool add) {
    int i = (int)(id & 0xFFFFFFFF) - 1;
    if (corner_len != 16 || id >> 32 != generation || i < 0 || i >= effect_count || !begin()) return fail("ese efecto ya no existe");
    void *r = vw_renderer();
    sdl.FlushRenderer(r);
    U image = image_of(from), other = image_of(second), p = effects[i];
    /* El lugar y la parte donde dibuja SDL ahora mismo. */
    int area[4], frame;
    gl.GetIntegerv(0x8CA6, &frame), gl.GetIntegerv(0x0BA2, area);
    bool canvas = sdl.GetRenderTarget(r) != NULL;
    float v[4 * 5];
    static const int order[4] = {0, 1, 3, 2};
    for (int k = 0; k < 4; k++) {
        const double *c = corners + order[k] * 4;
        float y = (float)(c[1] / height * 2 - 1);
        v[k * 5] = (float)(c[0] / width * 2 - 1), v[k * 5 + 1] = canvas ? y : -y, v[k * 5 + 2] = 0, v[k * 5 + 3] = (float)c[2], v[k * 5 + 4] = (float)c[3];
    }
    gl.Disable(DEPTH), gl.Disable(CULL), gl.Enable(BLENDING), gl.BlendFunc(0x0302, add ? 1 : 0x0303);
    gl.UseProgram(p);
    put_image(1, TEX2D, other ? other : white), put_image(0, TEX2D, image ? image : white);
    gl.Uniform1i(U_("image"), 0), gl.Uniform1i(U_("other"), 1), gl.Uniform1f(U_("time"), scene.time);
    void *t = from ? vw_texture(from) : NULL;
    float w = 1, h = 1;
    if (t) {
        uint32_t set = sdl.GetTextureProperties(t);
        w = (float)sdl.GetNumberProperty(set, "SDL.texture.width", 1), h = (float)sdl.GetNumberProperty(set, "SDL.texture.height", 1);
    }
    gl.Uniform2f(U_("size"), w, h);
    give_all(p, names, values, count);
    static U buffer;
    static int64_t made;
    if (made != generation) gl.GenBuffers(1, &buffer), made = generation;
    gl.BindBuffer(ARRAY, buffer), gl.BufferData(ARRAY, sizeof v, v, 0x88E0);
    int uv = gl.GetAttribLocation(p, "uv_");
    gl.EnableVertexAttribArray(0), gl.VertexAttribPointer(0, 3, FLOATS, 0, 20, NULL);
    if (uv >= 0) gl.EnableVertexAttribArray((U)uv), gl.VertexAttribPointer((U)uv, 2, FLOATS, 0, 20, (void *)12);
    gl.DrawArrays(5, 0, 4);
    if (uv >= 0) gl.DisableVertexAttribArray((U)uv);
    while (gl.GetError()) {}
    (void)area, (void)frame;
    hand_back();
    return true;
}
#undef U_

/* ---- Cálculo en la tarjeta de video ---- */

/* Necesita OpenGL 4.3: no todos los equipos pueden, y se avisa. */
static void (GLAPI *run_groups)(U, U, U);
static void (GLAPI *wait_all)(U);
static void (GLAPI *buffer_place)(U, U, U);
static void (GLAPI *read_back)(U, ptrdiff_t, ptrdiff_t, void *);
static U pads_[64], sums[64];
static int pad_count, sum_count, pad_size[64];
static int64_t compute_generation;

bool r3_can_compute(void) {
    if (!begin()) return false;
    *(void **)&run_groups = sdl.GL_GetProcAddress("glDispatchCompute"), *(void **)&wait_all = sdl.GL_GetProcAddress("glMemoryBarrier");
    *(void **)&buffer_place = sdl.GL_GetProcAddress("glBindBufferBase"), *(void **)&read_back = sdl.GL_GetProcAddress("glGetBufferSubData");
    if (compute_generation != generation) pad_count = sum_count = 0, compute_generation = generation;
    int major = 0, minor = 0;
    while (gl.GetError()) {}
    gl.GetIntegerv(0x821B, &major), gl.GetIntegerv(0x821C, &minor);
    while (gl.GetError()) {}
    hand_back();
    if (run_groups && wait_all && buffer_place && read_back && (major > 4 || (major == 4 && minor >= 3))) return true;
    return fail("este equipo no puede calcular en la tarjeta de video: necesita OpenGL 4.3");
}
int64_t r3_compute(const char *code) {
    if (!r3_can_compute()) return 0;
    if (sum_count == 64) return fail("hay demasiados cálculos; caben 64"), 0;
    U program = gl.CreateProgram(), part = gl.CreateShader(0x91B9);
    int ok = 0;
    gl.ShaderSource(part, 1, &code, NULL), gl.CompileShader(part), gl.GetShaderiv(part, 0x8B81, &ok);
    if (!ok) return gl.GetShaderInfoLog(part, sizeof problem, NULL, problem), hand_back(), 0;
    gl.AttachShader(program, part), gl.DeleteShader(part), gl.LinkProgram(program), gl.GetProgramiv(program, 0x8B82, &ok);
    if (!ok) return gl.GetProgramInfoLog(program, sizeof problem, NULL, problem), hand_back(), 0;
    sums[sum_count++] = program, hand_back();
    return generation << 32 | sum_count;
}
/* Una lista de decimales en la tarjeta. */
int64_t r3_numbers(const double *v, int64_t n) {
    if (!r3_can_compute()) return 0;
    if (pad_count == 64) return fail("hay demasiadas listas en la tarjeta de video; caben 64"), 0;
    float *f = malloc((size_t)n * 4 + 1);
    if (!f) return fail("no queda memoria"), 0;
    for (int64_t i = 0; i < n; i++) f[i] = (float)v[i];
    gl.GenBuffers(1, &pads_[pad_count]), gl.BindBuffer(0x90D2, pads_[pad_count]), gl.BufferData(0x90D2, (ptrdiff_t)n * 4, f, 0x88EA), gl.BindBuffer(0x90D2, 0);
    pad_size[pad_count] = (int)n, free(f), hand_back();
    return generation << 32 | ++pad_count;
}
static int kept(int64_t id, int count) {
    int i = (int)(id & 0xFFFFFFFF) - 1;
    return id >> 32 == generation && i >= 0 && i < count ? i : -1;
}
bool r3_run(int64_t id, const int64_t *lists, int64_t list_count, int64_t x, int64_t y, int64_t z, const char *names, const double *values, int64_t count) {
    int i = kept(id, sum_count);
    if (i < 0 || !begin()) return fail("ese cálculo ya no existe");
    gl.UseProgram(sums[i]);
    for (int64_t k = 0; k < list_count; k++) {
        int p = kept(lists[k], pad_count);
        if (p < 0) return hand_back(), fail("esa lista ya no está en la tarjeta de video");
        buffer_place(0x90D2, (U)k, pads_[p]);
    }
    give_all(sums[i], names, values, count);
    run_groups((U)x, (U)y, (U)z), wait_all(0xFFFFFFFF);
    for (int64_t k = 0; k < list_count; k++) buffer_place(0x90D2, (U)k, 0);
    hand_back();
    return true;
}
/* Trae una lista de vuelta; cada número se pide con `r3_number`. */
static float *brought;
static int brought_len;
int64_t r3_bring(int64_t id) {
    int i = kept(id, pad_count);
    if (i < 0 || !begin()) return fail("esa lista ya no está en la tarjeta de video"), -1;
    float *more = realloc(brought, (size_t)pad_size[i] * 4 + 1);
    if (!more) return fail("no queda memoria"), -1;
    brought = more, brought_len = pad_size[i];
    gl.BindBuffer(0x90D2, pads_[i]), read_back(0x90D2, 0, (ptrdiff_t)brought_len * 4, brought), gl.BindBuffer(0x90D2, 0), hand_back();
    return brought_len;
}
double r3_number(int64_t i) { return i >= 0 && i < brought_len ? brought[i] : 0; }
