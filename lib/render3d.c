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
    F(void, BlendFunc, (U, U)) F(void, ColorMask, (uint8_t, uint8_t, uint8_t, uint8_t)) F(void, PolygonOffset, (float, float)) \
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
    F(void, DeleteFramebuffers, (int, const U *)) F(void, DeleteRenderbuffers, (int, const U *))
#define F(ret, name, params) ret (GLAPI *name) params;
static struct { GL_FUNCTIONS(F) } gl;
#undef F
/* Dibujar muchas copias de una vez. No todos los equipos pueden: si faltan, se
 * dibujan de a una. */
static void (GLAPI *draw_copies)(U, int, U, const void *, int);
static void (GLAPI *per_copy)(U, U);

enum {
    TEX2D = 0x0DE1, FRAMEBUFFER = 0x8D40, RENDERBUFFER = 0x8D41, COLOR0 = 0x8CE0, DEPTH_AT = 0x8D00, ARRAY = 0x8892, ELEMENTS = 0x8893,
    DEPTH = 0x0B71, CULL = 0x0B44, BLENDING = 0x0BE2, SCISSOR = 0x0C11, OFFSET = 0x8037, FLOATS = 0x1406, INDEX = 0x1405, BYTES = 0x1401, RGBA = 0x1908,
    TEX0 = 0x84C0, LINEAR_ = 0x2601, NEAREST_ = 0x2600, MIPMAPS = 0x2703, MIN = 0x2801, MAG = 0x2800, WRAP_S = 0x2802, WRAP_T = 0x2803,
    CLAMP_ = 0x812F, REPEAT = 0x2901, LIGHTS = 8, SHADOW = 2048, BONES = 96, STRIDE = 12, SKIN = 8, COPY = 16, CUBE = 0x8513, CUBE_FACE = 0x8515, PROBES = 8
};

void *vw_renderer(void);
int64_t vw_adopt(void *texture);
void *vw_texture(int64_t id);
int64_t vw_generation(void);

/* Cada esquina: lugar, normal, dibujo y color. */
typedef struct { U vertices, order, skin; int count; float low[3], high[3]; bool used; } Mesh;
typedef struct {
    float model[16], color[4], glow[3], rough, metal, cut, tile[2];
    int64_t image;
    int mesh, bones;
    float sway;
    int copies, copy_at; /* en `crowd`, si son muchas */
    bool unlit, see_through, two_sided, casts, receives, wires;
    float away;
} Item;
typedef struct { U program; int where[48]; } Program;
typedef struct { U color, frame, depth; int width, height; int64_t image; bool used; } View;

static bool ready;
static int64_t generation;
static char problem[2048];
static Mesh *meshes;
static int mesh_count, mesh_cap;
static Item *items;
static int item_count, item_cap;
static float *bones;
static int bone_count, bone_cap;
static View views[16];
static Program lit, sky, dark, lit_many, dark_many;
typedef struct { U cube, frame, depth; int size; } Probe;
static Probe probes[PROBES];
static int probe_count;
static float *crowd, *near_ones;
static int crowd_count, crowd_cap, near_cap;
static U copies_buffer;
static U square, shadow_map, shadow_frame, white;

static struct {
    float view[16], projection[16], eye[3];
    float sun_way[3], sun_color[3], ambient[3], ground[3], fog[3], sky_top[3], sky_low[3];
    float fog_density, shadow_size, shadow_strength, exposure;
    float lights[LIGHTS][4], light_color[LIGHTS][4], light_way[LIGHTS][4];
    int light_count;
    float light_size[LIGHTS][4]; /* la otra punta, y el grosor */
    float fog_top, time;
    int64_t panorama, probe;
    bool sky;
} scene;

const char *r3_problem(void) { return problem; }

static bool fail(const char *what) { return snprintf(problem, sizeof problem, "%s", what), false; }

static const char *LIT_VERTEX =
    "attribute vec3 at; attribute vec3 normal; attribute vec2 uv; attribute vec4 color; attribute vec4 joints; attribute vec4 weights;\n"
    "uniform mat4 model, view, projection, shadow; uniform vec4 bones[288]; uniform float skinned, sway, time; uniform vec2 tile;\n"
    "#ifdef MANY\n"
    "attribute vec4 row0, row1, row2, tint;\n"
    "#endif\n"
    "varying vec3 place, face; varying vec2 image_at; varying vec4 paint, shade; varying float far;\n"
    "vec4 row(float j, int k) { return bones[int(j) * 3 + k]; }\n"
    "void main() {\n"
    "  vec4 p = vec4(at, 1.0); vec3 n = normal;\n"
    "  if (skinned > 0.5) {\n"
    "    vec4 a = vec4(0.0), b = vec4(0.0), c = vec4(0.0);\n"
    "    for (int i = 0; i < 4; i++) { a += row(joints[i], 0) * weights[i]; b += row(joints[i], 1) * weights[i]; c += row(joints[i], 2) * weights[i]; }\n"
    "    p = vec4(dot(a, p), dot(b, p), dot(c, p), 1.0); n = vec3(dot(a.xyz, n), dot(b.xyz, n), dot(c.xyz, n));\n"
    "  }\n"
    "  mat4 full = model; vec4 dye = color;\n"
    "#ifdef MANY\n"
    "  full = mat4(row0.x, row1.x, row2.x, 0.0, row0.y, row1.y, row2.y, 0.0, row0.z, row1.z, row2.z, 0.0, row0.w, row1.w, row2.w, 1.0); dye *= tint;\n"
    "#endif\n"
    "  vec4 w = full * p;\n"
    /* El viento mueve más lo que está más alto. */
    "  if (sway > 0.0) { float b = max(p.y, 0.0) * sway, q = time * 1.7 + w.x * 0.35 + w.z * 0.27; w.xz += vec2(sin(q) + 0.35 * sin(q * 2.7), cos(q * 0.8) * 0.5) * b; }\n"
    "  place = w.xyz;\n"
    /* Con escalas distintas la normal no gira como el resto: se corrige con los
     * productos cruzados de los ejes. */
    "  mat3 m = mat3(cross(full[1].xyz, full[2].xyz), cross(full[2].xyz, full[0].xyz), cross(full[0].xyz, full[1].xyz));\n"
    "  face = m * n; image_at = uv * tile; paint = dye; shade = shadow * w;\n"
    "  vec4 v = view * w; far = -v.z; gl_Position = projection * v;\n"
    "}\n";

