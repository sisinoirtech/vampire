/* Funciones que usan `list[text]`. */
static struct Lt *vp_text_split(VpText *t, VpText *by, const char *at) {
    if (by->len == 0) vp_fail(at, "`split` necesita un separador; para separar letras usa `.chars()`");
    struct Lt *l = new_Lt(0);
    int64_t i = 0, end;
    while ((end = vp_find(t, by, i)) >= 0) {
        add_Lt(l, vp_text_new(t->data + i, end - i));
        i = end + by->len;
    }
    add_Lt(l, vp_text_new(t->data + i, t->len - i));
    drop_t(t), drop_t(by);
    return l;
}
static struct Lt *vp_text_chars(VpText *t) {
    struct Lt *l = new_Lt(0);
    for (int64_t i = 0, n; i < t->len; i += n) {
        n = vp_char_size(t->data, t->len, i);
        add_Lt(l, vp_text_new(t->data + i, n));
    }
    drop_t(t);
    return l;
}
static VpText *vp_list_join(struct Lt *l, VpText *sep) {
    VpText *r = vp_text_new("", 0);
    for (int64_t i = 0; i < l->len; i++) {
        if (i) vp_put(&r, sep->data, sep->len);
        vp_put(&r, l->data[i]->data, l->data[i]->len);
    }
    drop_Lt(l), drop_t(sep);
    return r;
}
static struct Lt *vp_args(void) {
    struct Lt *l = new_Lt(0);
    for (int i = 1; i < vp_argc; i++) add_Lt(l, vp_text_clean(vp_argv[i], (int64_t)strlen(vp_argv[i])));
    return l;
}
static struct Lt *vp_names(VpText *t) {
    if (t->len) return vp_text_split(t, vp_text_new("/", 1), "");
    drop_t(t);
    return new_Lt(0);
}
