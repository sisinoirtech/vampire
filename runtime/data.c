/* Guardar un valor como JSON y leerlo. El compilador escribe una función de cada
 * clase por tipo, y estas son las que comparten. */
struct VpRead { const char *p, *end; VpText *problem; int depth; };

static void wr_i(VpText **out, int64_t v) { show_i(out, v); }
static void wr_y(VpText **out, uint8_t v) { show_i(out, v); }
static void wr_b(VpText **out, bool v) { show_b(out, v); }
static void wr_u(VpText **out, char v) { (void)v, vp_puts(out, "null"); }
/* JSON no tiene infinito ni "no es un número": van como texto. */
static void wr_f(VpText **out, double v) {
    if (v - v != 0) vp_puts(out, v != v ? "\"nan\"" : v < 0 ? "\"-inf\"" : "\"inf\"");
    else show_f(out, v);
}
static void wr_h(VpText **out, float v) {
    if (v - v != 0) wr_f(out, v);
    else show_h(out, v);
}
static void vd_quote(VpText **out, const char *s, int64_t n) {
    static const char hex[] = "0123456789abcdef";
    vp_put(out, "\"", 1);
    int64_t from = 0;
    for (int64_t i = 0; i <= n; i++) {
        unsigned char c = i < n ? (unsigned char)s[i] : 0;
        if (i < n && c >= 32 && c != '"' && c != '\\') continue;
        if (i > from) vp_put(out, s + from, i - from);
        from = i + 1;
        if (i == n) break;
        char u[6] = {'\\', 'u', '0', '0', hex[c >> 4], hex[c & 15]};
        if (c == '"') vp_puts(out, "\\\"");
        else if (c == '\\') vp_puts(out, "\\\\");
        else if (c == '\n') vp_puts(out, "\\n");
        else vp_put(out, u, 6);
    }
    vp_put(out, "\"", 1);
}
static void wr_t(VpText **out, VpText *v) { vd_quote(out, v->data, v->len); }

/* ---- Leer ---- */