static const char *LIT_FRAGMENT =
    "varying vec3 place, face; varying vec2 image_at; varying vec4 paint, shade; varying float far;\n"
    "uniform vec3 eye, sun_way, sun_color, ambient, ground, fog, glow; uniform float fog_density, rough, metal, unlit, cut, shadow_strength, exposure;\n"
    "uniform vec4 color; uniform sampler2D image; uniform sampler2DShadow shadow_map; uniform int light_count;\n"
    "uniform vec4 lights[8], light_color[8], light_way[8], light_size[8]; uniform samplerCube around_us; uniform float has_probe, fog_top;\n"
    "vec3 linear(vec3 c) { return c * c; }\n"
    "vec3 lamp(vec3 base, vec3 n, vec3 v, vec3 l, vec3 power, float rough) {\n"
    "  float nl = max(dot(n, l), 0.0); if (nl <= 0.0) return vec3(0.0);\n"
    "  vec3 h = normalize(l + v); float nv = max(dot(n, v), 0.001), nh = max(dot(n, h), 0.0), vh = max(dot(v, h), 0.0);\n"
    "  float a = rough * rough, a2 = a * a, d = nh * nh * (a2 - 1.0) + 1.0, k = (rough + 1.0) * (rough + 1.0) / 8.0;\n"
    "  vec3 f0 = mix(vec3(0.04), base, metal), f = f0 + (1.0 - f0) * pow(1.0 - vh, 5.0);\n"
    "  vec3 shine = f * (a2 / (3.14159 * d * d)) / (4.0 * (nl * (1.0 - k) + k) * (nv * (1.0 - k) + k));\n"
    "  return ((1.0 - f) * (1.0 - metal) * base / 3.14159 + shine) * power * nl * 3.14159;\n"
    "}\n"
    "float lit_by_sun(vec3 n) {\n"
    "  if (shadow_strength <= 0.0) return 1.0;\n"
    "  vec3 s = shade.xyz; if (s.x < 0.0 || s.x > 1.0 || s.y < 0.0 || s.y > 1.0 || s.z > 1.0) return 1.0;\n"
    "  s.z -= 0.0008 + 0.002 * (1.0 - max(dot(n, sun_way), 0.0)); float sum = 0.0;\n"
    "  for (int x = 0; x < 3; x++) for (int y = 0; y < 3; y++) sum += shadow2D(shadow_map, s + vec3(float(x) - 1.0, float(y) - 1.0, 0.0) / 2048.0).r;\n"
    "  vec2 e = abs(s.xy * 2.0 - 1.0); float edge = clamp((1.0 - max(e.x, e.y)) * 10.0, 0.0, 1.0);\n"
    "  return mix(1.0, sum / 9.0, shadow_strength * edge);\n"
    "}\n"
    "void main() {\n"
    "  vec4 t = texture2D(image, image_at) * color * paint; if (t.a < cut) discard;\n"
    "  vec3 base = linear(t.rgb), sum;\n"
    "  if (unlit > 0.5) sum = base; else {\n"
    "    vec3 n = normalize(face); if (!gl_FrontFacing) n = -n; vec3 v = normalize(eye - place);\n"
    "    sum = lamp(base, n, v, sun_way, linear(sun_color), rough) * lit_by_sun(n);\n"
    "    vec3 around = mix(linear(ground), linear(ambient), n.y * 0.5 + 0.5);\n"
    "    vec3 r = reflect(-v, n); vec3 mirror = mix(linear(ground), linear(ambient), clamp(r.y * 0.5 + 0.5, 0.0, 1.0));\n"
    "    if (has_probe > 0.5) mirror = linear(textureCube(around_us, r, rough * 6.0).rgb);\n"
    "    float edge = pow(1.0 - max(dot(n, v), 0.0), 5.0);\n"
    "    sum += around * base * (1.0 - metal) + mirror * mix(vec3(0.04 + edge * 0.3 * (1.0 - rough)), base, metal);\n"
    "    for (int i = 0; i < 8; i++) if (i < light_count) {\n"
    /* Una luz con tamaño alumbra desde su punto más cercano al reflejo. */
    "      vec3 from = lights[i].xyz, bar = light_size[i].xyz - from; float long_ = dot(bar, bar), soft = rough;\n"
    "      if (long_ > 0.0001) { vec3 q = from - place; float a = dot(r, bar), t = (dot(r, q) * a - dot(bar, q)) / max(long_ - a * a, 0.0001);\n"
    "        from += bar * mix(clamp(-dot(q, bar) / long_, 0.0, 1.0), clamp(t, 0.0, 1.0), 0.5); }\n"
    "      if (light_size[i].w > 0.0) soft = clamp(rough + light_size[i].w / (3.0 * length(from - place) + 0.001), 0.0, 1.0);\n"
    "      vec3 d = from - place; float far_ = length(d); vec3 l = d / max(far_, 0.0001);\n"
    "      float x = clamp(1.0 - pow(far_ / lights[i].w, 4.0), 0.0, 1.0), fall = x * x / (1.0 + far_ * far_ * 0.25);\n"
    "      float cone = light_way[i].w > -1.0 ? smoothstep(light_way[i].w, mix(light_way[i].w, 1.0, 0.25), dot(-l, light_way[i].xyz)) : 1.0;\n"
    "      sum += lamp(base, n, v, l, linear(light_color[i].rgb) * light_color[i].a, soft) * fall * cone;\n"
    "    }\n"
    "  }\n"
    "  sum += linear(glow);\n"
    "  float mist = 1.0 - exp(-far * far * fog_density * fog_density); if (fog_top < 9000.0) mist *= clamp(exp((fog_top - place.y) * 0.8), 0.0, 1.0); sum = mix(sum, linear(fog), mist);\n"
    /* Lo muy brillante se aplasta de a poco en vez de quedar blanco de golpe. */
    "  sum *= exposure; if (unlit < 0.5) sum = clamp(sum * (2.51 * sum + 0.03) / (sum * (2.43 * sum + 0.59) + 0.14) * 1.18, 0.0, 1.0);\n"
    "  gl_FragColor = vec4(sqrt(sum), t.a);\n"
    "}\n";

