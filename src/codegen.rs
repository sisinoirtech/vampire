//! Traduce el programa revisado a C.
//!
//! Cada expresión se escribe como una serie de instrucciones que dejan su valor
//! en una variable temporal. Así el orden de evaluación es siempre el que se
//! lee, y cada valor tiene un dueño claro que lo consume o lo libera.

use crate::ast::BinOp;
use crate::diag::{Source, Span};
use crate::typed::*;
use std::collections::BTreeSet;
use std::fmt::Write;

macro_rules! put {
    ($g:expr, $($arg:tt)*) => {{ writeln!($g.out, $($arg)*).unwrap(); }};
}

struct Gen<'a> {
    p: &'a Program,
    sources: &'a [Source],
    out: String,
    /// Textos fijos del programa.
    texts: String,
    text_count: usize,
    types: BTreeSet<Ty>,
    /// Los que se usan como clave de un diccionario.
    keys: BTreeSet<Ty>,
    temps: usize,
    // Estado de la función que se está escribiendo.
    func: usize,
    /// Variables vivas de cada bloque, para liberarlas al salir.
    scopes: Vec<Block>,
    /// Valores ya calculados que esperan a que se calcule otro.
    pending: Vec<(String, Ty)>,
}

struct Block {
    owned: Vec<(String, Ty)>,
    is_loop: bool,
}

/// `tests` elige qué hace el programa: abrir `molly` o correr una prueba.
pub fn generate(p: &Program, sources: &[Source], tests: bool) -> String {
    let mut g = Gen {
        p,
        sources,
        out: String::new(),
        texts: String::new(),
        text_count: 0,
        types: BTreeSet::new(),
        keys: BTreeSet::new(),
        temps: 0,
        func: 0,
        scopes: vec![],
        pending: vec![],
    };
    let text_list = Ty::List(Box::new(Ty::Text));
    g.need(&text_list);

    for i in 0..p.funcs.len() {
        g.func(i);
    }
    g.main(tests);
    let body = std::mem::take(&mut g.out);

    let mut protos = String::new();
    for i in 0..p.funcs.len() {
        protos += &format!("{};\n", g.head(i));
    }
    let types = g.type_definitions();
    let list = include_str!("../runtime/text_list.c");
    let base = include_str!("../runtime/base.c");
    format!("{base}\n{types}\n{list}\n{}\n{protos}\n{body}", g.texts)
}

/// Nombre corto de un tipo, único para cada uno.
fn tag(t: &Ty) -> String {
    match t {
        Ty::Int => "i".into(),
        Ty::Float => "f".into(),
        Ty::Bool => "b".into(),
        Ty::Text => "t".into(),
        Ty::Error => "e".into(),
        Ty::Unit | Ty::Bad => "u".into(),
        Ty::List(t) => format!("L{}", tag(t)),
        Ty::Dict(k, v) => format!("D{}{}", tag(k), tag(v)),
        Ty::Opt(t) => format!("O{}", tag(t)),
        Ty::Result(t) => format!("R{}", tag(t)),
        Ty::Struct(i) => format!("S{i}"),
        Ty::Enum(i) => format!("E{i}"),
    }
}

fn c_type(t: &Ty) -> String {
    match t {
        Ty::Int => "int64_t".into(),
        Ty::Float => "double".into(),
        Ty::Bool => "bool".into(),
        Ty::Text | Ty::Error => "VpText *".into(),
        Ty::Unit | Ty::Bad => "char".into(),
        Ty::List(_) | Ty::Dict(..) => format!("struct {} *", tag(t)),
        _ => format!("struct {}", tag(t)),
    }
}

/// Los valores simples se copian sin contar cuántos los usan.
fn is_plain(t: &Ty) -> bool {
    matches!(t, Ty::Int | Ty::Float | Ty::Bool | Ty::Unit)
}

/// Convierte un nombre de Vampire en uno que C acepte.
fn c_name(s: &str) -> String {
    let mut out = String::new();
    for c in s.chars() {
        if c.is_ascii_alphanumeric() || c == '_' {
            out.push(c);
        } else {
            write!(out, "_u{:x}_", c as u32).unwrap();
        }
    }
    out
}

fn c_string(s: &str) -> String {
    let mut out = String::from("\"");
    for b in s.bytes() {
        match b {
            b'"' => out.push_str("\\\""),
            b'\\' => out.push_str("\\\\"),
            // `?` se escapa para no formar los trígrafos de C.
            b' '..=b'~' if b != b'?' => out.push(b as char),
            _ => write!(out, "\\{b:03o}").unwrap(),
        }
    }
    out.push('"');
    out
}

