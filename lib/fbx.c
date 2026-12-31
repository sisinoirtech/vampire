/* Modelos FBX: los lee ufbx, y aquí se ordenan como los usa `model3d`. */
#ifdef __clang__
#pragma clang diagnostic ignored "-Wunused-function"
#endif
#include "asset.h"
#define UFBX_NO_SUBDIVISION
#define UFBX_NO_TESSELLATION
#define UFBX_NO_SCENE_EVALUATION
#define UFBX_NO_GEOMETRY_CACHE
#include "third_party/ufbx.h"
#include "third_party/ufbx_code.h"
#include <stdio.h>

typedef struct {
    float p[3], n[3], uv[2], c[4], joints[4], weights[4], from;
} Corner;
typedef struct {
    ufbx_mesh *mesh;
    ufbx_mesh_part *part;
    int64_t material, skin;
} Piece;
typedef struct {
    ufbx_scene *scene;
    Piece *pieces;
    int64_t piece_count;
    /* La parte abierta. */
    Corner *corners;
    uint32_t *order;
    int64_t corner_count, order_count, open;
    ufbx_baked_anim *motion;
    int64_t clip;
} File;

static char problem[400];
const char *fbx_problem(void) { return problem; }

void *fbx_open(const char *path) {
    ufbx_load_opts o = {0};
    ufbx_error e;
    o.target_axes = ufbx_axes_right_handed_y_up;
    o.target_unit_meters = 1;
    o.space_conversion = UFBX_SPACE_CONVERSION_MODIFY_GEOMETRY;
    o.generate_missing_normals = true;
    o.geometry_transform_handling = UFBX_GEOMETRY_TRANSFORM_HANDLING_HELPER_NODES;
    o.inherit_mode_handling = UFBX_INHERIT_MODE_HANDLING_HELPER_NODES;
    o.clean_skin_weights = true;
    o.filename.data = path, o.filename.length = strlen(path);
    size_t len = 0;
    uint8_t *data = asset_read(path, &len);
    if (!data) return snprintf(problem, sizeof problem, "no se pudo leer `%s`: no existe", path), NULL;
    ufbx_scene *s = ufbx_load_memory(data, len, &o, &e);
    free(data);
    if (!s) return snprintf(problem, sizeof problem, "no se pudo leer `%s`: %s", path, e.description.data), NULL;
    File *f = calloc(1, sizeof *f);
    size_t count = 0;
    for (size_t i = 0; i < s->meshes.count; i++) count += s->meshes.data[i]->material_parts.count;
    f->scene = s, f->open = -1, f->clip = -1, f->pieces = calloc(count + 1, sizeof *f->pieces);
    for (size_t i = 0; i < s->meshes.count; i++) {
        ufbx_mesh *m = s->meshes.data[i];
        for (size_t k = 0; k < m->material_parts.count; k++) {
            if (!m->material_parts.data[k].num_triangles) continue;
            Piece *p = &f->pieces[f->piece_count++];
            p->mesh = m, p->part = &m->material_parts.data[k];
            p->material = k < m->materials.count && m->materials.data[k] ? (int64_t)m->materials.data[k]->typed_id : -1;
            p->skin = m->skin_deformers.count ? (int64_t)m->skin_deformers.data[0]->typed_id : -1;
        }
    }
    return f;
}
static void shut(File *f) {
    free(f->corners), free(f->order), f->corners = NULL, f->order = NULL, f->open = -1;
}
void fbx_free(void *file) {
    File *f = file;
    shut(f), ufbx_free_baked_anim(f->motion), ufbx_free_scene(f->scene), free(f->pieces), free(f);
}