static const char *DARK_FRAGMENT =
    "varying vec2 image_at; varying vec4 paint; uniform vec4 color; uniform sampler2D image; uniform float cut;\n"
    "void main() { if (texture2D(image, image_at).a * color.a * paint.a < max(cut, 0.1)) discard; gl_FragColor = vec4(1.0); }\n";

static const char *SKY_VERTEX =
    "#version 120\nattribute vec3 at; varying vec2 spot; void main() { spot = at.xy; gl_Position = vec4(at.xy, 0.9999, 1.0); }\n";
static const char *SKY_FRAGMENT =
    "#version 120\n"
    "varying vec2 spot; uniform mat4 back; uniform vec3 top, low, sun_way, sun_color; uniform sampler2D image; uniform float has_image;\n"
    "void main() { vec4 a = back * vec4(spot, 1.0, 1.0), b = back * vec4(spot, -1.0, 1.0); vec3 d = normalize(a.xyz / a.w - b.xyz / b.w);\n"
    "  if (has_image > 0.5) { gl_FragColor = vec4(texture2D(image, vec2(atan(d.x, -d.z) / 6.2831853 + 0.5, acos(clamp(d.y, -1.0, 1.0)) / 3.14159265)).rgb, 1.0); return; }\n"
    "  vec3 c = mix(low, top, pow(clamp(d.y, 0.0, 1.0), 0.55)); c = mix(c, low * 0.45, clamp(-d.y * 4.0, 0.0, 1.0));\n"
    "  float s = max(dot(d, sun_way), 0.0); c += sun_color * (smoothstep(0.9990, 0.9996, s) + pow(s, 60.0) * 0.25); gl_FragColor = vec4(min(c, 1.0), 1.0); }\n";

