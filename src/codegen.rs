//! Traduce el programa revisado a C.
//!
//! Cada expresión se escribe como una serie de instrucciones que dejan su valor
//! en una variable temporal. Así el orden de evaluación es siempre el que se
//! lee, y cada valor tiene un dueño claro que lo consume o lo libera.

use crate::arena::HashMap;
use crate::ast::BinOp;
use crate::check::MAX_TYPE_DEPTH;
use crate::diag::{Source, Span};
use crate::typed::*;
use std::collections::BTreeSet;
use std::fmt::Write;
use std::path::Path;
use std::sync::Arc;

macro_rules! put {
    ($g:expr, $($arg:tt)*) => {{ writeln!($g.out, $($arg)*).unwrap(); }};
}

struct Gen<'a> {
    p: &'a Program,
    sources: &'a [Source],
    /// Se compilará por partes, para probarlo.
    parts: bool,
    /// Usa tareas en paralelo.
    tasks: bool,
    /// Tipos con sus funciones para tareas y canales ya escritas.
    jobs: BTreeSet<String>,
    out: String,
    /// Textos fijos del programa.
    texts: String,
    types: BTreeSet<Ty>,
    /// Los tipos ya averiguados con `is_plain`.
    plain: HashMap<Ty, bool>,
    /// Los que se usan como clave de un diccionario.
    keys: BTreeSet<Ty>,
    temps: usize,
    /// Copias de cada función, una por combinación de tipos, y su número.
    copies: HashMap<(usize, Vec<Ty>), usize>,
    /// Copias por escribir: función, tipos y número.
    queue: Vec<(usize, Vec<Ty>, usize)>,
    protos: String,
    /// Funciones guardadas como valor y constantes, que van antes que las demás.
    lifted: String,
    /// Número de la función que se está escribiendo, y cuántos textos y
    /// funciones guardadas lleva: con eso se nombran.
    owner: usize,
    inner: usize,
    consts: BTreeSet<usize>,
    /// Función con nombre que ya tiene su versión como valor.
    wrapped: BTreeSet<usize>,
    bridge: String,
    links: Vec<(String, u32)>,
    /// Un tipo o función que crece sin fin.
    endless: Option<String>,
    // Estado de la función que se está escribiendo.
    cur: Arc<Func>,
    /// Variables vivas de cada bloque, para liberarlas al salir.
    scopes: Vec<Block>,
    /// Valores ya calculados que esperan a que se calcule otro.
    pending: Vec<(String, Ty)>,
}

struct Block {
    owned: Vec<(String, Ty)>,
    is_loop: bool,
}

/// El código C de un programa.
pub struct Output {
    pub code: String,
    /// Las llamadas a funciones de C, que van en un archivo aparte: así sus
    /// nombres no chocan con los de este código.
    pub bridge: String,
    /// Bibliotecas y archivos `.c` que usa, y el archivo que los nombra.
    pub links: Vec<(String, u32)>,
    /// Nombre de cada función, con sus tipos, y el archivo donde está.
    pub funcs: Vec<String>,
    pub modules: Vec<usize>,
    pub consts: Vec<String>,
    pub const_modules: Vec<usize>,
    pub structs: Vec<String>,
    pub enums: Vec<String>,
    pub tasks: bool,
}

fn uses_tasks(sources: &[Source]) -> bool {
    sources.iter().any(|s| s.name.starts_with(crate::LIBRARY_DIR) && s.name.ends_with("parallel.vamp"))
}

/// La biblioteca de ejecución. Lo que cada hilo tiene por separado solo cuesta
/// algo en los programas con tareas.
pub fn runtime(tasks: bool) -> String {
    let base = include_str!("../runtime/base.c");
    match tasks {
        true => base.replace("VP_LOCAL ", "_Thread_local ") + include_str!("../runtime/tasks.c"),
        false => base.replace("VP_LOCAL ", ""),
    }
}

/// `tests` elige qué hace el programa: abrir `molly` o correr una prueba. Falla
/// si el programa necesita infinitas copias de una función. Con `parts`, el
/// código sirve para dividirlo con `parts::split`.
pub fn generate(p: &Program, sources: &[Source], tests: bool, parts: bool) -> Result<Output, String> {
    let empty = Func {
        name: "",
        module: 0,
        params: 0,
        changes_self: false,
        locals: vec![],
        captures: vec![],
        ret: Ty::Unit,
        body: vec![],
        external: None,
    };
    let mut g = Gen {
        p,
        sources,
        parts,
        tasks: uses_tasks(sources),
        jobs: BTreeSet::new(),
        out: String::new(),
        texts: String::new(),
        types: BTreeSet::new(),
        plain: HashMap::default(),
        keys: BTreeSet::new(),
        temps: 0,
        copies: HashMap::default(),
        queue: vec![],
        protos: String::new(),
        lifted: String::new(),
        owner: 0,
        inner: 0,
        consts: BTreeSet::new(),
        wrapped: BTreeSet::new(),
        links: vec![],
        bridge: String::new(),
        endless: None,
        cur: Arc::new(empty),
        scopes: vec![],
        pending: vec![],
    };
    let text_list = Ty::List(Box::new(Ty::Text));
    g.need(&text_list);

    // Se parte de `molly` y se escribe solo lo que se llega a usar.
    g.main(tests);
    while let Some((i, types, n)) = g.queue.pop() {
        let f = &p.funcs[i];
        g.func(if types.is_empty() { f.clone() } else { Arc::new(f.with(&types)) }, n);
    }
    if let Some(name) = g.endless {
        return Err(format!("`{name}` se usa a sí mismo con tipos cada vez más grandes, sin fin"));
    }
    let types = g.type_definitions();
    let list = include_str!("../runtime/text_list.c");
    let base = if parts { String::new() } else { runtime(g.tasks) };
    let ints = match g.types.contains(&Ty::List(Box::new(Ty::Int))) {
        true => include_str!("../runtime/int_list.c"),
        false => "",
    };
    let code = format!("{base}\n{types}\n{list}\n{ints}\n{}\n{}\n{}\n{}", g.texts, g.protos, g.lifted, g.out);
    let own = |names: &mut dyn Iterator<Item = &'static str>| names.map(c_name).collect();
    // Dos funciones pueden llamarse igual si están en archivos distintos.
    let mut seen: HashMap<&str, usize> = HashMap::default();
    let mut numbers = vec![0; p.funcs.len()];
    // El `struct` de cada método.
    let mut owners = vec![""; p.funcs.len()];
    let mut funcs = vec![String::new(); g.copies.len()];
    let mut modules = vec![0; g.copies.len()];
    if parts {
        for (f, n) in p.funcs.iter().zip(&mut numbers) {
            let k = seen.entry(f.name).or_default();
            *k += 1;
            *n = *k;
        }
        for s in &p.structs {
            s.methods.values().for_each(|i| owners[*i] = s.name);
        }
        for ((i, types), n) in &g.copies {
            let name = c_name(&match owners[*i] {
                "" => p.funcs[*i].name.to_string(),
                owner => format!("{owner}.{}", p.funcs[*i].name),
            });
            funcs[*n] = format!("{name}${}${}", numbers[*i], tags(types));
            modules[*n] = p.funcs[*i].module;
        }
    }
    Ok(Output {
        code,
        bridge: g.bridge,
        links: g.links,
        funcs,
        modules,
        consts: own(&mut p.consts.iter().map(|i| p.funcs[*i].name)),
        const_modules: p.consts.iter().map(|i| p.funcs[*i].module).collect(),
        structs: own(&mut p.structs.iter().map(|s| s.name)),
        enums: own(&mut p.enums.iter().map(|e| e.name)),
        tasks: g.tasks,
    })
}