static bool vd_bad(struct VpRead *r, const char *a, const char *b, const char *c) {
    if (r->problem) return false;
    r->problem = vp_text_new("", 0);
    vp_puts(&r->problem, a), vp_puts(&r->problem, b), vp_puts(&r->problem, c);
    return false;
}
/* Lo que sigue, sin los espacios, o 0 al final. */
static char vd_peek(struct VpRead *r) {
    while (r->p < r->end && (*r->p == ' ' || *r->p == '\n' || *r->p == '\t' || *r->p == '\r')) r->p++;
    return r->p < r->end ? *r->p : 0;
}
static bool vd_eat(struct VpRead *r, char c) { return vd_peek(r) == c && c ? (r->p++, true) : false; }
static bool vd_word(struct VpRead *r, const char *w) {
    vd_peek(r);
    int64_t n = (int64_t)strlen(w);
    if (r->end - r->p < n || memcmp(r->p, w, (size_t)n) != 0) return false;
    return r->p += n, true;
}
static bool vd_open(struct VpRead *r, char c) {
    char s[2] = {c, 0};
    if (r->depth++ > 400) return vd_bad(r, "los datos tienen demasiados niveles", "", "");
    return vd_eat(r, c) || vd_bad(r, "se esperaba `", s, "`");
}
/* Si viene otro elemento de una lista. `first` empieza en verdadero. */
static bool vd_more(struct VpRead *r, bool *first, char close) {
    char s[2] = {close, 0};
    if (r->problem) return false;
    if (vd_eat(r, close)) return r->depth--, false;
    if (!*first && !vd_eat(r, ',')) return vd_bad(r, "falta `,` o `", s, "`");
    return *first = false, true;
}
static int vd_hex(struct VpRead *r) {
    int n = 0;
    for (int i = 0; i < 4; i++, r->p++) {
        char c = r->p < r->end ? *r->p : 0;
        int d = c >= '0' && c <= '9' ? c - '0' : c >= 'a' && c <= 'f' ? c - 'a' + 10 : c >= 'A' && c <= 'F' ? c - 'A' + 10 : -1;
        if (d < 0) return -1;
        n = n * 16 + d;
    }
    return n;
}
static bool rd_t(struct VpRead *r, VpText **out) {
    if (!vd_eat(r, '"')) return vd_bad(r, "se esperaba un texto", "", "");
    VpText *t = vp_text_new("", 0);
    for (;;) {
        const char *from = r->p;
        while (r->p < r->end && *r->p != '"' && *r->p != '\\') r->p++;
        if (r->p > from) vp_put(&t, from, r->p - from);
        if (r->p >= r->end) break;
        if (*r->p++ == '"') return *out = t, true;
        char c = r->p < r->end ? *r->p++ : 0;
        if (c == 'u') {
            int n = vd_hex(r);
            /* Las letras grandes vienen en dos partes. */
            if (n >= 0xD800 && n < 0xDC00 && r->end - r->p > 6 && r->p[0] == '\\' && r->p[1] == 'u') {
                r->p += 2;
                int low = vd_hex(r);
                n = low >= 0xDC00 && low < 0xE000 ? 0x10000 + ((n - 0xD800) << 10) + (low - 0xDC00) : -1;
            }
            if (n < 0 || (n >= 0xD800 && n < 0xE000)) break;
            vp_put_code(&t, n);
            continue;
        }
        char x = c == 'n' ? '\n' : c == 't' ? '\t' : c == 'r' ? '\r' : c == 'b' ? '\b' : c == 'f' ? '\f' : c;
        if (!c || (x == c && c != '"' && c != '\\' && c != '/')) break;
        vp_put(&t, &x, 1);
    }
    drop_t(t);
    return vd_bad(r, "un texto no termina o tiene una letra que no se entiende", "", "");
}
static bool rd_f(struct VpRead *r, double *out) {
    if (vd_word(r, "\"nan\"")) return *out = 0.0 / 0.0, true;
    if (vd_word(r, "\"inf\"")) return *out = 1.0 / 0.0, true;
    if (vd_word(r, "\"-inf\"")) return *out = -1.0 / 0.0, true;
    vd_peek(r);
    const char *from = r->p;
    while (r->p < r->end && ((*r->p >= '0' && *r->p <= '9') || *r->p == '-' || *r->p == '+' || *r->p == '.' || *r->p == 'e' || *r->p == 'E')) r->p++;
    return (r->p > from && vp_text_to_float(vp_text_new(from, r->p - from), out)) || vd_bad(r, "se esperaba un número", "", "");
}
static bool rd_i(struct VpRead *r, int64_t *out) {
    vd_peek(r);
    const char *from = r->p;
    while (r->p < r->end && ((*r->p >= '0' && *r->p <= '9') || *r->p == '-')) r->p++;
    char next = r->p < r->end ? *r->p : 0;
    if (r->p > from && next != '.' && next != 'e' && next != 'E' && vp_text_to_int(vp_text_new(from, r->p - from), out)) return true;
    /* `5.0` también es un entero. */
    double v;
    r->p = from;
    if (r->p < r->end && rd_f(r, &v) && vp_float_to_int(v, out) && (double)*out == v) return true;
    return vd_bad(r, "se esperaba un número entero", "", "");
}
static bool rd_y(struct VpRead *r, uint8_t *out) {
    int64_t n;
    if (!rd_i(r, &n)) return false;
    return n >= 0 && n < 256 ? (*out = (uint8_t)n, true) : vd_bad(r, "un `byte` va de 0 a 255", "", "");
}
static bool rd_h(struct VpRead *r, float *out) {
    double v;
    return rd_f(r, &v) ? (*out = (float)v, true) : false;
}
static bool rd_b(struct VpRead *r, bool *out) {
    if (vd_word(r, "true")) return *out = true;
    if (vd_word(r, "false")) return *out = false, true;
    return vd_bad(r, "se esperaba `true` o `false`", "", "");
}
static bool rd_u(struct VpRead *r, char *out) { return *out = 0, vd_word(r, "null") || vd_bad(r, "se esperaba `null`", "", ""); }

/* Pasa por encima de un valor que no se usa. */
static bool vd_skip(struct VpRead *r) {
    char c = vd_peek(r);
    if (c == '"') {
        VpText *t;
        return rd_t(r, &t) ? (drop_t(t), true) : false;
    }
    if (c == '[' || c == '{') {
        bool first = true;
        if (!vd_open(r, c)) return false;
        while (vd_more(r, &first, c == '[' ? ']' : '}')) {
            if (c == '{' && (!vd_skip(r) || (!vd_eat(r, ':') && !vd_bad(r, "falta `:`", "", "")))) return false;
            if (!vd_skip(r)) return false;
        }
        return !r->problem;
    }
    double v;
    return vd_word(r, "null") || vd_word(r, "true") || vd_word(r, "false") || rd_f(r, &v);
}
/* La clave de un par, tal como está escrita. */
static bool vd_key(struct VpRead *r, VpText **key) {
    if (!rd_t(r, key)) return false;
    if (vd_eat(r, ':')) return true;
    return drop_t(*key), vd_bad(r, "falta `:`", "", "");
}
static bool vd_is(VpText *t, const char *name) { return t->len == (int64_t)strlen(name) && memcmp(t->data, name, (size_t)t->len) == 0; }
