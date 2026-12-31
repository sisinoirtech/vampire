/* Funciones que usan `list[int]`. */
static struct Li *vp_text_codes(VpText *t) {
    struct Li *l = new_Li(0);
    for (int64_t i = 0; i < t->len;) add_Li(l, vp_code(t->data, &i));
    drop_t(t);
    return l;
}
static struct Li *vp_text_bytes(VpText *t) {
    struct Li *l = new_Li(t->len);
    for (int64_t i = 0; i < t->len; i++) l->data[l->len++] = (unsigned char)t->data[i];
    drop_t(t);
    return l;
}
static VpText *vp_list_to_text(struct Li *l, const char *at) {
    VpText *t = vp_text_new("", 0);
    for (int64_t i = 0; i < l->len; i++) {
        int64_t c = l->data[i];
        if (c < 0 || c > 0x10FFFF || (c >= 0xD800 && c <= 0xDFFF)) vp_fail(at, "ninguna letra tiene el número %lld", (long long)c);
        vp_put_code(&t, c);
    }
    drop_Li(l);
    return t;
}
static VpText *vp_list_raw(struct Li *l, const char *at) {
    VpText *t = vp_text_new("", 0);
    for (int64_t i = 0; i < l->len; i++) {
        if (l->data[i] < 0 || l->data[i] > 255) vp_fail(at, "%lld no es un byte: van de 0 a 255", (long long)l->data[i]);
        char c = (char)l->data[i];
        vp_put(&t, &c, 1);
    }
    drop_Li(l);
    return t;
}