impl Gen<'_> {
    // ---- Tipos ----

    fn need(&mut self, t: &Ty) {
        if !self.types.insert(t.clone()) {
            return;
        }
        let p = self.p;
        match t {
            Ty::List(t) | Ty::Opt(t) | Ty::Result(t) => self.need(t),
            Ty::Dict(k, v) => {
                self.need_hash(k);
                // Sus funciones entregan listas de claves y de valores.
                self.need(&Ty::List(k.clone()));
                self.need(&Ty::List(v.clone()));
                self.need(&Ty::Opt(v.clone()));
            }
            Ty::Struct(i) => p.structs[*i].fields.iter().for_each(|f| self.need(&f.ty)),
            Ty::Enum(i) => p.enums[*i].cases.iter().flat_map(|c| &c.1).for_each(|(_, t)| self.need(t)),
            _ => {}
        }
    }

    /// Anota un tipo que se usa como clave, o dentro de una.
    fn need_hash(&mut self, t: &Ty) {
        if !self.keys.insert(t.clone()) {
            return;
        }
        let p = self.p;
        match t {
            Ty::List(t) | Ty::Opt(t) => self.need_hash(t),
            Ty::Struct(i) => p.structs[*i].fields.iter().for_each(|f| self.need_hash(&f.ty)),
            Ty::Enum(i) => p.enums[*i].cases.iter().flat_map(|c| &c.1).for_each(|(_, t)| self.need_hash(t)),
            _ => {}
        }
    }

    fn ty(&mut self, t: &Ty) -> String {
        self.need(t);
        c_type(t)
    }

    fn type_definitions(&self) -> String {
        let mut out = String::new();
        for t in &self.types {
            let g = tag(t);
            if g.len() > 1 {
                let c = c_type(t);
                out += &format!("struct {g};\n");
                // Se declaran antes de completar los tipos; C lo permite.
                out += &format!(
                    "static {c} retain_{g}({c} v);\nstatic void drop_{g}({c} v);\n\
                     static bool eq_{g}({c} a, {c} b);\nstatic void show_{g}(VpText **out, {c} v);\n"
                );
            }
        }
        for t in &self.keys {
            out += &format!("static uint64_t hash_{}(uint64_t h, {} v);\n", tag(t), c_type(t));
        }
        // Primero la forma de cada tipo y después sus funciones, porque un tipo
        // tiene que estar completo antes de guardarse dentro de otro.
        let mut done = BTreeSet::new();
        for t in &self.types {
            self.shape(t, &mut done, &mut out);
        }
        // Los diccionarios usan las listas, así que van después.
        let is_dict = |t: &&Ty| matches!(t, Ty::Dict(..));
        for t in self.types.iter().filter(|t| !is_dict(t)).chain(self.types.iter().filter(is_dict)) {
            self.type_functions(t, &mut out);
        }
        for t in &self.keys {
            self.hash_function(t, &mut out);
        }
        out
    }

    fn shape(&self, t: &Ty, done: &mut BTreeSet<Ty>, out: &mut String) {
        if !done.insert(t.clone()) {
            return;
        }
        let g = tag(t);
        match t {
            Ty::Opt(v) => {
                self.shape(v, done, out);
                *out += &format!("struct {g} {{ bool has; {} v; }};\n", c_type(v));
            }
            Ty::Result(v) => {
                self.shape(v, done, out);
                *out += &format!("struct {g} {{ bool ok; {} v; VpText *err; }};\n", c_type(v));
            }
            Ty::Struct(i) => {
                let fields = &self.p.structs[*i].fields;
                fields.iter().for_each(|f| self.shape(&f.ty, done, out));
                let body: String =
                    fields.iter().enumerate().map(|(j, f)| format!("{} m{j}; ", c_type(&f.ty))).collect();
                let body = if body.is_empty() { "char empty; ".into() } else { body };
                *out += &format!("struct {g} {{ {body}}};\n");
            }
            Ty::Enum(i) => {
                let cases = &self.p.enums[*i].cases;
                cases.iter().flat_map(|c| &c.1).for_each(|(_, t)| self.shape(t, done, out));
                *out += &format!("struct {g} {{ int32_t tag; union {{ char empty; ");
                for (c, (_, data)) in cases.iter().enumerate() {
                    if !data.is_empty() {
                        *out += "struct { ";
                        for (j, (_, t)) in data.iter().enumerate() {
                            *out += &format!("{} m{j}; ", c_type(t));
                        }
                        *out += &format!("}} c{c}; ");
                    }
                }
                *out += "} u; };\n";
            }
            _ => {}
        }
    }

    fn type_functions(&self, t: &Ty, out: &mut String) {
        let g = tag(t);
        let c = c_type(t);
        // Cuerpos de retain, drop, eq y show.
        let (mut r, mut d, mut e, mut s) = (String::new(), String::new(), String::new(), String::new());
        match t {
            Ty::List(v) => {
                let code = include_str!("../runtime/list.c");
                let code = &code[code.find("*/").unwrap() + 3..];
                // `T` solo aparece como palabra suelta en la plantilla.
                let code = code
                    .replace("(T)", "(@T)")
                    .replace("T v", "@T v")
                    .replace("T *", "@T *")
                    .replace("static T ", "static @T ")
                    .replace("@T", &c_type(v))
                    .replace('@', &g)
                    .replace('#', &tag(v));
                *out += &code;
                return;
            }
            Ty::Dict(k, v) => {
                let code = include_str!("../runtime/dict.c");
                *out += &code[code.find("*/").unwrap() + 3..]
                    .replace("KEY", &c_type(k))
                    .replace("VAL", &c_type(v))
                    .replace("$k", &tag(k))
                    .replace("$v", &tag(v))
                    .replace("$o", &tag(&Ty::Opt(v.clone())))
                    .replace('@', &g);
                return;
            }
            Ty::Opt(v) => {
                let v = tag(v);
                r += &format!("if (v.has) retain_{v}(v.v);");
                d += &format!("if (v.has) drop_{v}(v.v);");
                e += &format!("return a.has == b.has && (!a.has || eq_{v}(a.v, b.v));");
                s += &format!("if (v.has) show_{v}(out, v.v); else vp_puts(out, \"none\");");
            }
            Ty::Result(v) => {
                let v = tag(v);
                r += &format!("if (v.ok) retain_{v}(v.v); else retain_t(v.err);");
                d += &format!("if (v.ok) drop_{v}(v.v); else drop_t(v.err);");
                e += &format!("return a.ok == b.ok && (a.ok ? eq_{v}(a.v, b.v) : eq_t(a.err, b.err));");
                s += &format!("if (v.ok) show_{v}(out, v.v); else show_e(out, v.err);");
            }
            Ty::Struct(i) => {
                let def = &self.p.structs[*i];
                e += "return true";
                s += &format!("vp_puts(out, {}); ", c_string(&format!("{}(", def.name)));
                for (j, f) in def.fields.iter().enumerate() {
                    let v = tag(&f.ty);
                    r += &format!("retain_{v}(v.m{j}); ");
                    d += &format!("drop_{v}(v.m{j}); ");
                    e += &format!(" && eq_{v}(a.m{j}, b.m{j})");
                    let label = format!("{}{}: ", if j > 0 { ", " } else { "" }, f.name);
                    s += &format!("vp_puts(out, {}); show_{v}(out, v.m{j}); ", c_string(&label));
                }
                e += ";";
                s += "vp_put(out, \")\", 1);";
            }
            Ty::Enum(i) => {
                let def = &self.p.enums[*i];
                e += "if (a.tag != b.tag) return false; switch (a.tag) { ";
                r += "switch (v.tag) { ";
                d += "switch (v.tag) { ";
                s += "switch (v.tag) { ";
                for (k, (name, data)) in def.cases.iter().enumerate() {
                    for x in [&mut r, &mut d, &mut s] {
                        *x += &format!("case {k}: ");
                    }
                    e += &format!("case {k}: return true");
                    s += &format!("vp_puts(out, {}); ", c_string(&format!("{}.{name}", def.name)));
                    for (j, (_, t)) in data.iter().enumerate() {
                        let v = tag(t);
                        r += &format!("retain_{v}(v.u.c{k}.m{j}); ");
                        d += &format!("drop_{v}(v.u.c{k}.m{j}); ");
                        e += &format!(" && eq_{v}(a.u.c{k}.m{j}, b.u.c{k}.m{j})");
                        let sep = if j > 0 { ", " } else { "(" };
                        s += &format!("vp_puts(out, \"{sep}\"); show_{v}(out, v.u.c{k}.m{j}); ");
                    }
                    if !data.is_empty() {
                        s += "vp_put(out, \")\", 1); ";
                    }
                    e += "; ";
                    for x in [&mut r, &mut d, &mut s] {
                        *x += "break; ";
                    }
                }
                for x in [&mut r, &mut d, &mut s, &mut e] {
                    *x += "}";
                }
                e += " return true;";
            }
            _ => return,
        }
        *out += &format!(
            "static {c} retain_{g}({c} v) {{ {r} return v; }}\n\
             static void drop_{g}({c} v) {{ {d} }}\n\
             static bool eq_{g}({c} a, {c} b) {{ {e} }}\n\
             static void show_{g}(VpText **out, {c} v) {{ {s} }}\n"
        );
    }

    /// Dos valores iguales según `eq` tienen que dar el mismo número.
    fn hash_function(&self, t: &Ty, out: &mut String) {
        let body = match t {
            Ty::List(v) => format!(
                "for (int64_t i = 0; i < v->len; i++) h = hash_{}(h, v->data[i]); h = vp_mix(h, v->len);",
                tag(v)
            ),
            Ty::Opt(v) => format!("h = v.has ? hash_{}(vp_mix(h, 1), v.v) : vp_mix(h, 0);", tag(v)),
            Ty::Struct(i) => {
                let fields = self.p.structs[*i].fields.iter().enumerate();
                fields.map(|(j, f)| format!("h = hash_{}(h, v.m{j}); ", tag(&f.ty))).collect()
            }
            Ty::Enum(i) => {
                let mut s = String::from("h = vp_mix(h, v.tag); switch (v.tag) { ");
                for (k, (_, data)) in self.p.enums[*i].cases.iter().enumerate() {
                    s += &format!("case {k}: ");
                    for (j, (_, t)) in data.iter().enumerate() {
                        s += &format!("h = hash_{}(h, v.u.c{k}.m{j}); ", tag(t));
                    }
                    s += "break; ";
                }
                s + "}"
            }
            _ => return,
        };
        *out +=
            &format!("static uint64_t hash_{}(uint64_t h, {} v) {{ {body} return h; }}\n", tag(t), c_type(t));
    }

    // ---- Nombres y temporales ----

    fn func_name(&self, i: usize) -> String {
        format!("fn{i}_{}", c_name(self.p.funcs[i].name))
    }

    /// Cómo se escribe una variable en C.
    fn local(&self, id: usize) -> String {
        let f = &self.p.funcs[self.func];
        let name = format!("v{id}_{}", c_name(f.locals[id].0));
        if id == 0 && f.changes_self {
            format!("(*{name})")
        } else {
            name
        }
    }

    fn temp(&mut self, t: &Ty, value: &str) -> String {
        self.temps += 1;
        let name = format!("t{}", self.temps);
        let c = self.ty(t);
        put!(self, "{c} {name} = {value};");
        name
    }

    fn at(&self, s: Span) -> String {
        let source = &self.sources[s.file as usize];
        c_string(&format!("{}:{}", source.name, source.position(s.start).0))
    }

    fn text(&mut self, s: &str) -> String {
        let i = self.text_count;
        self.text_count += 1;
        writeln!(
            self.texts,
            "static struct {{ int64_t rc, len, cap; char data[{}]; }} text{i} = {{ -1, {}, 0, {} }};",
            s.len() + 1,
            s.len(),
            c_string(s)
        )
        .unwrap();
        format!("((VpText *)&text{i})")
    }

    // ---- Funciones ----

    fn head(&self, i: usize) -> String {
        let f = &self.p.funcs[i];
        let mut params = vec![];
        for (id, (name, t)) in f.locals[..f.params].iter().enumerate() {
            let by_ref = if id == 0 && f.changes_self { "*" } else { "" };
            params.push(format!("{} {by_ref}v{id}_{}", c_type(t), c_name(name)));
        }
        let params = if params.is_empty() { "void".into() } else { params.join(", ") };
        let ret = if f.ret == Ty::Unit { "void".into() } else { c_type(&f.ret) };
        format!("static {ret} {}({params})", self.func_name(i))
    }

    fn func(&mut self, i: usize) {
        let p = self.p;
        let f = &p.funcs[i];
        self.func = i;
        self.need(&f.ret);
        for (_, t) in &f.locals {
            self.need(t);
        }
        put!(self, "{} {{", self.head(i));
        self.scopes = vec![Block { owned: vec![], is_loop: false }];
        // `var self` es de quien llamó, así que no se libera aquí.
        for (id, (_, t)) in f.locals[..f.params].iter().enumerate().skip(f.changes_self as usize) {
            self.own(self.local(id), t);
        }
        self.block(&f.body, false);
        match &f.ret {
            Ty::Unit => self.leave(0),
            Ty::Result(t) if **t == Ty::Unit => {
                self.leave(0);
                put!(self, "return ({}){{ .ok = true }};", c_type(&f.ret));
            }
            _ => put!(self, "__builtin_unreachable();"),
        }
        put!(self, "}}\n");
    }

    fn main(&mut self, tests: bool) {
        put!(self, "int main(int argc, char **argv) {{\nvp_start(argc, argv);");
        if tests {
            // El primer argumento es el número de la prueba.
            put!(self, "int test = argc > 1 ? atoi(argv[1]) : -1;\nvp_argc = 0;\nswitch (test) {{");
            for (n, (_, i)) in self.p.tests.iter().enumerate() {
                put!(self, "case {n}: {}(); break;", self.func_name(*i));
            }
            put!(self, "}}");
        } else if let Some(i) = self.p.molly {
            put!(self, "{}();", self.func_name(i));
        }
        put!(self, "return vp_end();\n}}");
    }

    // ---- Bloques ----

    fn own(&mut self, name: String, t: &Ty) {
        if !is_plain(t) {
            self.scopes.last_mut().unwrap().owned.push((name, t.clone()));
        }
    }

    /// Libera las variables de los bloques desde `from` hacia adentro.
    fn leave(&mut self, from: usize) {
        for b in self.scopes[from..].iter().rev() {
            for (name, t) in b.owned.iter().rev() {
                writeln!(self.out, "drop_{}({name});", tag(t)).unwrap();
            }
        }
    }

    fn block(&mut self, b: &[Stmt], is_loop: bool) {
        self.open(is_loop);
        for s in b {
            self.stmt(s);
        }
        self.close();
    }

    fn open(&mut self, is_loop: bool) {
        self.scopes.push(Block { owned: vec![], is_loop });
    }

    fn close(&mut self) {
        self.leave(self.scopes.len() - 1);
        self.scopes.pop();
    }

    fn declare(&mut self, id: usize, value: &str) {
        let t = self.p.funcs[self.func].locals[id].1.clone();
        let c = self.ty(&t);
        let name = self.local(id);
        put!(self, "{c} {name} = {value};");
        self.own(name, &t);
    }

    // ---- Instrucciones ----

    fn stmt(&mut self, s: &Stmt) {
        match s {
            Stmt::Let(id, value) => {
                let v = self.expr(value);
                self.declare(*id, &v);
            }
            Stmt::Assign { place, op, value, span } => {
                let steps = self.indices(place);
                let v = self.expr(value);
                match op {
                    Some(op) => {
                        let p = self.pointer(place, steps);
                        let new = self.arith(*op, &place.ty, &format!("*{p}"), &v, *span);
                        put!(self, "*{p} = {new};");
                    }
                    None => self.store(place, steps, &v),
                }
            }
            Stmt::If { cond, then, other } => {
                put!(self, "{{");
                self.cond(cond, then, false, |g| {
                    if !other.is_empty() {
                        g.block(other, false);
                    }
                });
                put!(self, "}}");
            }
            Stmt::While { cond, body } => {
                put!(self, "while (1) {{");
                self.cond(cond, body, true, |g| put!(g, "break;"));
                put!(self, "}}");
            }
            Stmt::Range { var, from, to, body } => {
                put!(self, "{{");
                let a = self.expr(from);
                let a = self.temp(&Ty::Int, &a);
                let b = self.expr(to);
                let b = self.temp(&Ty::Int, &b);
                self.temps += 1;
                let k = format!("k{}", self.temps);
                put!(self, "for (int64_t {k} = {a}; {k} < {b}; {k}++) {{");
                self.open(true);
                self.declare(*var, &k);
                self.block(body, false);
                self.close();
                put!(self, "}}\n}}");
            }
            Stmt::Each { var, list, body } => {
                put!(self, "{{");
                self.open(false);
                let l = self.expr(list);
                self.own(l.clone(), &list.ty);
                let Ty::List(t) = &list.ty else { unreachable!() };
                self.temps += 1;
                let k = format!("k{}", self.temps);
                put!(self, "for (int64_t {k} = 0; {k} < {l}->len; {k}++) {{");
                self.open(true);
                self.declare(*var, &format!("retain_{}({l}->data[{k}])", tag(t)));
                self.block(body, false);
                self.close();
                put!(self, "}}");
                self.close();
                put!(self, "}}");
            }
            Stmt::Pairs { key, value, dict, body } => {
                put!(self, "{{");
                self.open(false);
                let d = self.expr(dict);
                self.own(d.clone(), &dict.ty);
                let Ty::Dict(k, v) = &dict.ty else { unreachable!() };
                self.temps += 1;
                let i = format!("k{}", self.temps);
                put!(
                    self,
                    "for (int64_t {i} = 0; {i} < {d}->used; {i}++) {{\nif (!{d}->items[{i}].live) continue;"
                );
                self.open(true);
                self.declare(*key, &format!("retain_{}({d}->items[{i}].k)", tag(k)));
                self.declare(*value, &format!("retain_{}({d}->items[{i}].v)", tag(v)));
                self.block(body, false);
                self.close();
                put!(self, "}}");
                self.close();
                put!(self, "}}");
            }
            Stmt::Match { value, arms, other } => {
                put!(self, "{{");
                self.open(false);
                let v = self.expr(value);
                self.own(v.clone(), &value.ty);
                for (pattern, body) in arms {
                    let test = match pattern {
                        Pattern::Case(c, _) => format!("{v}.tag == {c}"),
                        Pattern::Int(n) => format!("{v} == {}", int(*n)),
                        Pattern::Bool(b) => format!("{v} == {b}"),
                        Pattern::Text(s) => {
                            let t = self.text(s);
                            format!("eq_t({v}, {t})")
                        }
                    };
                    put!(self, "if ({test}) {{");
                    self.open(false);
                    if let Pattern::Case(c, locals) = pattern {
                        for (j, id) in locals.iter().enumerate() {
                            let t = tag(&self.p.funcs[self.func].locals[*id].1);
                            self.declare(*id, &format!("retain_{t}({v}.u.c{c}.m{j})"));
                        }
                    }
                    self.block(body, false);
                    self.close();
                    put!(self, "}} else");
                }
                put!(self, "{{");
                self.block(other, false);
                put!(self, "}}");
                self.close();
                put!(self, "}}");
            }
            Stmt::Return(value) => {
                let ret = self.p.funcs[self.func].ret.clone();
                match value {
                    Some(v) => {
                        let v = self.expr(v);
                        // Se guarda antes de liberar las variables.
                        let v = self.temp(&ret, &v);
                        self.leave(0);
                        put!(self, "return {v};");
                    }
                    None => {
                        self.leave(0);
                        match ret {
                            Ty::Unit => put!(self, "return;"),
                            _ => put!(self, "return ({}){{ .ok = true }};", c_type(&ret)),
                        }
                    }
                }
            }
            Stmt::Break | Stmt::Continue => {
                let from = self.scopes.iter().rposition(|b| b.is_loop).unwrap();
                self.leave(from);
                put!(self, "{};", if matches!(s, Stmt::Break) { "break" } else { "continue" });
            }
            Stmt::Assert(e, span) => self.assert(e, *span),
            Stmt::Expr(e) => {
                let v = self.expr(e);
                if !is_plain(&e.ty) {
                    put!(self, "drop_{}({v});", tag(&e.ty));
                }
            }
        }
    }

    /// Escribe `if (cond) { then } else { other }`.
    fn cond(&mut self, c: &Cond, then: &[Stmt], is_loop: bool, other: impl FnOnce(&mut Self)) {
        match c {
            Cond::Bool(e) => {
                let v = self.expr(e);
                put!(self, "if ({v}) {{");
                self.block(then, is_loop);
                put!(self, "}} else {{");
            }
            Cond::Let(id, e) => {
                let v = self.expr(e);
                let fails = matches!(e.ty, Ty::Result(_));
                put!(self, "if ({v}.{}) {{", if fails { "ok" } else { "has" });
                self.open(is_loop);
                self.declare(*id, &format!("{v}.v"));
                self.block(then, false);
                self.close();
                put!(self, "}} else {{");
                if fails {
                    put!(self, "drop_t({v}.err);");
                }
            }
        }
        other(self);
        put!(self, "}}");
    }

    fn assert(&mut self, e: &Expr, span: Span) {
        let at = self.at(span);
        // En una comparación se muestran los dos lados.
        if let Kind::Binary(op, l, r) = &e.kind {
            if !matches!(op, BinOp::And | BinOp::Or | BinOp::Default) {
                let v = self.operands(&[l, r]);
                let (a, b) = (&v[0], &v[1]);
                let g = tag(&l.ty);
                let test = compare(*op, &l.ty, a, b);
                put!(self, "if (!({test})) {{\nVpText *a = vp_text_new(\"\", 0), *b = vp_text_new(\"\", 0);");
                put!(self, "show_{g}(&a, {a}); show_{g}(&b, {b});");
                put!(
                    self,
                    "vp_fail({at}, \"no se cumple: %.*s {} %.*s\", (int)a->len, a->data, (int)b->len, b->data);\n}}",
                    op.symbol()
                );
                put!(self, "drop_{g}({a}); drop_{g}({b});");
                return;
            }
        }
        let v = self.expr(e);
        put!(self, "if (!{v}) vp_fail({at}, \"no se cumple la condición\");");
    }

    // ---- Lugares que se pueden cambiar ----

    /// Calcula las posiciones y claves de un lugar, antes de tocar nada. Las
    /// claves quedan pendientes hasta que `path` las usa.
    fn indices(&mut self, p: &Place) -> Vec<String> {
        let mut out = vec![];
        for s in &p.steps {
            if let Step::Index(e, _) | Step::Key(e, _) = s {
                let i = self.expr(e);
                let i = self.temp(&e.ty, &i);
                if !is_plain(&e.ty) {
                    self.pending.push((i.clone(), e.ty.clone()));
                }
                out.push(i);
            }
        }
        out
    }

    /// Escribe en C el camino hasta un lugar, separando antes las listas y
    /// diccionarios compartidos. Consume las claves que calculó `indices`.
    fn path(&mut self, p: &Place, steps: &[Step], indices: Vec<String>) -> String {
        for s in &p.steps {
            if let Step::Key(e, _) = s {
                if !is_plain(&e.ty) {
                    self.pending.pop();
                }
            }
        }
        let mut path = self.local(p.local);
        let mut t = self.p.funcs[self.func].locals[p.local].1.clone();
        let mut indices = indices.into_iter();
        for s in steps {
            if let Step::Field(f) = s {
                let Ty::Struct(i) = t else { unreachable!() };
                path = format!("{path}.m{f}");
                t = self.p.structs[i].fields[*f].ty.clone();
                continue;
            }
            let g = tag(&t);
            let (Step::Index(_, span) | Step::Key(_, span)) = s else { unreachable!() };
            path = format!("(*at_{g}(own_{g}(&{path}), {}, {}))", indices.next().unwrap(), self.at(*span));
            t = match t {
                Ty::List(e) => *e,
                Ty::Dict(_, v) => *v,
                _ => unreachable!(),
            };
        }
        path
    }

    /// Deja un puntero al lugar.
    fn pointer(&mut self, p: &Place, indices: Vec<String>) -> String {
        let path = self.path(p, &p.steps, indices);
        self.temps += 1;
        let name = format!("p{}", self.temps);
        let c = self.ty(&p.ty);
        put!(self, "{c} *{name} = &{path};");
        name
    }

    /// Guarda `v` en el lugar. En un diccionario, la última clave puede ser nueva.
    fn store(&mut self, p: &Place, mut indices: Vec<String>, v: &str) {
        if let Some((Step::Key(k, _), before)) = p.steps.split_last() {
            let key = indices.pop().unwrap();
            let path = self.path(p, before, indices);
            let g = tag(&Ty::Dict(Box::new(k.ty.clone()), Box::new(p.ty.clone())));
            put!(self, "put_{g}(&{path}, {key}, {v});");
            return;
        }
        let p2 = self.pointer(p, indices);
        let old = self.temp(&p.ty, &format!("*{p2}"));
        put!(self, "*{p2} = {v};\ndrop_{}({old});", tag(&p.ty));
    }

    // ---- Expresiones ----

    /// Calcula varios valores en orden.
    fn operands(&mut self, es: &[&Expr]) -> Vec<String> {
        let start = self.pending.len();
        let mut out = vec![];
        for e in es {
            let v = self.expr(e);
            if !is_plain(&e.ty) {
                self.pending.push((v.clone(), e.ty.clone()));
            }
            out.push(v);
        }
        self.pending.truncate(start);
        out
    }

    /// Escribe el cálculo de `e` y entrega el nombre de su valor, que pasa a
    /// ser de quien llamó.
    fn expr(&mut self, e: &Expr) -> String {
        self.need(&e.ty);
        let at = |g: &Self| g.at(e.span);
        match &e.kind {
            Kind::Int(n) => int(*n),
            Kind::Float(n) => format!("{n:e}"),
            Kind::Bool(b) => b.to_string(),
            Kind::None => format!("(({}){{ .has = false }})", c_type(&e.ty)),
            Kind::Text(s) => self.text(s),
            Kind::Interp(parts) => {
                let t = self.temp(&Ty::Text, "vp_text_new(\"\", 0)");
                self.pending.push((t.clone(), Ty::Text));
                for p in parts {
                    if let Kind::Text(s) = &p.kind {
                        put!(self, "vp_put(&{t}, {}, {});", c_string(s), s.len());
                    } else {
                        let v = self.expr(p);
                        self.show(&t, &v, &p.ty);
                    }
                }
                self.pending.pop();
                t
            }
            Kind::Local(id) => {
                let v = self.local(*id);
                if is_plain(&e.ty) {
                    v
                } else {
                    self.temp(&e.ty, &format!("retain_{}({v})", tag(&e.ty)))
                }
            }
            Kind::List(items) => {
                let g = tag(&e.ty);
                let l = self.temp(&e.ty, &format!("new_{g}({})", items.len()));
                self.pending.push((l.clone(), e.ty.clone()));
                for i in items {
                    let v = self.expr(i);
                    put!(self, "add_{g}({l}, {v});");
                }
                self.pending.pop();
                l
            }
            Kind::Dict(pairs) => {
                let g = tag(&e.ty);
                let d = self.temp(&e.ty, &format!("new_{g}({})", pairs.len()));
                self.pending.push((d.clone(), e.ty.clone()));
                for (k, v) in pairs {
                    let v = self.operands(&[k, v]);
                    put!(self, "put_{g}(&{d}, {}, {});", v[0], v[1]);
                }
                self.pending.pop();
                d
            }
            Kind::Call(i, args) => {
                let args = self.operands(&args.iter().collect::<Vec<_>>()).join(", ");
                let call = format!("{}({args})", self.func_name(*i));
                self.call(&e.ty, &call)
            }
            Kind::CallChange(i, place, args) => {
                let steps = self.indices(place);
                let args = self.operands(&args.iter().collect::<Vec<_>>());
                let p = self.pointer(place, steps);
                let args: String = args.iter().map(|a| format!(", {a}")).collect();
                let call = format!("{}({p}{args})", self.func_name(*i));
                self.call(&e.ty, &call)
            }
            Kind::New(fields) => {
                let v = self.operands(&fields.iter().map(|f| &f.1).collect::<Vec<_>>());
                let set: Vec<_> = fields.iter().zip(&v).map(|((f, _), v)| format!(".m{f} = {v}")).collect();
                let set = if set.is_empty() { "0".into() } else { set.join(", ") };
                self.temp(&e.ty, &format!("{{ {set} }}"))
            }
            Kind::Case(c, data) => {
                let v = self.operands(&data.iter().collect::<Vec<_>>());
                let data =
                    if v.is_empty() { String::new() } else { format!(", .u.c{c} = {{ {} }}", v.join(", ")) };
                self.temp(&e.ty, &format!("{{ .tag = {c}{data} }}"))
            }
            Kind::Builtin(name, args) => self.builtin(name, args, e),
            Kind::Change(name, place, args) => {
                let steps = self.indices(place);
                let args = self.operands(&args.iter().collect::<Vec<_>>());
                let p = self.pointer(place, steps);
                let g = tag(&place.ty);
                match *name {
                    "push" => {
                        put!(self, "add_{g}(own_{g}({p}), {});", args[0]);
                        "0".into()
                    }
                    "pop" => {
                        let r = self.temp(&e.ty, "{ .has = false }");
                        put!(self, "if ((*{p})->len) {r}.has = true, {r}.v = remove_{g}({p}, (*{p})->len - 1, \"\");");
                        r
                    }
                    "dict.remove" => self.temp(&e.ty, &format!("remove_{g}({p}, {})", args[0])),
                    _ => self.temp(&e.ty, &format!("remove_{g}({p}, {}, {})", args[0], at(self))),
                }
            }
            Kind::Field(..) | Kind::Index(..) => self.read(e),
            Kind::Neg(v) => {
                let x = self.expr(v);
                let value =
                    if v.ty == Ty::Int { format!("vp_sub(0, {x}, {})", at(self)) } else { format!("-({x})") };
                self.temp(&e.ty, &value)
            }
            Kind::Not(v) => {
                let v = self.expr(v);
                self.temp(&Ty::Bool, &format!("!{v}"))
            }
            Kind::Some(v) => {
                let v = self.expr(v);
                self.temp(&e.ty, &format!("{{ .has = true, .v = {v} }}"))
            }
            Kind::Ok(v) => {
                let v = self.expr(v);
                self.temp(&e.ty, &format!("{{ .ok = true, .v = {v} }}"))
            }
            Kind::Fail(v) => {
                let v = self.expr(v);
                self.temp(&e.ty, &format!("{{ .ok = false, .err = {v} }}"))
            }
            Kind::Try(v) => {
                let r = self.expr(v);
                put!(self, "if (!{r}.ok) {{");
                let ret = self.p.funcs[self.func].ret.clone();
                if let Ty::Result(_) = ret {
                    for (name, t) in self.pending.clone().iter().rev() {
                        put!(self, "drop_{}({name});", tag(t));
                    }
                    self.leave(0);
                    put!(self, "return ({}){{ .ok = false, .err = {r}.err }};", c_type(&ret));
                } else {
                    put!(self, "vp_uncaught({r}.err, {});", at(self));
                }
                put!(self, "}}");
                format!("{r}.v")
            }
            Kind::Binary(op @ (BinOp::And | BinOp::Or), l, r) => {
                let l = self.expr(l);
                let t = self.temp(&Ty::Bool, &l);
                put!(self, "if ({}{t}) {{", if *op == BinOp::And { "" } else { "!" });
                let r = self.expr(r);
                put!(self, "{t} = {r};\n}}");
                t
            }
            Kind::Binary(BinOp::Default, l, r) => {
                let v = self.expr(l);
                self.temps += 1;
                let t = format!("t{}", self.temps);
                put!(self, "{} {t};", c_type(&e.ty));
                if let Ty::Result(_) = l.ty {
                    put!(self, "if ({v}.ok) {t} = {v}.v; else {{\ndrop_t({v}.err);");
                } else {
                    put!(self, "if ({v}.has) {t} = {v}.v; else {{");
                }
                let r = self.expr(r);
                put!(self, "{t} = {r};\n}}");
                t
            }
            Kind::Binary(op, l, r) => {
                let v = self.operands(&[l, r]);
                if e.ty == Ty::Bool {
                    let t = self.temp(&Ty::Bool, &compare(*op, &l.ty, &v[0], &v[1]));
                    if !is_plain(&l.ty) {
                        let g = tag(&l.ty);
                        put!(self, "drop_{g}({}); drop_{g}({});", v[0], v[1]);
                    }
                    t
                } else {
                    let value = self.arith(*op, &e.ty, &v[0], &v[1], e.span);
                    self.temp(&e.ty, &value)
                }
            }
        }
    }

    fn call(&mut self, ret: &Ty, call: &str) -> String {
        if *ret == Ty::Unit {
            put!(self, "{call};");
            "0".into()
        } else {
            self.temp(ret, call)
        }
    }

    fn arith(&self, op: BinOp, t: &Ty, a: &str, b: &str, span: Span) -> String {
        let name = match op {
            BinOp::Add => "add",
            BinOp::Sub => "sub",
            BinOp::Mul => "mul",
            BinOp::Div => "div",
            _ => "rem",
        };
        match t {
            Ty::Int => format!("vp_{name}({a}, {b}, {})", self.at(span)),
            Ty::Float if op == BinOp::Rem => format!("fmod({a}, {b})"),
            Ty::Float => format!("{a} {} {b}", op.symbol()),
            Ty::Text => format!("vp_text_add({a}, {b})"),
            _ => format!("sum_{}({a}, {b})", tag(t)),
        }
    }

    /// Lee un campo o elemento sin copiar lo que lo contiene.
    fn read(&mut self, e: &Expr) -> String {
        let mut chain = vec![];
        let mut base = e;
        while let Kind::Field(r, _) | Kind::Index(r, _) = &base.kind {
            chain.push(base);
            base = r;
        }
        let mut owned = None;
        let mut path = match &base.kind {
            Kind::Local(id) => self.local(*id),
            _ => {
                let v = self.expr(base);
                let v = self.temp(&base.ty, &v);
                self.pending.push((v.clone(), base.ty.clone()));
                owned = Some(v.clone());
                v
            }
        };
        chain.reverse();
        // Primero todas las posiciones, porque calcularlas puede cambiar listas.
        let mut indices = vec![];
        for c in &chain {
            if let Kind::Index(_, i) = &c.kind {
                let i = self.expr(i);
                indices.push(self.temp(&Ty::Int, &i));
            }
        }
        let mut indices = indices.into_iter();
        for c in &chain {
            path = match &c.kind {
                Kind::Field(_, f) => format!("{path}.m{f}"),
                Kind::Index(r, _) => {
                    format!("(*at_{}({path}, {}, {}))", tag(&r.ty), indices.next().unwrap(), self.at(c.span))
                }
                _ => unreachable!(),
            };
        }
        let value = if is_plain(&e.ty) { path } else { format!("retain_{}({path})", tag(&e.ty)) };
        let t = self.temp(&e.ty, &value);
        if let Some(v) = owned {
            self.pending.pop();
            put!(self, "drop_{}({v});", tag(&base.ty));
        }
        t
    }

    /// Agrega un valor al texto `out` y lo consume.
    fn show(&mut self, out: &str, v: &str, t: &Ty) {
        match t {
            Ty::Text => put!(self, "vp_put(&{out}, {v}->data, {v}->len);"),
            _ => put!(self, "show_{}(&{out}, {v});", tag(t)),
        }
        if !is_plain(t) {
            put!(self, "drop_{}({v});", tag(t));
        }
    }

    fn builtin(&mut self, name: &str, args: &[Expr], e: &Expr) -> String {
        let v = self.operands(&args.iter().collect::<Vec<_>>());
        let at = self.at(e.span);
        let first = args.first().map(|a| (tag(&a.ty), a.ty.clone()));
        let (g, t) = first.unwrap_or((String::new(), Ty::Unit));
        let value = match name {
            "print" => {
                if t == Ty::Text {
                    put!(self, "vp_print({});", v[0]);
                } else {
                    let out = self.temp(&Ty::Text, "vp_text_new(\"\", 0)");
                    self.show(&out, &v[0], &t);
                    put!(self, "vp_print({out});");
                }
                return "0".into();
            }
            "panic" => {
                put!(self, "vp_panic({}, {at});", v[0]);
                return "0".into();
            }
            "input" => {
                let prompt = if v.is_empty() { self.text("") } else { v[0].clone() };
                let l = self.temp(&Ty::Text, &format!("vp_input({prompt})"));
                format!("{{ .has = {l} != NULL, .v = {l} }}")
            }
            "len" if t == Ty::Text => format!("vp_text_len({})", v[0]),
            "len" => format!("len_{g}({})", v[0]),
            "abs" if t == Ty::Int => format!("{0} < 0 ? vp_sub(0, {0}, {at}) : {0}", v[0]),
            "abs" => format!("fabs({})", v[0]),
            "max" => format!("{0} > {1} ? {0} : {1}", v[0], v[1]),
            "min" => format!("{0} < {1} ? {0} : {1}", v[0], v[1]),
            "float" if t == Ty::Int => format!("(double){}", v[0]),
            "int" | "float" => {
                let from = if t == Ty::Text { "text" } else { "float" };
                let r = self.temp(&e.ty, "{ .has = false }");
                put!(self, "{r}.has = vp_{from}_to_{name}({}, &{r}.v);", v[0]);
                return r;
            }
            "Error" | "Error.message" => return v[0].clone(),
            "result.error" => {
                let Ty::Result(inner) = &t else { unreachable!() };
                let inner = tag(inner);
                put!(self, "if ({0}.ok) drop_{inner}({0}.v);", v[0]);
                format!("{{ .has = !{0}.ok, .v = {0}.err }}", v[0])
            }
            "files.read" => {
                let err = self.temp(&Ty::Text, "NULL");
                let r = self.temp(&Ty::Text, &format!("vp_file_read({}, &{err})", v[0]));
                format!("{{ .ok = {r} != NULL, .v = {r}, .err = {err} }}")
            }
            "files.write" => {
                let err = self.temp(&Ty::Text, &format!("vp_file_write({}, {})", v[0], v[1]));
                format!("{{ .ok = {err} == NULL, .err = {err} }}")
            }
            "files.exists" => format!("vp_file_exists({})", v[0]),
            "args.list" => "vp_args()".into(),
            "text.split" => format!("vp_text_split({}, {}, {at})", v[0], v[1]),
            "list.join" => format!("vp_list_join({}, {})", v[0], v[1]),
            "dict.get" => format!("get_{g}({}, {})", v[0], v[1]),
            "dict.keys" => format!("keys_{g}({})", v[0]),
            "dict.values" => format!("values_{g}({})", v[0]),
            "dict.contains" | "list.contains" => format!("contains_{g}({}, {})", v[0], v[1]),
            "list.slice" => format!("slice_{g}({}, {}, {}, {at})", v[0], v[1], v[2]),
            "list.sorted" => {
                let l = self.temp(&t, &v[0]);
                let Ty::List(item) = &t else { unreachable!() };
                put!(self, "qsort(own_{g}(&{l})->data, {l}->len, sizeof *{l}->data, vp_sort_{});", tag(item));
                return l;
            }
            // Las demás funciones de `text` se llaman igual en la biblioteca.
            _ => format!("vp_{}({})", name.replace('.', "_"), v.join(", ")),
        };
        self.temp(&e.ty, &value)
    }
}

fn int(n: i64) -> String {
    match n {
        i64::MIN => "INT64_MIN".into(),
        n => format!("INT64_C({n})"),
    }
}

fn compare(op: BinOp, t: &Ty, a: &str, b: &str) -> String {
    let s = op.symbol();
    match (op, t) {
        (_, Ty::Int | Ty::Float | Ty::Bool) => format!("{a} {s} {b}"),
        (BinOp::Eq, _) => format!("eq_{}({a}, {b})", tag(t)),
        (BinOp::Ne, _) => format!("!eq_{}({a}, {b})", tag(t)),
        _ => format!("cmp_t({a}, {b}) {s} 0"),
    }
}