static U build(const char *start, const char *vertex, const char *fragment) {
    U program = gl.CreateProgram(), parts[2];
    const char *code[2] = {vertex, fragment};
    int ok = 0;
    for (int i = 0; i < 2; i++) {
        parts[i] = gl.CreateShader(i ? 0x8B30 : 0x8B31);
        const char *both[2] = {start, code[i]};
        gl.ShaderSource(parts[i], 2, both, NULL);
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

/* Los nombres de lo que recibe cada programa, en el orden de `where`. */
enum { MODEL, VIEW, PROJECTION, SHADOW_AT, BONE_LIST, SKINNED, TILE, EYE, SUN_WAY, SUN_COLOR, AMBIENT, GROUND, FOG, GLOW, FOG_DENSITY, ROUGH, METAL, UNLIT, CUT,
    SHADOW_STRENGTH, EXPOSURE, COLOR, IMAGE, SHADOW_MAP, LIGHT_COUNT, LIGHT_AT, LIGHT_COLOR, LIGHT_WAY, BACK, TOP, LOW,
    SWAY, TIME, HAS_PROBE, AROUND, FOG_TOP, LIGHT_SIZE, HAS_IMAGE, WHERE };
static const char *const NAMES[WHERE] = {"model", "view", "projection", "shadow", "bones", "skinned", "tile", "eye", "sun_way", "sun_color", "ambient", "ground", "fog",
    "glow", "fog_density", "rough", "metal", "unlit", "cut", "shadow_strength", "exposure", "color", "image", "shadow_map", "light_count", "lights",
    "light_color", "light_way", "back", "top", "low", "sway", "time", "has_probe", "around_us", "fog_top", "light_size", "has_image"};

static bool make(Program *p, const char *start, const char *vertex, const char *fragment) {
    p->program = build(start, vertex, fragment);
    for (int i = 0; p->program && i < WHERE; i++) p->where[i] = gl.GetUniformLocation(p->program, NAMES[i]);
    return p->program != 0;
}

/* Deja todo como lo espera el dibujante de SDL. */
static void hand_back(void) {
    gl.BindFramebuffer(FRAMEBUFFER, 0);
    gl.UseProgram(0);
    for (U i = 0; i < 10; i++) gl.DisableVertexAttribArray(i);
    gl.BindBuffer(ARRAY, 0), gl.BindBuffer(ELEMENTS, 0);
    gl.ActiveTexture(TEX0 + 2), gl.BindTexture(CUBE, 0);
    gl.ActiveTexture(TEX0 + 1), gl.BindTexture(TEX2D, 0), gl.ActiveTexture(TEX0), gl.BindTexture(TEX2D, 0);
    gl.Disable(DEPTH), gl.Disable(CULL), gl.Disable(OFFSET);
    gl.FrontFace(0x0901), gl.DepthMask(1), gl.ColorMask(1, 1, 1, 1);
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

static U new_texture(int width, int height, const void *pixels) {
    U t;
    gl.GenTextures(1, &t);
    gl.BindTexture(TEX2D, t);
    gl.TexImage2D(TEX2D, 0, 0x8058, width, height, 0, RGBA, BYTES, pixels);
    gl.TexParameteri(TEX2D, MIN, LINEAR_), gl.TexParameteri(TEX2D, MAG, LINEAR_);
    gl.TexParameteri(TEX2D, WRAP_S, CLAMP_), gl.TexParameteri(TEX2D, WRAP_T, CLAMP_);
    return t;
}

/* Prepara todo para la ventana actual. Lo creado para una anterior ya no sirve. */
static bool begin(void) {
    void *r = vw_renderer();
    if (!r) return fail("primero abre una ventana con `render3d.open`");
    if (ready && generation == vw_generation()) return sdl.FlushRenderer(r), true;
    if (!sdl_load()) return fail(message);
    const char *name = sdl.GetRendererName(r);
    if (!name || strcmp(name, "opengl") != 0) return fail("la ventana no usa OpenGL; ábrela con `render3d.open`");
#define F(ret, id, params) \
    *(void **)&gl.id = sdl.GL_GetProcAddress("gl" #id); \
    if (!gl.id) *(void **)&gl.id = sdl.GL_GetProcAddress("gl" #id "EXT"); \
    if (!gl.id) return fail("a este equipo le falta gl" #id "; actualiza el controlador de video");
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
    }
    sdl.FlushRenderer(r);
    generation = vw_generation(), ready = false;
    mesh_count = item_count = bone_count = crowd_count = probe_count = 0;
    memset(views, 0, sizeof views);
    if (!make(&lit, "#version 120\n", LIT_VERTEX, LIT_FRAGMENT) || !make(&sky, "", SKY_VERTEX, SKY_FRAGMENT) ||
        !make(&dark, "#version 120\n", LIT_VERTEX, DARK_FRAGMENT) || !make(&lit_many, "#version 120\n#define MANY\n", LIT_VERTEX, LIT_FRAGMENT) ||
        !make(&dark_many, "#version 120\n#define MANY\n", LIT_VERTEX, DARK_FRAGMENT)) return false;
    static const float corners[] = {-1, -1, 0, 3, -1, 0, -1, 3, 0};
    gl.GenBuffers(1, &square), gl.BindBuffer(ARRAY, square), gl.BufferData(ARRAY, sizeof corners, corners, 0x88E4);
    gl.GenBuffers(1, &copies_buffer);
    white = new_texture(1, 1, "\xFF\xFF\xFF\xFF");
    gl.GenTextures(1, &shadow_map), gl.BindTexture(TEX2D, shadow_map);
    gl.TexImage2D(TEX2D, 0, 0x81A6, SHADOW, SHADOW, 0, 0x1902, INDEX, NULL);
    gl.TexParameteri(TEX2D, MIN, LINEAR_), gl.TexParameteri(TEX2D, MAG, LINEAR_);
    gl.TexParameteri(TEX2D, WRAP_S, CLAMP_), gl.TexParameteri(TEX2D, WRAP_T, CLAMP_);
    gl.TexParameteri(TEX2D, 0x884C, 0x884E), gl.TexParameteri(TEX2D, 0x884D, 0x0203);
    int before;
    gl.GetIntegerv(0x8CA6, &before);
    /* Algunos equipos exigen un color aunque solo interese la profundidad. */
    U color = new_texture(SHADOW, SHADOW, NULL);
    gl.GenFramebuffers(1, &shadow_frame), gl.BindFramebuffer(FRAMEBUFFER, shadow_frame);
    gl.FramebufferTexture2D(FRAMEBUFFER, COLOR0, TEX2D, color, 0);
    gl.FramebufferTexture2D(FRAMEBUFFER, DEPTH_AT, TEX2D, shadow_map, 0);
    bool ok = gl.CheckFramebufferStatus(FRAMEBUFFER) == 0x8CD5;
    gl.BindFramebuffer(FRAMEBUFFER, (U)before);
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
    int before;
    gl.GetIntegerv(0x8CA6, &before);
    v->color = new_texture(v->width, v->height, NULL);
    gl.GenRenderbuffers(1, &v->depth), gl.BindRenderbuffer(RENDERBUFFER, v->depth);
    gl.RenderbufferStorage(RENDERBUFFER, 0x81A6, v->width, v->height);
    gl.GenFramebuffers(1, &v->frame), gl.BindFramebuffer(FRAMEBUFFER, v->frame);
    gl.FramebufferTexture2D(FRAMEBUFFER, COLOR0, TEX2D, v->color, 0);
    gl.FramebufferRenderbuffer(FRAMEBUFFER, DEPTH_AT, RENDERBUFFER, v->depth);
    bool ok = gl.CheckFramebufferStatus(FRAMEBUFFER) == 0x8CD5;
    gl.BindFramebuffer(FRAMEBUFFER, (U)before);
    return ok;
}

/* Una imagen de la ventana que en realidad es una pintura de OpenGL. */
static int64_t adopt(U texture, int width, int height) {
    uint32_t set = sdl.CreateProperties();
    sdl.SetNumberProperty(set, "SDL.texture.create.format", 0x16762004);
    sdl.SetNumberProperty(set, "SDL.texture.create.width", width);
    sdl.SetNumberProperty(set, "SDL.texture.create.height", height);
    sdl.SetNumberProperty(set, "SDL.texture.create.opengl.texture", texture);
    void *t = sdl.CreateTextureWithProperties(vw_renderer(), set);
    sdl.DestroyProperties(set);
    if (!t) return snprintf(problem, sizeof problem, "%s", sdl.GetError()), 0;
    return vw_adopt(t);
}

/* Entrega el número de la vista, o 0. */
int64_t r3_view(int64_t width, int64_t height) {
    if (width < 1 || height < 1 || width > 8192 || height > 8192) return fail("el tamaño de una vista va de 1 a 8192"), 0;
    if (!begin()) return 0;
    int i = 0;
    while (i < 16 && views[i].used) i++;
    if (i == 16) return fail("hay demasiadas vistas; caben 16"), 0;
    View *v = &views[i];
    *v = (View){.width = (int)width, .height = (int)height};
    bool ok = make_view(v);
    hand_back();
    v->image = ok ? adopt(v->color, v->width, v->height) : 0;
    if (!ok) fail("este equipo no puede dibujar en una imagen");
    v->used = v->image != 0;
    return v->used ? generation << 32 | (i + 1) : 0;
}

static View *view_at(int64_t id) {
    int i = (int)(id & 0xFFFFFFFF) - 1;
    return ready && id >> 32 == generation && i >= 0 && i < 16 && views[i].used ? &views[i] : NULL;
}
int64_t r3_view_image(int64_t id) { return view_at(id) ? view_at(id)->image : 0; }

/* ---- La escena ---- */

/* Las matrices llegan por filas, y OpenGL las quiere por columnas. */
static void turn(float *to, const double *from) {
    for (int i = 0; i < 16; i++) to[i % 4 * 4 + i / 4] = (float)from[i];
}

void r3_camera(const double *v, int64_t n) {
    if (n != 35) return;
    turn(scene.view, v), turn(scene.projection, v + 16);
    /* La primera fila de una imagen es la de arriba. */
    for (int i = 0; i < 4; i++) scene.projection[i * 4 + 1] *= -1;
    for (int i = 0; i < 3; i++) scene.eye[i] = (float)v[32 + i];
    item_count = bone_count = crowd_count = 0;
    scene.light_count = 0;
}

void r3_world(const double *v, int64_t n) {
    if (n != 30) return;
    float *to[8] = {scene.sun_way, scene.sun_color, scene.ambient, scene.ground, scene.fog, scene.sky_top, scene.sky_low};
    for (int k = 0; k < 7; k++)
        for (int i = 0; i < 3; i++) to[k][i] = (float)v[k * 3 + i];
    scene.fog_density = (float)v[21], scene.shadow_size = (float)v[22], scene.shadow_strength = (float)v[23], scene.exposure = (float)v[24], scene.sky = v[25] != 0;
    scene.fog_top = (float)v[26], scene.time = (float)v[27], scene.panorama = (int64_t)v[28], scene.probe = (int64_t)v[29];
}

void r3_light(const double *v, int64_t n) {
    if (n != 16 || scene.light_count >= LIGHTS) return;
    int i = scene.light_count++;
    for (int k = 0; k < 4; k++) scene.lights[i][k] = (float)v[k], scene.light_color[i][k] = (float)v[4 + k], scene.light_way[i][k] = (float)v[8 + k], scene.light_size[i][k] = (float)v[12 + k];
}

/* `v`: matriz, color, brillo propio, aspereza, metal, corte y repetición. */
void r3_draw(int64_t mesh, int64_t image, const double *v, int64_t n, const double *pose, int64_t pose_len, int64_t flags) {
    Mesh *m = mesh_at(mesh);
    if (!m || n != 29) return;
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
    it->image = image, it->mesh = (int)(m - meshes), it->bones = -1;
    it->unlit = flags & 1, it->see_through = flags & 2, it->two_sided = flags & 4, it->casts = flags & 8, it->receives = flags & 16, it->wires = flags & 32;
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
        it->bones = bone_count;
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
static void sun_camera(float *see, float *spot) {
    float z[3] = {scene.sun_way[0], scene.sun_way[1], scene.sun_way[2]}, up[3] = {0, 1, 0}, x[3], y[3];
    if (fabsf(z[1]) > 0.99f) up[1] = 0, up[2] = 1;
    x[0] = up[1] * z[2] - up[2] * z[1], x[1] = up[2] * z[0] - up[0] * z[2], x[2] = up[0] * z[1] - up[1] * z[0];
    float l = sqrtf(x[0] * x[0] + x[1] * x[1] + x[2] * x[2]);
    for (int i = 0; i < 3; i++) x[i] /= l;
    y[0] = z[1] * x[2] - z[2] * x[1], y[1] = z[2] * x[0] - z[0] * x[2], y[2] = z[0] * x[1] - z[1] * x[0];
    /* Sigue a la cámara de a pasos enteros, para que el borde no tiemble. */
    float size = scene.shadow_size, step = 2 * size / SHADOW, c[3];
    float forward[3] = {-scene.view[2], -scene.view[6], -scene.view[10]};
    for (int i = 0; i < 3; i++) c[i] = scene.eye[i] + forward[i] * size * 0.7f;
    float cx = x[0] * c[0] + x[1] * c[1] + x[2] * c[2], cy = y[0] * c[0] + y[1] * c[1] + y[2] * c[2], cz = z[0] * c[0] + z[1] * c[1] + z[2] * c[2];
    cx = floorf(cx / step) * step, cy = floorf(cy / step) * step;
    float depth = size * 4;
    float m[16] = {x[0] / size, y[0] / size, -z[0] / depth, 0, x[1] / size, y[1] / size, -z[1] / depth, 0, x[2] / size, y[2] / size, -z[2] / depth, 0,
        -cx / size, -cy / size, cz / depth, 1};
    memcpy(see, m, sizeof m);
    static const float half[16] = {0.5f, 0, 0, 0, 0, 0.5f, 0, 0, 0, 0, 0.5f, 0, 0.5f, 0.5f, 0.5f, 1};
    multiply(spot, half, m);
}

/* Si la malla cae fuera de lo que se ve. */
static bool outside(const Item *it, const float *see) {
    const Mesh *m = &meshes[it->mesh];
    if (it->bones >= 0 || it->copies) return false;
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
    return t ? (U)sdl.GetNumberProperty(sdl.GetTextureProperties(t), "SDL.texture.opengl.texture", 0) : 0;
}

static void draw_item(const Program *p, const Item *it, int *mesh) {
    const Mesh *m = &meshes[it->mesh];
    const int *w = p->where;
    gl.UniformMatrix4fv(w[MODEL], 1, 0, it->model);
    gl.Uniform4fv(w[COLOR], 1, it->color);
    gl.Uniform2f(w[TILE], it->tile[0], it->tile[1]);
    gl.Uniform1f(w[CUT], it->cut), gl.Uniform1f(w[SWAY], it->sway);
    if (p == &lit || p == &lit_many) {
        gl.Uniform3f(w[GLOW], it->glow[0], it->glow[1], it->glow[2]);
        gl.Uniform1f(w[ROUGH], it->rough), gl.Uniform1f(w[METAL], it->metal), gl.Uniform1f(w[UNLIT], it->unlit);
        gl.Uniform1f(w[SHADOW_STRENGTH], it->receives ? scene.shadow_strength : 0);
    }
    gl.Uniform1f(w[SKINNED], it->bones >= 0);
    if (it->bones >= 0) gl.Uniform4fv(w[BONE_LIST], BONES * 3, bones + it->bones);
    U image = image_of(it->image);
    gl.BindTexture(TEX2D, image ? image : white);
    if (image) gl.TexParameteri(TEX2D, WRAP_S, REPEAT), gl.TexParameteri(TEX2D, WRAP_T, REPEAT);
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
    if (it->wires) gl.PolygonMode(0x0408, 0x1B01);
    if (!it->copies) {
        gl.DrawElements(4, m->count, INDEX, NULL);
    } else if (p == &lit_many || p == &dark_many) {
        gl.BindBuffer(ARRAY, copies_buffer);
        gl.BufferData(ARRAY, (ptrdiff_t)it->copies * COPY * 4, near_ones, 0x88E0);
        for (U i = 0; i < 4; i++) gl.EnableVertexAttribArray(6 + i), gl.VertexAttribPointer(6 + i, 4, FLOATS, 0, COPY * 4, (void *)(uintptr_t)(i * 16)), per_copy(6 + i, 1);
        draw_copies(4, m->count, INDEX, NULL, it->copies);
        for (U i = 0; i < 4; i++) per_copy(6 + i, 0), gl.DisableVertexAttribArray(6 + i);
    } else {
        for (int i = 0; i < it->copies; i++) {
            const float *c = near_ones + i * COPY;
            float full[16] = {c[0], c[4], c[8], 0, c[1], c[5], c[9], 0, c[2], c[6], c[10], 0, c[3], c[7], c[11], 1};
            gl.UniformMatrix4fv(w[MODEL], 1, 0, full);
            gl.Uniform4f(w[COLOR], it->color[0] * c[12], it->color[1] * c[13], it->color[2] * c[14], it->color[3] * c[15]);
            gl.DrawElements(4, m->count, INDEX, NULL);
        }
    }
    if (it->wires) gl.PolygonMode(0x0408, 0x1B02);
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
    if (x->mesh != y->mesh) return x->mesh - y->mesh;
    return x->away < y->away ? -1 : x->away > y->away ? 1 : 0;
}

static const float STILL[16] = {1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1};

/* Todo lo que comparten los objetos de una pasada. */
static void prepare(const Program *p, const float *view, const float *projection, const float *spot) {
    const int *w = p->where;
    gl.UseProgram(p->program);
    gl.UniformMatrix4fv(w[VIEW], 1, 0, view), gl.UniformMatrix4fv(w[PROJECTION], 1, 0, projection);
    gl.Uniform1i(w[IMAGE], 0), gl.Uniform1f(w[TIME], scene.time);
    if (!spot) return;
    gl.UniformMatrix4fv(w[SHADOW_AT], 1, 0, spot);
    gl.Uniform3f(w[EYE], scene.eye[0], scene.eye[1], scene.eye[2]);
    gl.Uniform3f(w[SUN_WAY], scene.sun_way[0], scene.sun_way[1], scene.sun_way[2]), gl.Uniform3f(w[SUN_COLOR], scene.sun_color[0], scene.sun_color[1], scene.sun_color[2]);
    gl.Uniform3f(w[AMBIENT], scene.ambient[0], scene.ambient[1], scene.ambient[2]), gl.Uniform3f(w[GROUND], scene.ground[0], scene.ground[1], scene.ground[2]);
    gl.Uniform3f(w[FOG], scene.fog[0], scene.fog[1], scene.fog[2]), gl.Uniform1f(w[FOG_DENSITY], scene.fog_density), gl.Uniform1f(w[EXPOSURE], scene.exposure);
    gl.Uniform1f(w[FOG_TOP], scene.fog_top), gl.Uniform1i(w[LIGHT_COUNT], scene.light_count);
    gl.Uniform4fv(w[LIGHT_AT], LIGHTS, scene.lights[0]), gl.Uniform4fv(w[LIGHT_COLOR], LIGHTS, scene.light_color[0]);
    gl.Uniform4fv(w[LIGHT_WAY], LIGHTS, scene.light_way[0]), gl.Uniform4fv(w[LIGHT_SIZE], LIGHTS, scene.light_size[0]);
    gl.Uniform1i(w[SHADOW_MAP], 1), gl.Uniform1i(w[AROUND], 2), gl.Uniform1f(w[HAS_PROBE], scene.probe > 0);
}

/* Dibuja una lista en orden, cambiando de programa cuando hace falta. */
static int64_t pass(const Program *one, const Program *many, const float *see, bool shadows) {
    int64_t seen = 0;
    int mesh = -1;
    bool blending = false, copies = draw_copies && per_copy;
    const Program *now = one;
    for (int i = 0; i < item_count; i++) {
        Item it = items[i];
        if (shadows && !it.casts) continue;
        if (it.copies ? !(it.copies = visible_copies(&it, see)) : outside(&it, see)) continue;
        if (!shadows && it.see_through && !blending) blending = true, gl.Enable(BLENDING), gl.BlendFunc(0x0302, 0x0303), gl.DepthMask(0);
        const Program *want = it.copies && copies ? many : one;
        if (want != now) now = want, gl.UseProgram(now->program);
        draw_item(now, &it, &mesh);
        seen += it.copies ? it.copies : 1;
    }
    return seen;
}

static bool ordered;
/* Pinta la escena en un lugar. Los cubos de reflejo no van dados vuelta. */
static int64_t paint(U frame, int width, int height, bool cube) {
    if (!ordered) qsort(items, (size_t)item_count, sizeof *items, by_order), ordered = true;
    float see[16], sun[16], spot[16], back[16];
    multiply(see, scene.projection, scene.view);
    sun_camera(sun, spot);
    gl.Disable(SCISSOR), gl.Disable(BLENDING), gl.Enable(DEPTH), gl.DepthFunc(0x0203), gl.DepthMask(1), gl.ColorMask(1, 1, 1, 1);
    gl.Enable(CULL), gl.CullFace(0x0405), gl.FrontFace(0x0901);
    for (U i = 0; i < 4; i++) gl.EnableVertexAttribArray(i);
    gl.ActiveTexture(TEX0);
    if (scene.shadow_strength > 0) {
        gl.BindFramebuffer(FRAMEBUFFER, shadow_frame), gl.Viewport(0, 0, SHADOW, SHADOW), gl.Clear(0x4100);
        prepare(&dark_many, STILL, sun, NULL), prepare(&dark, STILL, sun, NULL);
        gl.Enable(OFFSET), gl.PolygonOffset(1.5f, 2);
        pass(&dark, &dark_many, sun, true);
        gl.Disable(OFFSET);
    }
    if (!cube) gl.FrontFace(0x0900);
    gl.BindFramebuffer(FRAMEBUFFER, frame), gl.Viewport(0, 0, width, height);
    gl.ClearColor(scene.fog[0], scene.fog[1], scene.fog[2], 1), gl.Clear(0x4100), gl.ColorMask(1, 1, 1, 0);
    if (scene.sky && invert(back, see)) {
        const int *w = sky.where;
        gl.UseProgram(sky.program), gl.DepthMask(0), gl.Disable(CULL);
        gl.BindBuffer(ARRAY, square), gl.VertexAttribPointer(0, 3, FLOATS, 0, 12, NULL);
        for (U i = 1; i < 4; i++) gl.DisableVertexAttribArray(i);
        U image = image_of(scene.panorama);
        gl.BindTexture(TEX2D, image ? image : white), gl.Uniform1i(w[IMAGE], 0), gl.Uniform1f(w[HAS_IMAGE], image != 0);
        gl.UniformMatrix4fv(w[BACK], 1, 0, back);
        gl.Uniform3f(w[TOP], scene.sky_top[0], scene.sky_top[1], scene.sky_top[2]), gl.Uniform3f(w[LOW], scene.sky_low[0], scene.sky_low[1], scene.sky_low[2]);
        gl.Uniform3f(w[SUN_WAY], scene.sun_way[0], scene.sun_way[1], scene.sun_way[2]), gl.Uniform3f(w[SUN_COLOR], scene.sun_color[0], scene.sun_color[1], scene.sun_color[2]);
        gl.DrawArrays(4, 0, 3);
        for (U i = 1; i < 4; i++) gl.EnableVertexAttribArray(i);
        gl.DepthMask(1), gl.Enable(CULL);
    }
    gl.ActiveTexture(TEX0 + 2), gl.BindTexture(CUBE, scene.probe > 0 && scene.probe <= probe_count ? probes[scene.probe - 1].cube : 0);
    gl.ActiveTexture(TEX0 + 1), gl.BindTexture(TEX2D, shadow_map), gl.ActiveTexture(TEX0);
    prepare(&lit_many, scene.view, scene.projection, spot), prepare(&lit, scene.view, scene.projection, spot);
    return pass(&lit, &lit_many, see, false);
}

/* Pinta todo lo pedido desde `r3_camera`. Entrega cuántas mallas se vieron. */
int64_t r3_render(int64_t id) {
    View *v = view_at(id);
    if (!v || !begin()) return -1;
    ordered = false;
    int64_t seen = paint(v->frame, v->width, v->height, false);
    hand_back();
    return seen;
}

/* Un cubo que guarda lo que se ve alrededor de un lugar. */
int64_t r3_probe(int64_t size) {
    if (!begin()) return 0;
    if (probe_count == PROBES || size < 16 || size > 2048) return fail("hay demasiados reflejos, o su tamaño no va de 16 a 2048"), 0;
    Probe *p = &probes[probe_count];
    *p = (Probe){.size = (int)size};
    gl.GenTextures(1, &p->cube), gl.BindTexture(CUBE, p->cube);
    for (U i = 0; i < 6; i++) gl.TexImage2D(CUBE_FACE + i, 0, 0x8058, p->size, p->size, 0, RGBA, BYTES, NULL);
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
    paint(p->frame, p->size, p->size, true);
    if (face == 5) gl.BindTexture(CUBE, p->cube), gl.GenerateMipmap(CUBE), gl.BindTexture(CUBE, 0);
    hand_back();
}

/* ---- Efectos ---- */

static U effects[64];
static int effect_count;
static int64_t effect_generation;

static const char *EFFECT_VERTEX = "#version 120\nattribute vec3 at; varying vec2 uv; void main() { uv = at.xy * 0.5 + 0.5; gl_Position = vec4(at.xy, 0.0, 1.0); }\n";

int64_t r3_effect(const char *code) {
    if (!begin()) return 0;
    if (effect_generation != generation) effect_count = 0, effect_generation = generation;
    if (effect_count == 64) return fail("hay demasiados efectos; caben 64"), 0;
    U program = build("", EFFECT_VERTEX, code);
    hand_back();
    if (!program) return 0;
    effects[effect_count] = program;
    return generation << 32 | ++effect_count;
}

/* Pinta en la vista `to` la imagen `from` pasada por el efecto. `names` trae los
 * nombres de los valores, separados por espacios, y `values` cuatro números por
 * cada uno. */
bool r3_apply(int64_t id, int64_t from, int64_t second, int64_t to, const char *names, const double *values, int64_t count) {
    View *v = view_at(to);
    int i = (int)(id & 0xFFFFFFFF) - 1;
    if (!v || id >> 32 != generation || i < 0 || i >= effect_count || !begin()) return fail("ese efecto o esa vista ya no existe");
    U image = image_of(from), other = image_of(second), p = effects[i];
    gl.Disable(SCISSOR), gl.Disable(BLENDING), gl.Disable(DEPTH), gl.Disable(CULL);
    gl.BindFramebuffer(FRAMEBUFFER, v->frame), gl.Viewport(0, 0, v->width, v->height);
    gl.UseProgram(p);
    gl.ActiveTexture(TEX0 + 1), gl.BindTexture(TEX2D, other ? other : white), gl.ActiveTexture(TEX0), gl.BindTexture(TEX2D, image ? image : white);
    gl.Uniform1i(gl.GetUniformLocation(p, "image"), 0), gl.Uniform1i(gl.GetUniformLocation(p, "other"), 1);
    gl.Uniform2f(gl.GetUniformLocation(p, "size"), (float)v->width, (float)v->height);
    char name[64];
    for (int64_t k = 0; k * 4 + 3 < count; k++) {
        size_t n = strcspn(names, " ");
        if (n && n < sizeof name) {
            memcpy(name, names, n), name[n] = 0;
            const double *q = values + k * 4;
            int where = gl.GetUniformLocation(p, name);
            /* No se sabe de cuántos números es: el que no calza da un error que se
             * descarta. */
            gl.Uniform1f(where, (float)q[0]), gl.Uniform2f(where, (float)q[0], (float)q[1]);
            gl.Uniform3f(where, (float)q[0], (float)q[1], (float)q[2]), gl.Uniform4f(where, (float)q[0], (float)q[1], (float)q[2], (float)q[3]);
        }
        names += n;
        while (*names == ' ') names++;
    }
    while (gl.GetError()) {}
    gl.EnableVertexAttribArray(0), gl.BindBuffer(ARRAY, square), gl.VertexAttribPointer(0, 3, FLOATS, 0, 12, NULL);
    gl.DrawArrays(4, 0, 3);
    hand_back();
    return true;
}
