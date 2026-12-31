/* Diccionario que recuerda el orden en que se agregaron las claves. El
 * compilador escribe una copia por cada tipo: @ es el nombre del diccionario,
 * KEY y VAL los tipos en C, y $k, $v y $o los nombres de la clave, del valor y
 * del valor opcional.
 *
 * Los pares van uno tras otro en `items`. `slots` es una tabla de dispersión
 * que guarda la posición del par más uno, o cero si está libre. Al quitar un
 * par queda su hueco, que desaparece la próxima vez que la tabla se rehace. */
struct item_@ { uint64_t hash; bool live; KEY k; VAL v; };
struct @ { int64_t rc, len, used, size; struct item_@ *items; int64_t *slots; };

/* Hay `size` lugares en la tabla, potencia de dos, y la mitad de pares. */
static struct @ *new_@(int64_t want) {
    struct @ *d = vp_get(sizeof *d);
    int64_t size = want ? 8 : 0;
    while (size / 2 < want) size *= 2;
    d->rc = 1, d->len = d->used = 0, d->size = size;
    d->items = size ? vp_get(vp_bytes(size / 2, sizeof *d->items, 0)) : NULL;
    d->slots = size ? vp_get(vp_bytes(size, sizeof *d->slots, 0)) : NULL;
    if (size) memset(d->slots, 0, size * sizeof *d->slots);
    return d;
}
/* Suelta la memoria del diccionario, no sus pares. */
static void free_@(struct @ *d) {
    vp_give(d->items, d->size / 2 * sizeof *d->items);
    vp_give(d->slots, d->size * sizeof *d->slots);
    vp_give(d, sizeof *d);
}
static struct @ *retain_@(struct @ *d) { d->rc++; return d; }
static void drop_@(struct @ *d) {
    if (--d->rc) return;
    for (int64_t i = 0; i < d->used; i++)
        if (d->items[i].live) drop_$k(d->items[i].k), drop_$v(d->items[i].v);
    free_@(d);
}
/* No consume la clave. */
static struct item_@ *find_@(struct @ *d, KEY k, uint64_t hash) {
    if (!d->len) return NULL;
    for (uint64_t mask = d->size - 1, s = hash & mask; d->slots[s]; s = (s + 1) & mask) {
        struct item_@ *e = &d->items[d->slots[s] - 1];
        if (e->hash == hash && e->live && eq_$k(e->k, k)) return e;
    }
    return NULL;
}
/* Agrega un par que no está, con lugar ya reservado. */
static void add_@(struct @ *d, KEY k, VAL v, uint64_t hash) {
    uint64_t mask = d->size - 1, s = hash & mask;
    while (d->slots[s]) s = (s + 1) & mask;
    d->items[d->used] = (struct item_@){ .hash = hash, .live = true, .k = k, .v = v };
    d->slots[s] = ++d->used;
    d->len++;
}
/* Deja en `*p` un diccionario que nadie más usa. */
static struct @ *own_@(struct @ **p) {
    struct @ *d = *p;
    if (d->rc == 1) return d;
    struct @ *r = new_@(d->len);
    for (int64_t i = 0; i < d->used; i++) {
        struct item_@ *e = &d->items[i];
        if (e->live) add_@(r, retain_$k(e->k), retain_$v(e->v), e->hash);
    }
    d->rc--;
    return *p = r;
}
static void put_@(struct @ **p, KEY k, VAL v) {
    struct @ *d = own_@(p);
    uint64_t hash = hash_$k(vp_seed, k);
    struct item_@ *e = find_@(d, k, hash);
    if (e) {
        VAL old = e->v;
        e->v = v;
        drop_$k(k), drop_$v(old);
        return;
    }
    if (d->used == d->size / 2) {
        struct @ *r = new_@(d->len < 4 ? 4 : d->len + d->len / 2);
        for (int64_t i = 0; i < d->used; i++)
            if (d->items[i].live) add_@(r, d->items[i].k, d->items[i].v, d->items[i].hash);
        free_@(d);
        *p = d = r;
    }
    add_@(d, k, v, hash);
}
static struct $o get_@(struct @ *d, KEY k) {
    struct item_@ *e = find_@(d, k, hash_$k(vp_seed, k));
    struct $o r = { .has = false };
    if (e) r.has = true, r.v = retain_$v(e->v);
    drop_$k(k), drop_@(d);
    return r;
}
static bool contains_@(struct @ *d, KEY k) {
    bool r = find_@(d, k, hash_$k(vp_seed, k)) != NULL;
    drop_$k(k), drop_@(d);
    return r;
}
/* Un valor que se va a cambiar en su lugar; la clave tiene que existir. */
static VAL *at_@(struct @ *d, KEY k, const char *at) {
    struct item_@ *e = find_@(d, k, hash_$k(vp_seed, k));
    if (!e) {
        VpText *t = vp_text_new("", 0);
        show_$k(&t, k);
        vp_fail(at, "la clave %.*s no existe en el diccionario", (int)t->len, t->data);
    }
    drop_$k(k);
    return &e->v;
}
static struct $o remove_@(struct @ **p, KEY k) {
    struct @ *d = own_@(p);
    struct item_@ *e = find_@(d, k, hash_$k(vp_seed, k));
    struct $o r = { .has = false };
    if (e) {
        r.has = true, r.v = e->v;
        drop_$k(e->k);
        e->live = false, d->len--;
    }
    drop_$k(k);
    return r;
}
static struct L$k *keys_@(struct @ *d) {
    struct L$k *l = new_L$k(d->len);
    for (int64_t i = 0; i < d->used; i++)
        if (d->items[i].live) add_L$k(l, retain_$k(d->items[i].k));
    drop_@(d);
    return l;
}
static struct L$v *values_@(struct @ *d) {
    struct L$v *l = new_L$v(d->len);
    for (int64_t i = 0; i < d->used; i++)
        if (d->items[i].live) add_L$v(l, retain_$v(d->items[i].v));
    drop_@(d);
    return l;
}
/* Dos diccionarios son iguales si tienen los mismos pares, en cualquier orden. */
static bool eq_@(struct @ *a, struct @ *b) {
    if (a == b) return true;
    if (a->len != b->len) return false;
    for (int64_t i = 0; i < a->used; i++) {
        struct item_@ *e = &a->items[i];
        if (!e->live) continue;
        struct item_@ *f = find_@(b, e->k, e->hash);
        if (!f || !eq_$v(e->v, f->v)) return false;
    }
    return true;
}
static void show_@(VpText **out, struct @ *d) {
    vp_put(out, "[", 1);
    bool first = true;
    for (int64_t i = 0; i < d->used; i++) {
        if (!d->items[i].live) continue;
        if (!first) vp_put(out, ", ", 2);
        first = false;
        show_$k(out, d->items[i].k);
        vp_put(out, ": ", 2);
        show_$v(out, d->items[i].v);
    }
    vp_put(out, "]", 1);
}
/* Solo en los programas con tareas: otra igual que no comparte nada. */
static struct @ *copy_@(struct @ *d) {
    struct @ *r = new_@(d->len);
    for (int64_t i = 0; i < d->used; i++) {
        struct item_@ *e = &d->items[i];
        if (e->live) add_@(r, copy_$k(e->k), copy_$v(e->v), e->hash);
    }
    return r;
}
