/* Lista de elementos de tipo T. El compilador escribe una copia por cada tipo:
 * @ es el nombre de la lista, # el del elemento y T su tipo en C. */
struct @ { int64_t rc, len, cap; T *data; };

static struct @ *new_@(int64_t cap) {
    struct @ *l = vp_realloc(NULL, 1, sizeof *l, 0);
    l->rc = 1, l->len = 0, l->cap = cap;
    l->data = cap ? vp_realloc(NULL, cap, sizeof(T), 0) : NULL;
    return l;
}
static struct @ *retain_@(struct @ *l) { l->rc++; return l; }
static void drop_@(struct @ *l) {
    if (--l->rc) return;
    for (int64_t i = 0; i < l->len; i++) drop_#(l->data[i]);
    free(l->data), free(l);
}
static struct @ *part_@(struct @ *l, int64_t from, int64_t to) {
    struct @ *r = new_@(to - from);
    for (int64_t i = from; i < to; i++) r->data[r->len++] = retain_#(l->data[i]);
    return r;
}
/* Deja en `*p` una lista que nadie más usa, copiándola si hace falta. */
static struct @ *own_@(struct @ **p) {
    struct @ *l = *p;
    if (l->rc > 1) *p = part_@(l, 0, l->len), l->rc--;
    return *p;
}
static void add_@(struct @ *l, T v) {
    if (l->len == l->cap) {
        l->cap = l->cap ? l->cap * 2 : 4;
        l->data = vp_realloc(l->data, l->cap, sizeof(T), 0);
    }
    l->data[l->len++] = v;
}
static inline T *at_@(struct @ *l, int64_t i, const char *at) {
    if (__builtin_expect((uint64_t)i >= (uint64_t)l->len, 0))
        vp_fail(at, "la posición %lld no existe en una lista de largo %lld", (long long)i, (long long)l->len);
    return &l->data[i];
}
static T remove_@(struct @ **p, int64_t i, const char *at) {
    struct @ *l = own_@(p);
    T v = *at_@(l, i, at);
    l->len--;
    memmove(l->data + i, l->data + i + 1, (l->len - i) * sizeof(T));
    return v;
}
static struct @ *sum_@(struct @ *a, struct @ *b) {
    own_@(&a);
    int64_t n = b->len;
    for (int64_t i = 0; i < n; i++) add_@(a, retain_#(b->data[i]));
    drop_@(b);
    return a;
}
static struct @ *slice_@(struct @ *l, int64_t from, int64_t to, const char *at) {
    if (from < 0 || to < from || to > l->len)
        vp_fail(at, "el tramo %lld a %lld no existe en una lista de largo %lld", (long long)from, (long long)to, (long long)l->len);
    struct @ *r = part_@(l, from, to);
    drop_@(l);
    return r;
}
static bool contains_@(struct @ *l, T v) {
    bool r = false;
    for (int64_t i = 0; i < l->len && !r; i++) r = eq_#(l->data[i], v);
    drop_@(l), drop_#(v);
    return r;
}
static int64_t len_@(struct @ *l) { int64_t n = l->len; drop_@(l); return n; }
static bool eq_@(struct @ *a, struct @ *b) {
    if (a == b) return true;
    if (a->len != b->len) return false;
    for (int64_t i = 0; i < a->len; i++) if (!eq_#(a->data[i], b->data[i])) return false;
    return true;
}
static void show_@(VpText **out, struct @ *l) {
    vp_put(out, "[", 1);
    for (int64_t i = 0; i < l->len; i++) {
        if (i) vp_put(out, ", ", 2);
        show_#(out, l->data[i]);
    }
    vp_put(out, "]", 1);
}