/* 0 nodos, 1 partes, 2 esqueletos, 3 animaciones y 4 materiales. */
int64_t fbx_count(void *file, int64_t what) {
    File *f = file;
    ufbx_scene *s = f->scene;
    return what == 0 ? (int64_t)s->nodes.count : what == 1 ? f->piece_count : what == 2 ? (int64_t)s->skin_deformers.count : what == 3 ? (int64_t)s->anim_stacks.count : (int64_t)s->materials.count;
}
/* 0 nodo, 1 animación, 2 dibujo de un material y 3 su relieve. */
const char *fbx_name(void *file, int64_t what, int64_t i) {
    ufbx_scene *s = ((File *)file)->scene;
    if (what == 0) return s->nodes.data[i]->name.data;
    if (what == 1) return s->anim_stacks.data[i]->name.data;
    ufbx_texture *t = what == 2 ? s->materials.data[i]->pbr.base_color.texture : s->materials.data[i]->pbr.normal_map.texture;
    return t ? t->relative_filename.length ? t->relative_filename.data : t->filename.data : "";
}
/* El dibujo que viene adentro del archivo, si viene. */
int64_t fbx_inside(void *file, int64_t material, bool relief) {
    ufbx_material *m = ((File *)file)->scene->materials.data[material];
    ufbx_texture *t = relief ? m->pbr.normal_map.texture : m->pbr.base_color.texture;
    return t ? (int64_t)t->content.size : 0;
}
int64_t fbx_inside_at(void *file, int64_t material, bool relief, int64_t i) {
    ufbx_material *m = ((File *)file)->scene->materials.data[material];
    return ((const uint8_t *)(relief ? m->pbr.normal_map.texture : m->pbr.base_color.texture)->content.data)[i];
}
/* 0 a 9 lugar, giro y tamaño; 10 su padre. */
double fbx_node(void *file, int64_t i, int64_t k) {
    ufbx_node *n = ((File *)file)->scene->nodes.data[i];
    ufbx_transform t = n->local_transform;
    return k < 3 ? t.translation.v[k] : k < 7 ? t.rotation.v[k - 3] : k < 10 ? t.scale.v[k - 7] : n->parent ? (double)n->parent->typed_id : -1;
}
/* 0 en qué nodo de la lista `turn` va; -1 al terminar. 1 el material y 2 el esqueleto. */
int64_t fbx_piece(void *file, int64_t i, int64_t what, int64_t turn) {
    Piece *p = &((File *)file)->pieces[i];
    if (what == 1) return p->material;
    if (what == 2) return p->skin;
    return turn < (int64_t)p->mesh->instances.count ? p->mesh->instances.data[turn]->typed_id : (int64_t)-1;
}
/* 0 a 3 color y opacidad, 4 aspereza, 5 metal, 6 a 8 brillo propio y 9 si se ve por los dos lados. */
double fbx_material(void *file, int64_t i, int64_t k) {
    ufbx_material *m = ((File *)file)->scene->materials.data[i];
    ufbx_material_map *base = &m->pbr.base_color, *much = &m->pbr.base_factor;
    double by = much->has_value ? much->value_real : 1;
    if (k < 3) return base->texture ? 1 : base->has_value ? base->value_vec4.v[k] * by : 0.8;
    if (k == 3) return m->pbr.opacity.has_value ? m->pbr.opacity.value_real : 1;
    if (k == 4) return m->pbr.roughness.has_value ? m->pbr.roughness.value_real : 0.8;
    if (k == 5) return m->pbr.metalness.has_value ? m->pbr.metalness.value_real : 0;
    if (k < 9) return m->pbr.emission_color.has_value ? m->pbr.emission_color.value_vec4.v[k - 6] * (m->pbr.emission_factor.has_value ? m->pbr.emission_factor.value_real : 1) : 0;
    return m->features.double_sided.enabled;
}

/* Abre una parte: junta las esquinas iguales. Entrega cuántas quedan. */
int64_t fbx_mesh(void *file, int64_t i) {
    File *f = file;
    if (f->open == i) return f->corner_count;
    shut(f);
    Piece *p = &f->pieces[i];
    ufbx_mesh *m = p->mesh;
    size_t room = m->max_face_triangles * 3, n = 0;
    uint32_t *three = malloc((room + 1) * sizeof *three);
    f->corners = calloc(p->part->num_triangles * 3 + 1, sizeof *f->corners);
    f->order = calloc(p->part->num_triangles * 3 + 1, sizeof *f->order);
    ufbx_skin_deformer *skin = m->skin_deformers.count ? m->skin_deformers.data[0] : NULL;
    for (size_t k = 0; k < p->part->face_indices.count; k++) {
        uint32_t t = ufbx_triangulate_face(three, room, m, m->faces.data[p->part->face_indices.data[k]]);
        for (uint32_t c = 0; c < t * 3; c++) {
            uint32_t at = three[c], point = m->vertex_indices.data[at];
            Corner *v = &f->corners[n++];
            ufbx_vec3 q = ufbx_get_vertex_vec3(&m->vertex_position, at), u = m->vertex_normal.exists ? ufbx_get_vertex_vec3(&m->vertex_normal, at) : (ufbx_vec3){{0, 1, 0}};
            for (int e = 0; e < 3; e++) v->p[e] = (float)q.v[e], v->n[e] = (float)u.v[e];
            if (m->vertex_uv.exists) {
                ufbx_vec2 w = ufbx_get_vertex_vec2(&m->vertex_uv, at);
                v->uv[0] = (float)w.x, v->uv[1] = 1 - (float)w.y;
            }
            ufbx_vec4 dye = m->vertex_color.exists ? ufbx_get_vertex_vec4(&m->vertex_color, at) : (ufbx_vec4){{1, 1, 1, 1}};
            for (int e = 0; e < 4; e++) v->c[e] = (float)dye.v[e];
            v->from = (float)point;
            if (skin && point < skin->vertices.count) {
                ufbx_skin_vertex s = skin->vertices.data[point];
                float whole = 0;
                /* Vienen de mayor a menor: con los cuatro primeros alcanza. */
                for (uint32_t e = 0; e < s.num_weights && e < 4; e++) {
                    ufbx_skin_weight w = skin->weights.data[s.weight_begin + e];
                    v->joints[e] = (float)w.cluster_index, v->weights[e] = (float)w.weight, whole += (float)w.weight;
                }
                if (whole > 0) for (int e = 0; e < 4; e++) v->weights[e] /= whole;
                else v->weights[0] = 1;
            }
        }
    }
    free(three);
    ufbx_vertex_stream stream = {f->corners, n, sizeof *f->corners};
    f->order_count = (int64_t)n, f->corner_count = (int64_t)ufbx_generate_indices(&stream, 1, f->order, n, NULL, NULL), f->open = i;
    return f->corner_count;
}
/* De cada esquina: 0 a 2 lugar, 3 a 5 normal, 6 y 7 dibujo, 8 a 11 color, 12 a 15 huesos y 16 a 19 sus pesos. */
double fbx_corner(void *file, int64_t i, int64_t k) { return ((const float *)&((File *)file)->corners[i])[k]; }
int64_t fbx_order(void *file, int64_t i) { File *f = file; return i < 0 ? f->order_count : f->order[i]; }