/// Nombre corto de un tipo, único para cada uno.
fn tag(t: &Ty) -> String {
    match t {
        Ty::Int => "i".into(),
        Ty::Float => "f".into(),
        Ty::Bool => "b".into(),
        Ty::Text => "t".into(),
        Ty::Error => "e".into(),
        Ty::Pointer => "p".into(),
        Ty::Unit | Ty::Bad => "u".into(),
        Ty::List(t) => format!("L{}", tag(t)),
        Ty::Dict(k, v) => format!("D{}{}", tag(k), tag(v)),
        Ty::Opt(t) => format!("O{}", tag(t)),
        Ty::Result(t) => format!("R{}", tag(t)),
        Ty::Struct(i, ts) => format!("S{i}${}", tags(ts)),
        Ty::Enum(i, ts) => format!("E{i}${}", tags(ts)),
        Ty::Fn(ps, r) => format!("F{}{}{}", ps.len(), tags(ps), tag(r)),
        Ty::Param(..) => unreachable!("tipo sin elegir"),
    }
}

fn tags(ts: &[Ty]) -> String {
    ts.iter().map(tag).collect()
}

fn c_type(t: &Ty) -> String {
    match t {
        Ty::Int => "int64_t".into(),
        Ty::Float => "double".into(),
        Ty::Bool => "bool".into(),
        Ty::Text | Ty::Error => "VpText *".into(),
        Ty::Unit | Ty::Bad => "char".into(),
        Ty::Pointer => "void *".into(),
        Ty::Fn(..) => "VpFn *".into(),
        Ty::List(_) | Ty::Dict(..) => format!("struct {} *", tag(t)),
        _ => format!("struct {}", tag(t)),
    }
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

    /// Los valores simples se copian sin contar cuántos los usan, y no hay que
    /// liberarlos.
    fn is_plain(&mut self, t: &Ty) -> bool {
        let inside = match t {
            Ty::Int | Ty::Float | Ty::Bool | Ty::Unit | Ty::Pointer => return true,
            Ty::Opt(t) => return self.is_plain(t),
            Ty::Struct(..) | Ty::Enum(..) => self.parts(t),
            _ => return false,
        };
        if let Some(known) = self.plain.get(t) {
            return *known;
        }
        // Mientras se averigua, la respuesta segura.
        self.plain.insert(t.clone(), false);
        let plain = inside.iter().all(|t| self.is_plain(t));
        self.plain.insert(t.clone(), plain);
        plain
    }

    /// Una copia de un valor que tiene otro dueño.
    fn retain(&mut self, t: &Ty, value: &str) -> String {
        match self.is_plain(t) {
            true => value.into(),
            false => format!("retain_{}({value})", tag(t)),
        }
    }

    fn need(&mut self, t: &Ty) {
        if !self.types.insert(t.clone()) {
            return;
        }
        if t.depth() > MAX_TYPE_DEPTH {
            self.endless.get_or_insert_with(|| self.cur.name.into());
            return;
        }
        match t {
            Ty::List(t) | Ty::Opt(t) | Ty::Result(t) => self.need(t),
            Ty::Dict(k, v) => {
                self.need_hash(k);
                // Sus funciones entregan listas de claves y de valores.
                self.need(&Ty::List(k.clone()));
                self.need(&Ty::List(v.clone()));
                self.need(&Ty::Opt(v.clone()));
            }
            Ty::Struct(..) | Ty::Enum(..) => self.parts(t).iter().for_each(|t| self.need(t)),
            Ty::Fn(ps, r) => ps.iter().chain([&**r]).for_each(|t| self.need(t)),
            _ => {}
        }
    }

    /// Campos de un `struct`, con sus tipos ya elegidos.
    fn fields(&self, t: &Ty) -> Vec<(&'static str, Ty)> {
        let Ty::Struct(i, args) = t else { return vec![] };
        self.p.structs[*i].fields.iter().map(|f| (f.name, f.ty.with(args))).collect()
    }

    /// Casos de un `enum` y los tipos de sus datos.
    fn cases(&self, t: &Ty) -> Vec<(&'static str, Vec<Ty>)> {
        let Ty::Enum(i, args) = t else { return vec![] };
        let data = |c: &Case| c.1.iter().map(|d| d.1.with(args)).collect();
        self.p.enums[*i].cases.iter().map(|c| (c.0, data(c))).collect()
    }

    fn parts(&self, t: &Ty) -> Vec<Ty> {
        let fields = self.fields(t).into_iter().map(|f| f.1);
        fields.chain(self.cases(t).into_iter().flat_map(|c| c.1)).collect()
    }

    /// Anota un tipo que se usa como clave, o dentro de una.
    fn need_hash(&mut self, t: &Ty) {
        if !self.keys.insert(t.clone()) {
            return;
        }
        match t {
            Ty::List(t) | Ty::Opt(t) => self.need_hash(t),
            Ty::Struct(..) | Ty::Enum(..) => self.parts(t).iter().for_each(|t| self.need_hash(t)),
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
                if self.tasks {
                    out += &format!("static {c} copy_{g}({c} v);\n");
                }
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
            Ty::Struct(..) => {
                let fields = self.fields(t);
                fields.iter().for_each(|(_, t)| self.shape(t, done, out));
                let member = |(j, (_, t)): (usize, &(&str, Ty))| format!("{} m{j}; ", c_type(t));
                let body: String = fields.iter().enumerate().map(member).collect();
                let body = if body.is_empty() { "char empty; ".into() } else { body };
                *out += &format!("struct {g} {{ {body}}};\n");
            }
            Ty::Enum(..) => {
                let cases = self.cases(t);
                cases.iter().flat_map(|c| &c.1).for_each(|t| self.shape(t, done, out));
                *out += &format!("struct {g} {{ int32_t tag; union {{ char empty; ");
                for (c, (_, data)) in cases.iter().enumerate().filter(|c| !c.1 .1.is_empty()) {
                    *out += "struct { ";
                    for (j, t) in data.iter().enumerate() {
                        *out += &format!("{} m{j}; ", c_type(t));
                    }
                    *out += &format!("}} c{c}; ");
                }
                *out += "} u; };\n";
            }
            _ => {}
        }
    }

    /// Una plantilla sin su comentario, y sin las copias si no hay tareas.
    fn template<'c>(&self, code: &'c str) -> &'c str {
        let end = code.find("/* Solo en los programas con tareas").filter(|_| !self.tasks);
        &code[code.find("*/").unwrap() + 3..end.unwrap_or(code.len())]
    }

    fn type_functions(&self, t: &Ty, out: &mut String) {
        let g = tag(t);
        let c = c_type(t);
        if self.tasks {
            self.copy_function(t, out);
        }
        // Cuerpos de retain, drop, eq y show.
        let (mut r, mut d, mut e, mut s) = (String::new(), String::new(), String::new(), String::new());
        match t {
            Ty::List(v) => {
                let code = include_str!("../runtime/list.c");
                let code = self.template(code);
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
                *out += &self
                    .template(code)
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
            Ty::Fn(..) => {
                r += "vp_fn_retain(v);";
                d += "vp_fn_drop(v);";
                e += "return a == b;";
                s += "vp_puts(out, \"fn\");";
            }
            Ty::Struct(i, _) => {
                let def = &self.p.structs[*i];
                e += "return true";
                s += &format!("vp_puts(out, {}); ", c_string(&format!("{}(", def.name)));
                for (j, (name, t)) in self.fields(t).iter().enumerate() {
                    let v = tag(t);
                    r += &format!("retain_{v}(v.m{j}); ");
                    d += &format!("drop_{v}(v.m{j}); ");
                    e += &format!(" && eq_{v}(a.m{j}, b.m{j})");
                    let label = format!("{}{}: ", if j > 0 { ", " } else { "" }, name);
                    s += &format!("vp_puts(out, {}); show_{v}(out, v.m{j}); ", c_string(&label));
                }
                e += ";";
                s += "vp_put(out, \")\", 1);";
            }
            Ty::Enum(i, _) => {
                let def = &self.p.enums[*i];
                e += "if (a.tag != b.tag) return false; switch (a.tag) { ";
                r += "switch (v.tag) { ";
                d += "switch (v.tag) { ";
                s += "switch (v.tag) { ";
                for (k, (name, data)) in self.cases(t).iter().enumerate() {
                    for x in [&mut r, &mut d, &mut s] {
                        *x += &format!("case {k}: ");
                    }
                    e += &format!("case {k}: return true");
                    s += &format!("vp_puts(out, {}); ", c_string(&format!("{}.{name}", def.name)));
                    for (j, t) in data.iter().enumerate() {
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

    /// Una copia que no comparte nada con el original, para otra tarea.
    fn copy_function(&self, t: &Ty, out: &mut String) {
        let body = match t {
            Ty::Opt(i) => format!("if (v.has) v.v = copy_{}(v.v);", tag(i)),
            Ty::Result(i) => format!("if (v.ok) v.v = copy_{}(v.v); else v.err = copy_t(v.err);", tag(i)),
            Ty::Fn(..) => "v = copy_fn(v);".into(),
            Ty::Struct(..) => {
                let fields = self.fields(t).into_iter().enumerate();
                fields.map(|(j, (_, t))| format!("v.m{j} = copy_{}(v.m{j}); ", tag(&t))).collect()
            }
            Ty::Enum(..) => {
                let mut s = String::from("switch (v.tag) { ");
                for (k, (_, data)) in self.cases(t).iter().enumerate() {
                    s += &format!("case {k}: ");
                    for (j, t) in data.iter().enumerate() {
                        s += &format!("v.u.c{k}.m{j} = copy_{}(v.u.c{k}.m{j}); ", tag(t));
                    }
                    s += "break; ";
                }
                s + "}"
            }
            _ => return,
        };
        let (c, g) = (c_type(t), tag(t));
        *out += &format!("static {c} copy_{g}({c} v) {{ {body} return v; }}\n");
    }

    /// Empieza una tarea. El valor que queda es una función: con `true` espera
    /// el resultado, y con `false` lo entrega solo si ya está.
    fn task(&mut self, input: &str, result: &Ty) -> String {
        let (c, g) = (c_type(result), tag(result));
        let opt = Ty::Opt(Box::new(result.clone()));
        self.need(&opt);
        self.need(&Ty::Fn(vec![].into(), Box::new(result.clone())));
        let o = c_type(&opt);
        if self.jobs.insert(format!("job_{g}")) {
            writeln!(
                self.lifted,
                "struct job_{g} {{ VpFn base; VpJob *job; }};
static void run_{g}(VpJob *j) {{
VpFn *f = j->input;
{c} v = (({c} (*)(VpFn *))f->code)(f);
{c} *out = vp_get(sizeof *out);
vp_fn_drop(f);
*out = copy_{g}(v);
drop_{g}(v);
j->output = out;
}}
static void discard_{g}(VpJob *j) {{ {c} *out = j->output; drop_{g}(*out); vp_give(out, sizeof *out); }}
static {o} ask_{g}(VpFn *f, bool wait) {{
VpJob *j = ((struct job_{g} *)f)->job;
if (!vp_job_ready(j, wait)) return ({o}){{ .has = false }};
return ({o}){{ .has = true, .v = retain_{g}(*({c} *)j->output) }};
}}
static void free_job_{g}(VpFn *f) {{ vp_job_leave(((struct job_{g} *)f)->job); vp_give(f, sizeof(struct job_{g})); }}"
            )
            .unwrap();
        }
        self.temps += 1;
        let t = format!("t{}", self.temps);
        put!(self, "struct job_{g} *{t} = vp_get(sizeof *{t});");
        put!(self, "{t}->base = (VpFn){{ 1, free_job_{g}, (void (*)(void))ask_{g} }};");
        put!(self, "{t}->job = vp_job_start(run_{g}, discard_{g}, copy_fn({input}));");
        put!(self, "vp_fn_drop({input});");
        format!("((VpFn *){t})")
    }

    /// Un canal. También es una función: recibe qué hacer y el valor por enviar.
    fn channel(&mut self, item: &Ty) -> String {
        let (c, g) = (c_type(item), tag(item));
        let opt = Ty::Opt(Box::new(item.clone()));
        self.need(&opt);
        let o = c_type(&opt);
        if self.jobs.insert(format!("chan_{g}")) {
            writeln!(
                self.lifted,
                "struct chan_{g} {{ VpFn base; VpChannel *channel; }};
static {o} use_{g}(VpFn *f, int64_t what, {o} value) {{
VpChannel *ch = ((struct chan_{g} *)f)->channel;
if (what == 0) {{
{c} *cell = vp_get(sizeof *cell);
*cell = copy_{g}(value.v);
if (vp_channel_put(ch, cell)) return ({o}){{ .has = true, .v = retain_{g}(value.v) }};
drop_{g}(*cell), vp_give(cell, sizeof *cell);
return ({o}){{ .has = false }};
}}
if (what == 3) {{ vp_channel_close(ch); return ({o}){{ .has = false }}; }}
{c} *cell = vp_channel_take(ch, what == 2);
if (!cell) return ({o}){{ .has = false }};
{o} out = {{ .has = true, .v = *cell }};
vp_give(cell, sizeof *cell);
return out;
}}
static void free_chan_{g}(VpFn *f) {{
VpChannel *ch = ((struct chan_{g} *)f)->channel;
if (vp_channel_leave(ch)) {{
for ({c} *cell; (cell = vp_channel_take(ch, false));) drop_{g}(*cell), vp_give(cell, sizeof *cell);
free(ch);
}}
vp_give(f, sizeof(struct chan_{g}));
}}
static VpFn *copy_chan_{g}(VpFn *f) {{
struct chan_{g} *r = vp_get(sizeof *r), *o = (struct chan_{g} *)f;
*r = *o, r->base.rc = 1;
vp_channel_join(o->channel);
return &r->base;
}}"
            )
            .unwrap();
        }
        self.temps += 1;
        let t = format!("t{}", self.temps);
        put!(self, "struct chan_{g} *{t} = vp_get(sizeof *{t});");
        put!(self, "{t}->base = (VpFn){{ 1, free_chan_{g}, (void (*)(void))use_{g}, copy_chan_{g} }};");
        put!(self, "{t}->channel = vp_channel_new();");
        format!("((VpFn *){t})")
    }

    /// Dos valores iguales según `eq` tienen que dar el mismo número.
    fn hash_function(&self, t: &Ty, out: &mut String) {
        let body = match t {
            Ty::List(v) => format!(
                "for (int64_t i = 0; i < v->len; i++) h = hash_{}(h, v->data[i]); h = vp_mix(h, v->len);",
                tag(v)
            ),
            Ty::Opt(v) => format!("h = v.has ? hash_{}(vp_mix(h, 1), v.v) : vp_mix(h, 0);", tag(v)),
            Ty::Struct(..) => {
                let fields = self.fields(t).into_iter().enumerate();
                fields.map(|(j, (_, t))| format!("h = hash_{}(h, v.m{j}); ", tag(&t))).collect()
            }
            Ty::Enum(..) => {
                let mut s = String::from("h = vp_mix(h, v.tag); switch (v.tag) { ");
                for (k, (_, data)) in self.cases(t).iter().enumerate() {
                    s += &format!("case {k}: ");
                    for (j, t) in data.iter().enumerate() {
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

    /// Nombre en C de una función con ciertos tipos. La primera vez la deja en
    /// la lista por escribir.
    fn func_name(&mut self, i: usize, types: &[Ty]) -> String {
        let name = self.p.funcs[i].name;
        let next = self.copies.len();
        let n = *self.copies.entry((i, types.to_vec())).or_insert(next);
        if n == next {
            if types.iter().any(|t| t.depth() > MAX_TYPE_DEPTH) {
                self.endless.get_or_insert_with(|| name.into());
            } else {
                self.queue.push((i, types.to_vec(), n));
            }
        }
        format!("fn{n}_{}", c_name(name))
    }

    /// Cómo se escribe una variable en C.
    fn local(&self, id: usize) -> String {
        let f = &self.cur;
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
        if self.parts {
            return format!("AT${}${}", s.file, source.position(s.start).0);
        }
        c_string(&format!("{}:{}", source.name, source.position(s.start).0))
    }

    fn text(&mut self, s: &str) -> String {
        self.inner += 1;
        let i = format!("{}_{}", self.owner, self.inner);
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

    fn params(&self, f: &Func) -> Vec<String> {
        let mut params = vec![];
        for (id, (name, t)) in f.locals[..f.params].iter().enumerate() {
            let by_ref = if id == 0 && f.changes_self { "*" } else { "" };
            params.push(format!("{} {by_ref}v{id}_{}", c_type(t), c_name(name)));
        }
        params
    }

    fn func(&mut self, f: Arc<Func>, n: usize) {
        (self.owner, self.inner, self.temps) = (n, 0, 0);
        let params = self.params(&f);
        let params = if params.is_empty() { "void".into() } else { params.join(", ") };
        let head = format!("static {} fn{n}_{}({params})", ret_type(&f.ret), c_name(f.name));
        writeln!(self.protos, "{head};").unwrap();
        put!(self, "{head} {{");
        if let Some(e) = &f.external {
            f.locals.iter().map(|l| &l.1).chain([&f.ret]).for_each(|t| self.need(t));
            self.external(&f, e, n);
            put!(self, "}}\n");
            return;
        }
        self.body(f, "");
        put!(self, "}}\n");
    }

    /// Escribe el contenido de una función. `before` va al comienzo. Los
    /// parámetros y las copias de una función guardada son prestados: siguen
    /// siendo de quien llamó, así que no se liberan aquí.
    fn body(&mut self, f: Arc<Func>, before: &str) {
        self.cur = f.clone();
        self.need(&f.ret);
        for (_, t) in &f.locals {
            self.need(t);
        }
        self.scopes = vec![Block { owned: vec![], is_loop: false }];
        self.out += before;
        self.block(&f.body, false);
        match &f.ret {
            Ty::Unit => self.leave(0),
            Ty::Result(t) if **t == Ty::Unit => {
                self.leave(0);
                put!(self, "return ({}){{ .ok = true }};", c_type(&f.ret));
            }
            _ => put!(self, "__builtin_unreachable();"),
        }
    }

    /// Pasa los argumentos a una función de C y trae su resultado, revisando
    /// todo lo que se puede revisar desde este lado.
    fn external(&mut self, f: &Func, e: &External, n: usize) {
        for l in e.links.iter() {
            if !self.links.contains(l) {
                self.links.push(l.clone());
            }
        }
        let at = self.at(e.span);
        // La ventana, los dibujos y el sonido son de un solo hilo.
        let shared = |l: &(String, u32)| ["window.c", "image.c", "sound.c", "font.c"].contains(&l.0.as_str());
        let from = &self.sources[e.span.file as usize].name;
        if self.tasks && from.starts_with(crate::LIBRARY_DIR) && e.links.iter().any(shared) {
            let name = Path::new(from).file_stem().unwrap().to_string_lossy().into_owned();
            put!(self, "if (vp_in_task) vp_fail(\"parallel\", \"`{name}` no se puede usar dentro de una tarea; úsalo en el programa principal\");");
        }
        let int = |signed, bits| format!("{}int{bits}_t", if signed { "" } else { "u" });
        let c_type = |t: CType| match t {
            CType::Int { signed, bits } => int(signed, bits),
            CType::F32 => "float".into(),
            CType::F64 => "double".into(),
            CType::Bool => "bool".into(),
            CType::Text | CType::OptText => "const char *".into(),
            CType::Pointer | CType::OptPointer => "void *".into(),
            CType::Ints => "const int64_t *, int64_t".into(),
            CType::Floats => "const double *, int64_t".into(),
        };
        let ret = e.ret.map_or("void".into(), c_type);
        let types: Vec<String> = e.params.iter().map(|t| c_type(*t)).collect();
        let list = |v: &[String]| if v.is_empty() { "void".to_string() } else { v.join(", ") };
        writeln!(self.protos, "{ret} vampire_c{n}({});", list(&types)).unwrap();
        // Una lista ocupa dos parámetros.
        let types: Vec<&str> = types.iter().flat_map(|t| t.split(", ")).collect();
        let params: Vec<_> = types.iter().enumerate().map(|(i, t)| format!("{t} a{i}")).collect();
        let names: Vec<_> = (0..types.len()).map(|i| format!("a{i}")).collect();
        let back = if e.ret.is_some() { "return " } else { "" };
        writeln!(
            self.bridge,
            "extern {ret} real{n}({0}) __asm__(VP_SYMBOL(\"{1}\"));\n{ret} vampire_c{n}({0}) {{ {back}real{n}({2}); }}",
            list(&params),
            f.name,
            names.join(", ")
        )
        .unwrap();

        let mut args = vec![];
        let mut after = String::new();
        for (id, t) in e.params.iter().enumerate() {
            let v = format!("v{id}_{}", c_name(f.locals[id].0));
            args.push(match t {
                CType::Int { signed: true, bits: 64 } | CType::F64 | CType::Bool | CType::Pointer => v,
                CType::Int { signed, bits } => {
                    let c = int(*signed, *bits);
                    let name = format!("{}{bits}", if *signed { "i" } else { "u" });
                    let test = if *bits == 64 { format!("{v} < 0") } else { format!("({c}){v} != {v}") };
                    put!(self, "if ({test}) vp_fail({at}, \"%lld no cabe en `{name}`\", (long long){v});");
                    v
                }
                CType::F32 => format!("(float){v}"),
                CType::OptPointer => format!("({v}.has ? {v}.v : NULL)"),
                CType::Text => {
                    put!(self, "char *s{id} = vp_to_c({v}, {at});");
                    writeln!(after, "vp_give(s{id}, {v}->len + 1);").unwrap();
                    format!("s{id}")
                }
                CType::OptText => {
                    put!(self, "char *s{id} = {v}.has ? vp_to_c({v}.v, {at}) : NULL;");
                    writeln!(after, "if (s{id}) vp_give(s{id}, {v}.v->len + 1);").unwrap();
                    format!("s{id}")
                }
                CType::Ints | CType::Floats => format!("{v}->data, {v}->len"),
            });
        }
        // Lo que C escriba en la consola va después de lo que ya escribió Vampire.
        put!(self, "if (vp_out_len) vp_flush();");
        let call = format!("vampire_c{n}({})", args.join(", "));
        let Some(t) = e.ret else {
            put!(self, "{call};\n{after}");
            return;
        };
        put!(self, "{ret} r = {call};");
        let null = format!("vp_fail({at}, \"`{}` entregó un puntero nulo\");", f.name);
        let opt = crate::codegen::c_type(&f.ret);
        let value = match t {
            CType::Int { signed: false, bits: 64 } => {
                put!(
                    self,
                    "if (r > INT64_MAX) vp_fail({at}, \"%llu no cabe en un `int`\", (unsigned long long)r);"
                );
                "(int64_t)r".into()
            }
            CType::Text | CType::Pointer => {
                put!(self, "if (!r) {null}");
                if t == CType::Text {
                    "vp_text_clean(r, (int64_t)strlen(r))".into()
                } else {
                    "r".to_string()
                }
            }
            CType::OptText => {
                format!("r ? ({opt}){{ .has = true, .v = vp_text_clean(r, (int64_t)strlen(r)) }} : ({opt}){{ .has = false }}")
            }
            CType::OptPointer => format!("({opt}){{ .has = r != NULL, .v = r }}"),
            _ => "r".into(),
        };
        // Se copia antes de soltar los argumentos: C puede entregar uno de ellos.
        put!(self, "{opt} out = {value};\n{after}return out;");
    }

    /// Una función escrita como valor. Lleva consigo una copia de las variables
    /// de afuera que usa.
    fn closure(&mut self, f: &Arc<Func>) -> String {
        self.inner += 1;
        let n = format!("{}_{}", self.owner, self.inner);
        let copies: Vec<String> = f
            .captures
            .iter()
            .map(|(o, i)| format!("retain_{}({})", tag(&f.locals[*i].1), self.local(*o)))
            .collect();

        // Se escribe aparte, y después se retoma la función actual.
        let out = std::mem::take(&mut self.out);
        let scopes = std::mem::take(&mut self.scopes);
        let pending = std::mem::take(&mut self.pending);
        let cur = self.cur.clone();
        let (mut fields, mut drops, mut loads) = (String::new(), String::new(), String::new());
        let mut clones = String::new();
        for (j, (_, id)) in f.captures.iter().enumerate() {
            let (name, t) = &f.locals[*id];
            let (c, g) = (c_type(t), tag(t));
            write!(fields, " {c} c{j};").unwrap();
            write!(drops, " drop_{g}(((struct env{n} *)f)->c{j});").unwrap();
            write!(clones, " r->c{j} = copy_{g}(((struct env{n} *)f)->c{j});").unwrap();
            writeln!(loads, "{c} v{id}_{} = ((struct env{n} *)env)->c{j};", c_name(name)).unwrap();
        }
        self.body(f.clone(), &loads);
        let body = std::mem::replace(&mut self.out, out);
        self.scopes = scopes;
        self.pending = pending;
        self.cur = cur;

        let params: String = self.params(f).iter().map(|p| format!(", {p}")).collect();
        let head = format!("static {} lam{n}(VpFn *env{params})", ret_type(&f.ret));
        if copies.is_empty() {
            write!(self.lifted, "{head} {{\n{body}}}\n{}", static_fn(&format!("lam{n}"))).unwrap();
            return format!("(&value_lam{n})");
        }
        writeln!(
            self.lifted,
            "struct env{n} {{ VpFn base;{fields} }};\nstatic void free_env{n}(VpFn *f) {{{drops} vp_give(f, sizeof(struct env{n})); }}\n{head} {{\n{body}}}"
        )
        .unwrap();
        let mut copy = String::new();
        if self.tasks {
            copy = format!(", copy_env{n}");
            writeln!(
                self.lifted,
                "static VpFn *copy_env{n}(VpFn *f) {{ struct env{n} *r = vp_get(sizeof *r); r->base = *f, r->base.rc = 1;{clones} return &r->base; }}"
            )
            .unwrap();
        }
        self.temps += 1;
        let t = format!("t{}", self.temps);
        put!(self, "struct env{n} *{t} = vp_get(sizeof *{t});");
        put!(self, "{t}->base = (VpFn){{ 1, free_env{n}, (void (*)(void))lam{n}{copy} }};");
        for (j, c) in copies.iter().enumerate() {
            put!(self, "{t}->c{j} = {c};");
        }
        format!("((VpFn *){t})")
    }

    /// Una función con nombre usada como valor.
    fn func_value(&mut self, i: usize, types: &[Ty], ty: &Ty) -> String {
        let name = self.func_name(i, types);
        let Ty::Fn(ps, r) = ty else { unreachable!() };
        let n = self.copies[&(i, types.to_vec())];
        if self.wrapped.insert(n) {
            let params: String =
                ps.iter().enumerate().map(|(j, t)| format!(", {} a{j}", c_type(t))).collect();
            let args: Vec<_> = (0..ps.len()).map(|j| format!("a{j}")).collect();
            let back = if **r == Ty::Unit { "" } else { "return " };
            let (ret, args) = (ret_type(r), args.join(", "));
            writeln!(self.lifted, "static {ret} wrap{n}(VpFn *env{params}) {{ {back}{name}({args}); }}")
                .unwrap();
            self.lifted += &static_fn(&format!("wrap{n}"));
        }
        format!("(&value_wrap{n})")
    }

    /// Lee una constante. Las simples se escriben directo; las demás se
    /// calculan la primera vez que se usan.
    fn constant(&mut self, i: usize, t: &Ty) -> String {
        let func = self.p.consts[i];
        let f = self.p.funcs[func].clone();
        // Al probar un programa ninguna se escribe directo: así cambiar una no
        // cambia a las funciones que la usan.
        if let ([Stmt::Return(Some(e))], false) = (f.body.as_slice(), self.parts) {
            match &e.kind {
                Kind::Int(_) | Kind::Float(_) | Kind::Bool(_) | Kind::Text(_) => return self.expr(e),
                Kind::Neg(v) if matches!(v.kind, Kind::Float(_)) => return format!("(-{})", self.expr(v)),
                _ => {}
            }
        }
        if self.consts.insert(i) {
            let make = self.func_name(func, &[]);
            let c = c_type(t);
            let Some(Stmt::Return(Some(e))) = f.body.first() else { unreachable!() };
            let at = self.at(e.span);
            let local = if self.tasks { "_Thread_local " } else { "" };
            let why = c_string(&format!("`{}` se calcula a partir de sí misma", f.name));
            writeln!(
                self.lifted,
                "static {c} const{i}(void) {{\nstatic {local}{c} value;\nstatic {local}char state;\n\
                 if (__builtin_expect(state != 2, 0)) {{\nif (state) vp_fail({at}, \"%s\", {why});\n\
                 state = 1, value = {make}(), state = 2;\n}}\nreturn retain_{}(value);\n}}",
                tag(t)
            )
            .unwrap();
        }
        self.temp(t, &format!("const{i}()"))
    }

    fn main(&mut self, tests: bool) {
        put!(self, "int main(int argc, char **argv) {{\nvp_start(argc, argv);");
        if tests {
            // El primer argumento es el número de la prueba.
            put!(self, "int test = argc > 1 ? atoi(argv[1]) : -1;\nvp_argc = 0;\nswitch (test) {{");
            for (n, (_, i)) in self.p.tests.iter().enumerate() {
                let name = self.func_name(*i, &[]);
                put!(self, "case {n}: {name}(); break;");
            }
            put!(self, "}}");
        } else if let Some(i) = self.p.molly {
            let name = self.func_name(i, &[]);
            put!(self, "{name}();");
        }
        put!(self, "return vp_end();\n}}");
    }

    // ---- Bloques ----

    fn own(&mut self, name: String, t: &Ty) {
        if !self.is_plain(t) {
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
        let t = self.cur.locals[id].1.clone();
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
            Stmt::AssignCall { place, func, types, value } => {
                let steps = self.indices(place);
                let (v, owned) = self.lend(&[value]);
                let p = self.pointer(place, steps);
                let name = self.func_name(*func, types);
                let new = self.temp(&place.ty, &format!("{name}(*{p}, {})", v[0]));
                self.release(vec![(format!("*{p}"), place.ty.clone())]);
                put!(self, "*{p} = {new};");
                self.release(owned);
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
                if self.parts {
                    put!(self, "if (vp_live_ready) vp_live_apply();");
                }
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
                let v = self.retain(t, &format!("{l}->data[{k}]"));
                self.declare(*var, &v);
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
                let (k, v) = (
                    self.retain(k, &format!("{d}->items[{i}].k")),
                    self.retain(v, &format!("{d}->items[{i}].v")),
                );
                self.declare(*key, &k);
                self.declare(*value, &v);
                self.block(body, false);
                self.close();
                put!(self, "}}");
                self.close();
                put!(self, "}}");
            }
            Stmt::Block(b) => {
                put!(self, "{{");
                self.block(b, false);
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
                            let t = self.cur.locals[*id].1.clone();
                            let part = self.retain(&t, &format!("{v}.u.c{c}.m{j}"));
                            self.declare(*id, &part);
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
                let ret = self.cur.ret.clone();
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
                if !self.is_plain(&e.ty) {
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
                let (v, owned) = self.lend(&[l, r]);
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
                self.release(owned);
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
                if !self.is_plain(&e.ty) {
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
                if !self.is_plain(&e.ty) {
                    self.pending.pop();
                }
            }
        }
        let mut path = self.local(p.local);
        let mut t = self.cur.locals[p.local].1.clone();
        let mut indices = indices.into_iter();
        for s in steps {
            if let Step::Field(f) = s {
                path = format!("{path}.m{f}");
                t = self.fields(&t).swap_remove(*f).1;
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
        if self.is_plain(&p.ty) {
            put!(self, "*{p2} = {v};");
            return;
        }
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
            if !self.is_plain(&e.ty) {
                self.pending.push((v.clone(), e.ty.clone()));
            }
            out.push(v);
        }
        self.pending.truncate(start);
        out
    }

    /// Como `operands`, pero para usar los valores sin quedárselos: lo que está
    /// en una variable se presta en vez de anotar otro uso. El segundo resultado
    /// son los valores que hay que liberar después con `release`.
    fn lend(&mut self, es: &[&Expr]) -> (Vec<String>, Vec<(String, Ty)>) {
        // Si calcular uno puede cambiar una variable, no se puede prestar otro.
        let safe = !es.iter().any(|e| changes(e));
        let start = self.pending.len();
        let mut out = vec![];
        for e in es {
            if safe && !self.is_plain(&e.ty) && is_place(e) {
                self.need(&e.ty);
                out.push(self.read(e, false));
                continue;
            }
            let v = self.expr(e);
            if !self.is_plain(&e.ty) {
                self.pending.push((v.clone(), e.ty.clone()));
            }
            out.push(v);
        }
        let owned = self.pending.split_off(start);
        (out, owned)
    }

    fn release(&mut self, owned: Vec<(String, Ty)>) {
        for (v, t) in owned {
            if !self.is_plain(&t) {
                put!(self, "drop_{}({v});", tag(&t));
            }
        }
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
                        let (v, owned) = self.lend(&[p]);
                        self.show(&t, &v[0], &p.ty);
                        self.release(owned);
                    }
                }
                self.pending.pop();
                t
            }
            Kind::Local(id) => {
                let v = self.local(*id);
                if self.is_plain(&e.ty) {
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
            Kind::Const(i) => self.constant(*i, &e.ty),
            Kind::Func(i, types) => self.func_value(*i, types, &e.ty),
            Kind::Closure(f) => self.closure(f),
            Kind::Call(i, types, args) => {
                // Quien recibe un parámetro no lo cambia ni lo libera.
                let (args, owned) = self.lend(&args.iter().collect::<Vec<_>>());
                let call = format!("{}({})", self.func_name(*i, types), args.join(", "));
                let r = self.call(&e.ty, &call);
                self.release(owned);
                r
            }
            Kind::CallChange(i, types, place, args) => {
                let steps = self.indices(place);
                // Aquí no se presta: el lugar que cambia puede ser parte de un argumento.
                let v = self.operands(&args.iter().collect::<Vec<_>>());
                let p = self.pointer(place, steps);
                let all: String = v.iter().map(|a| format!(", {a}")).collect();
                let call = format!("{}({p}{all})", self.func_name(*i, types));
                let r = self.call(&e.ty, &call);
                let plain: Vec<bool> = args.iter().map(|a| self.is_plain(&a.ty)).collect();
                let owned = v.into_iter().zip(args).zip(plain).filter(|a| !a.1).map(|a| a.0);
                self.release(owned.map(|(v, a)| (v, a.ty.clone())).collect());
                r
            }
            Kind::CallValue(f, args) => {
                let Ty::Fn(ps, _) = &f.ty else { unreachable!() };
                let values: Vec<_> = [&**f].into_iter().chain(args).collect();
                let (v, owned) = self.lend(&values);
                let types: String = ps.iter().map(|t| format!(", {}", c_type(t))).collect();
                let code = format!("(({} (*)(VpFn *{types})){}->code)", ret_type(&e.ty), v[0]);
                let r = self.call(&e.ty, &format!("{code}({})", v.join(", ")));
                self.release(owned);
                r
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
                    "insert" => {
                        put!(self, "insert_{g}({p}, {}, {}, {});", args[0], args[1], at(self));
                        "0".into()
                    }
                    "dict.remove" => self.temp(&e.ty, &format!("remove_{g}({p}, {})", args[0])),
                    _ => self.temp(&e.ty, &format!("remove_{g}({p}, {}, {})", args[0], at(self))),
                }
            }
            Kind::Field(..) | Kind::Index(..) => self.read(e, true),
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
                let ret = self.cur.ret.clone();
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
                if e.ty == Ty::Bool {
                    let (v, owned) = self.lend(&[l, r]);
                    let t = self.temp(&Ty::Bool, &compare(*op, &l.ty, &v[0], &v[1]));
                    self.release(owned);
                    t
                } else {
                    let v = self.operands(&[l, r]);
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
    /// Con `keep` en `false` solo lo presta, y tiene que salir de una variable.
    fn read(&mut self, e: &Expr, keep: bool) -> String {
        if let (Kind::Local(id), false) = (&e.kind, keep) {
            return self.local(*id);
        }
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
        let value =
            if self.is_plain(&e.ty) || !keep { path } else { format!("retain_{}({path})", tag(&e.ty)) };
        let t = self.temp(&e.ty, &value);
        if let Some(v) = owned {
            self.pending.pop();
            self.release(vec![(v, base.ty.clone())]);
        }
        t
    }

    /// Agrega un valor al texto `out`. No lo consume.
    fn show(&mut self, out: &str, v: &str, t: &Ty) {
        match t {
            Ty::Text => put!(self, "vp_put(&{out}, {v}->data, {v}->len);"),
            _ => put!(self, "show_{}(&{out}, {v});", tag(t)),
        }
    }

    fn builtin(&mut self, name: &str, args: &[Expr], e: &Expr) -> String {
        if let ("len", [x]) = (name, args) {
            if x.ty != Ty::Text {
                let (v, owned) = self.lend(&[x]);
                let n = self.temp(&Ty::Int, &format!("{}->len", v[0]));
                self.release(owned);
                return n;
            }
        }
        if let ("print", [x]) = (name, args) {
            if x.ty != Ty::Text {
                let out = self.temp(&Ty::Text, "vp_text_new(\"\", 0)");
                self.pending.push((out.clone(), Ty::Text));
                let (v, owned) = self.lend(&[x]);
                self.show(&out, &v[0], &x.ty);
                self.release(owned);
                self.pending.pop();
                put!(self, "vp_print({out});");
                return "0".into();
            }
        }
        let v = self.operands(&args.iter().collect::<Vec<_>>());
        let at = self.at(e.span);
        let first = args.first().map(|a| (tag(&a.ty), a.ty.clone()));
        let (g, t) = first.unwrap_or((String::new(), Ty::Unit));
        let value = match name {
            "print" => {
                put!(self, "vp_print({});", v[0]);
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
            "len" => format!("vp_text_len({})", v[0]),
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
            "files.append" | "files.delete" | "files.copy" | "files.move" | "files.make_folder" => {
                let call = format!("vp_file_{}({})", &name[6..], v.join(", "));
                let err = self.temp(&Ty::Text, &call);
                format!("{{ .ok = {err} == NULL, .err = {err} }}")
            }
            "files.size" | "files.modified" => {
                let r = self.temp(&e.ty, "{ .ok = false }");
                put!(self, "{r}.err = vp_file_{}({}, &{r}.v), {r}.ok = !{r}.err;", &name[6..], v[0]);
                return r;
            }
            "files.list" | "files.read_bytes" => {
                let (get, list) = match name {
                    "files.list" => ("vp_file_names", "vp_names"),
                    _ => ("vp_file_bytes", "vp_text_bytes"),
                };
                let err = self.temp(&Ty::Text, "NULL");
                let r = self.temp(&Ty::Text, &format!("{get}({}, &{err})", v[0]));
                format!("{{ .ok = {r} != NULL, .v = {r} ? {list}({r}) : NULL, .err = {err} }}")
            }
            "files.write_bytes" => {
                let raw = self.temp(&Ty::Text, &format!("vp_list_raw({}, {at})", v[1]));
                let err = self.temp(&Ty::Text, &format!("vp_file_write({}, {raw})", v[0]));
                format!("{{ .ok = {err} == NULL, .err = {err} }}")
            }
            "files.is_folder" => format!("vp_file_is_folder({})", v[0]),
            "text.index_of" => {
                let n = self.temp(&Ty::Int, &format!("vp_text_index_of({}, {})", v[0], v[1]));
                format!("{{ .has = {n} >= 0, .v = {n} }}")
            }
            "text.slice" => format!("vp_text_slice({}, {}, {}, {at})", v[0], v[1], v[2]),
            "list.to_text" => format!("vp_list_to_text({}, {at})", v[0]),
            "files.exists" => format!("vp_file_exists({})", v[0]),
            "args.list" => "vp_args()".into(),
            "time.zone" => "vp_time_zone()".into(),
            "time.now" => "vp_time_now()".into(),
            "time.wait" => {
                put!(self, "vp_time_wait({});", v[0]);
                return "0".into();
            }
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
            "native.start" => {
                let Ty::Fn(_, result) = &t else { unreachable!() };
                return self.task(&v[0], result);
            }
            "native.channel" => {
                let Ty::Fn(_, result) = &e.ty else { unreachable!() };
                let Ty::Opt(item) = &**result else { unreachable!() };
                return self.channel(item);
            }
            "native.cores" => "vp_cores()".into(),
            _ if name.starts_with("native.") => format!("{}({})", &name[7..], v.join(", ")),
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

fn ret_type(t: &Ty) -> String {
    if *t == Ty::Unit {
        "void".into()
    } else {
        c_type(t)
    }
}

/// Un valor que apunta a `code`, no guarda nada y nunca se libera.
fn static_fn(code: &str) -> String {
    format!("static VpFn value_{code} = {{ -1, NULL, (void (*)(void)){code} }};\n")
}

/// Si `e` es una variable o una parte de ella.
fn is_place(e: &Expr) -> bool {
    match &e.kind {
        Kind::Local(_) => true,
        Kind::Field(r, _) | Kind::Index(r, _) => is_place(r),
        _ => false,
    }
}

/// Si calcular `e` puede cambiar alguna variable de la función actual.
fn changes(e: &Expr) -> bool {
    let any = |es: &[Expr]| es.iter().any(changes);
    match &e.kind {
        Kind::Change(..) | Kind::CallChange(..) => true,
        Kind::Interp(es)
        | Kind::List(es)
        | Kind::Case(_, es)
        | Kind::Builtin(_, es)
        | Kind::Call(_, _, es) => any(es),
        Kind::CallValue(f, es) => changes(f) || any(es),
        Kind::Dict(pairs) => pairs.iter().any(|(k, v)| changes(k) || changes(v)),
        Kind::New(fields) => fields.iter().any(|f| changes(&f.1)),
        Kind::Index(a, b) | Kind::Binary(_, a, b) => changes(a) || changes(b),
        Kind::Field(e, _) | Kind::Neg(e) | Kind::Not(e) | Kind::Some(e) | Kind::Ok(e) => changes(e),
        Kind::Fail(e) | Kind::Try(e) => changes(e),
        // El contenido de una función guardada no se ejecuta aquí.
        Kind::Int(_) | Kind::Float(_) | Kind::Bool(_) | Kind::None | Kind::Text(_) => false,
        Kind::Local(_) | Kind::Const(_) | Kind::Func(..) | Kind::Closure(_) => false,
    }
}