/* Las formas a las que cambia la parte abierta. */
static ufbx_blend_channel *channel(File *f, int64_t piece, int64_t i) {
    ufbx_mesh *m = f->pieces[piece].mesh;
    for (size_t d = 0; d < m->blend_deformers.count; d++) {
        ufbx_blend_deformer *b = m->blend_deformers.data[d];
        if (i < (int64_t)b->channels.count) return b->channels.data[i];
        i -= (int64_t)b->channels.count;
    }
    return NULL;
}
const char *fbx_shape(void *file, int64_t piece, int64_t i) {
    ufbx_blend_channel *c = channel(file, piece, i);
    return c ? c->name.data : NULL;
}
double fbx_shape_at(void *file, int64_t piece, int64_t i, int64_t corner, int64_t k) {
    static ufbx_blend_shape *last;
    static uint32_t at, spot;
    File *f = file;
    ufbx_blend_channel *c = channel(f, piece, i);
    if (!c || !c->target_shape) return 0;
    uint32_t point = (uint32_t)f->corners[corner].from;
    if (last != c->target_shape || at != point || k == 0) last = c->target_shape, at = point, spot = ufbx_get_blend_shape_offset_index(last, point);
    return spot != UFBX_NO_INDEX && spot < last->num_offsets ? last->position_offsets.data[spot].v[k] : 0;
}

/* Un esqueleto: con `k` en -1, qué nodo es cada hueso; de 0 a 11, su matriz por filas. */
double fbx_bone(void *file, int64_t skin, int64_t i, int64_t k) {
    ufbx_skin_deformer *s = ((File *)file)->scene->skin_deformers.data[skin];
    if (i < 0) return (double)s->clusters.count;
    ufbx_skin_cluster *c = s->clusters.data[i];
    if (k < 0) return c->bone_node ? (double)c->bone_node->typed_id : -1;
    return c->geometry_to_bone.cols[k % 4].v[k / 4];
}

/* Una animación. Entrega cuántos segundos dura, o -1. */
double fbx_clip(void *file, int64_t i) {
    File *f = file;
    ufbx_error e;
    ufbx_free_baked_anim(f->motion);
    ufbx_bake_opts o = {0};
    o.trim_start_time = true;
    f->clip = i, f->motion = ufbx_bake_anim(f->scene, f->scene->anim_stacks.data[i]->anim, &o, &e);
    return f->motion ? f->motion->playback_duration : -1;
}
/* `track` es de 0 a 2: lugar, giro y tamaño. Con `k` en -2 cuántos nodos hay, con -1 qué nodo es,
 * con 0 cuántos momentos, y de 1 en adelante el momento y sus cuatro valores. */
double fbx_key(void *file, int64_t node, int64_t track, int64_t at, int64_t k) {
    ufbx_baked_anim *m = ((File *)file)->motion;
    if (k == -2) return (double)m->nodes.count;
    ufbx_baked_node *n = &m->nodes.data[node];
    if (k == -1) return n->typed_id;
    if (track == 1) {
        if (k == 0) return (double)n->rotation_keys.count;
        return k == 1 ? n->rotation_keys.data[at].time : n->rotation_keys.data[at].value.v[k - 2];
    }
    ufbx_baked_vec3_list *l = track ? &n->scale_keys : &n->translation_keys;
    if (k == 0) return (double)l->count;
    return k == 1 ? l->data[at].time : k < 5 ? l->data[at].value.v[k - 2] : 0;
}
/* Cuánto se aplica una forma en un momento de la animación abierta. */
double fbx_shape_in(void *file, int64_t piece, int64_t i, double time) {
    File *f = file;
    ufbx_blend_channel *c = channel(f, piece, i);
    ufbx_anim_stack *s = f->scene->anim_stacks.data[f->clip];
    return c ? ufbx_evaluate_blend_weight(s->anim, c, s->time_begin + time) : 0;
}
