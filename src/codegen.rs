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
    /// Con una pregunta antes de cada instrucción, para `vampire debug`.
    debug: bool,
    /// Las variables a la vista en este punto; solo se anotan al depurar.
    seen: Vec<usize>,
    /// Está a medio calcular un valor: ahí una variable puede estar vacía.
    halfway: usize,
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
    /// Funciones para guardar y para leer cada tipo, ya escritas.
    saved: BTreeSet<(bool, Ty)>,
    saves: [String; 2],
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
    /// Saltos usados para salir de varios ciclos a la vez.
    jumps: BTreeSet<String>,
    /// La función que se está escribiendo usa `yield`: sus variables viven en
    /// `g`, para que sigan ahí la próxima vez que se la llame.
    steps: Option<Steps>,
    /// Variables que la instrucción actual usa por última vez, y el bloque que
    /// las liberaría: su valor se entrega en vez de anotar otro uso.
    last: HashMap<usize, usize>,
}

/// Una función que entrega sus valores de a uno. Cada `yield` es un estado, y
/// al volver se salta justo después de él.
#[derive(Default)]
struct Steps {
    fields: String,
    known: BTreeSet<String>,
    /// Qué liberar si se abandona en cada estado.
    frees: String,
    state: usize,
}

struct Block {
    owned: Vec<Cleanup>,
    /// El número del ciclo, si lo es.
    loop_id: Option<usize>,
    /// Cuántos valores esperaban al abrirlo.
    pending: usize,
    /// Cuántas variables estaban a la vista.
    seen: usize,
    /// Es un caso de un `switch` de C: ahí `break` no sale del ciclo.
    switch: bool,
}

/// Lo que se hace al salir de un bloque, de lo último a lo primero.
#[derive(Clone)]
enum Cleanup {
    Drop(String, Ty),
    Defer(Vec<Stmt>),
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
    pub interfaces: Vec<String>,
    pub tasks: bool,
}

fn uses_tasks(sources: &[Source]) -> bool {
    sources.iter().any(|s| s.name.starts_with(crate::LIBRARY_DIR) && s.name.ends_with("parallel.vamp"))
}

/// La biblioteca de ejecución. Lo que cada hilo tiene por separado solo cuesta
/// algo en los programas con tareas.
pub fn runtime(tasks: bool) -> String {
    let base = include_str!("../runtime/base.c");
    let math = include_str!("../runtime/math.c");
    match tasks {
        true => base.replace("VP_LOCAL ", "_Thread_local ") + math + include_str!("../runtime/tasks.c"),
        false => base.replace("VP_LOCAL ", "") + math,
    }
}

/// Si el código es para depurarlo.
pub static DEBUG: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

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
        yields: None,
    };
    let mut g = Gen {
        p,
        sources,
        parts,
        debug: DEBUG.load(std::sync::atomic::Ordering::Relaxed),
        seen: vec![],
        halfway: 0,
        tasks: uses_tasks(sources),
        jobs: BTreeSet::new(),
        out: String::new(),
        texts: String::new(),
        types: BTreeSet::new(),
        plain: HashMap::default(),
        keys: BTreeSet::new(),
        saved: BTreeSet::new(),
        saves: [String::new(), String::new()],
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
        jumps: BTreeSet::new(),
        steps: None,
        last: HashMap::default(),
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
    let mut base = if parts { String::new() } else { runtime(g.tasks) };
    if g.debug {
        let local = if g.tasks { "_Thread_local " } else { "" };
        base += &include_str!("../runtime/debug.c").replace("VP_LOCAL ", local);
    }
    let ints = match g.types.contains(&Ty::List(Box::new(Ty::Int))) {
        true => include_str!("../runtime/int_list.c"),
        false => "",
    };
    // Las funciones que guardan valores usan las de los campos, así que van después.
    let data = match g.saved.is_empty() && !g.out.contains("struct VpRead") && !g.out.contains("wr_") {
        true => String::new(),
        false => format!("{}\n{}{}", include_str!("../runtime/data.c"), g.saves[0], g.saves[1]),
    };
    let code = format!(
        "{base}\n{types}\n{list}\n{ints}\n{}\n{}\n{data}\n{}\n{}",
        g.texts, g.protos, g.lifted, g.out
    );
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
        for e in &p.enums {
            e.methods.values().for_each(|i| owners[*i] = e.name);
        }
        for ((i, types), n) in &g.copies {
            let name = c_name(&match owners[*i] {
                "" => p.funcs[*i].name.to_string(),
                owner => format!("{owner}.{}", p.funcs[*i].name),
            });
            funcs[*n] = format!("{name}${}${}", numbers[*i], tags(types));
            modules[*n] = p.files[p.funcs[*i].module];
        }
    }
    Ok(Output {
        code,
        bridge: g.bridge,
        links: g.links,
        funcs,
        modules,
        consts: own(&mut p.consts.iter().map(|i| p.funcs[*i].name)),
        const_modules: p.consts.iter().map(|i| p.files[p.funcs[*i].module]).collect(),
        structs: own(&mut p.structs.iter().map(|s| s.name)),
        enums: own(&mut p.enums.iter().map(|e| e.name)),
        interfaces: own(&mut p.interfaces.iter().map(|i| i.name)),
        tasks: g.tasks,
    })
}

/// Nombre corto de un tipo, único para cada uno.
fn tag(t: &Ty) -> String {
    match t {
        Ty::Int => "i".into(),
        Ty::Float => "f".into(),
        Ty::Bool => "b".into(),
        Ty::Float32 => "h".into(),
        Ty::Byte => "y".into(),
        Ty::Array(t, n) => format!("A{n}{}", tag(t)),
        Ty::Boxed(t) => format!("B{}", tag(t)),
        Ty::Interface(i) => format!("I{i}$"),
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
        Ty::Float32 => "float".into(),
        Ty::Byte => "uint8_t".into(),
        Ty::Interface(_) => "VpObj *".into(),
        Ty::Boxed(_) => format!("struct {} *", tag(t)),
        Ty::Text | Ty::Error => "VpText *".into(),
        Ty::Unit | Ty::Bad => "char".into(),
        Ty::Pointer => "void *".into(),
        Ty::Fn(..) => "VpFn *".into(),
        Ty::List(_) | Ty::Dict(..) => format!("struct {} *", tag(t)),
        _ => format!("struct {}", tag(t)),
    }
}

/// En qué parte del código está una instrucción. Las que no tienen valores no lo
/// saben.
fn span_of(s: &Stmt) -> Option<Span> {
    let cond = |c: &Cond| match c {
        Cond::Bool(e) | Cond::Let(_, e) => e.span,
    };
    Some(match s {
        Stmt::Let(_, e) | Stmt::Set(_, e) | Stmt::Yield(e) | Stmt::Assert(e, _) | Stmt::Expr(e) => e.span,
        Stmt::Assign { value, .. } | Stmt::AssignCall { value, .. } | Stmt::Match { value, .. } => value.span,
        Stmt::If { cond: c, .. } | Stmt::While { cond: c, .. } => cond(c),
        Stmt::Range { from, .. } => from.span,
        Stmt::Each { list, .. } => list.span,
        Stmt::Pairs { dict, .. } => dict.span,
        Stmt::Return(e) => e.as_ref()?.span,
        Stmt::Block(_) | Stmt::Break(_) | Stmt::Continue(_) | Stmt::Defer(_) => return None,
    })
}

/// Si un valor de este tipo se puede escribir.
fn shows(p: &Program, t: &Ty, deep: usize) -> bool {
    match t {
        _ if deep > 20 => true,
        Ty::Fn(..) | Ty::Pointer | Ty::Interface(_) | Ty::Result(_) | Ty::Unit | Ty::Bad | Ty::Param(..) => {
            false
        }
        Ty::List(t) | Ty::Opt(t) | Ty::Array(t, _) | Ty::Boxed(t) => shows(p, t, deep + 1),
        Ty::Dict(k, v) => shows(p, k, deep + 1) && shows(p, v, deep + 1),
        Ty::Struct(i, ts) => p.structs[*i].fields.iter().all(|f| shows(p, &f.ty.with(ts), deep + 1)),
        Ty::Enum(i, ts) => {
            p.enums[*i].cases.iter().flat_map(|c| &c.1).all(|d| shows(p, &d.1.with(ts), deep + 1))
        }
        _ => true,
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
            Ty::Int | Ty::Float | Ty::Bool | Ty::Unit | Ty::Pointer | Ty::Float32 | Ty::Byte => return true,
            Ty::Opt(t) | Ty::Array(t, _) => return self.is_plain(t),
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
            Ty::List(t) | Ty::Opt(t) | Ty::Result(t) | Ty::Array(t, _) | Ty::Boxed(t) => self.need(t),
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
        let ty = |f: &Field| match f.boxed {
            true => Ty::Boxed(Box::new(f.ty.with(args))),
            false => f.ty.with(args),
        };
        self.p.structs[*i].fields.iter().map(|f| (f.name, ty(f))).collect()
    }

    /// Casos de un `enum` y los tipos de sus datos.
    fn cases(&self, t: &Ty) -> Vec<(&'static str, Vec<Ty>)> {
        let Ty::Enum(i, args) = t else { return vec![] };
        let e = &self.p.enums[*i];
        let ty = |c: usize, (j, d): (usize, &(&str, Ty))| match e.boxed.contains(&(c, j)) {
            true => Ty::Boxed(Box::new(d.1.with(args))),
            false => d.1.with(args),
        };
        let data = |(n, c): (usize, &Case)| (c.0, c.1.iter().enumerate().map(|d| ty(n, d)).collect());
        e.cases.iter().enumerate().map(data).collect()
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
            Ty::List(t) | Ty::Opt(t) | Ty::Array(t, _) | Ty::Boxed(t) => self.need_hash(t),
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
            Ty::Array(v, n) => {
                self.shape(v, done, out);
                *out += &format!("struct {g} {{ {} v[{n}]; }};\n", c_type(v));
            }
            Ty::Boxed(v) => {
                self.shape(v, done, out);
                *out += &format!("struct {g} {{ int64_t rc; {} v; }};\n", c_type(v));
            }
            Ty::Struct(..) => {
                let fields = self.fields(t);
                // Lo que se guarda aparte puede contener este mismo tipo.
                let inline = |t: &&Ty| !matches!(t, Ty::Boxed(_));
                fields.iter().map(|f| &f.1).filter(inline).for_each(|t| self.shape(t, done, out));
                let member = |(j, (_, t)): (usize, &(&str, Ty))| format!("{} m{j}; ", c_type(t));
                let body: String = fields.iter().enumerate().map(member).collect();
                let body = if body.is_empty() { "char empty; ".into() } else { body };
                *out += &format!("struct {g} {{ {body}}};\n");
            }
            Ty::Enum(..) => {
                let cases = self.cases(t);
                let inline = |t: &&Ty| !matches!(t, Ty::Boxed(_));
                cases.iter().flat_map(|c| &c.1).filter(inline).for_each(|t| self.shape(t, done, out));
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

    /// Escribe las funciones que guardan (`write`) o leen un tipo, y todo lo que
    /// lleva dentro.
    fn save(&mut self, t: &Ty, write: bool) {
        if tag(t).len() == 1 && !matches!(t, Ty::Pointer | Ty::Error)
            || !self.saved.insert((write, t.clone()))
        {
            return;
        }
        self.need(t);
        let (g, c) = (tag(t), c_type(t));
        let can = |t: &Ty| !matches!(t, Ty::Fn(..) | Ty::Interface(_) | Ty::Pointer);
        let head = match write {
            true => format!("static void wr_{g}(VpText **out, {c} v)"),
            false => format!("static bool rd_{g}(struct VpRead *r, {c} *v)"),
        };
        self.saves[0] += &format!("{head};\n");
        let mut s = String::new();
        // Un valor tras otro entre corchetes: tuplas y datos de un caso.
        let row = |types: &[Ty], at: &str| -> (String, String) {
            let (mut w, mut r) = (String::from("vp_puts(out, \"[\");"), String::new());
            r += "int got = 0; bool first = true; if (vd_open(r, '[')) { do { ";
            for (j, t) in types.iter().enumerate() {
                let v = tag(t);
                w +=
                    &format!(" {} wr_{v}(out, v.{at}m{j});", if j > 0 { "vp_puts(out, \",\");" } else { "" });
                r += &format!("if (!vd_more(r, &first, ']') || !rd_{v}(r, &v->{at}m{j})) break; got++; ");
            }
            w += " vp_puts(out, \"]\");";
            r += "if (vd_more(r, &first, ']')) vd_bad(r, \"sobran valores\", \"\", \"\"); if (r->problem) break; ok = true; } while (0); } ";
            r += "if (!ok) { if (!r->problem) vd_bad(r, \"faltan valores\", \"\", \"\"); ";
            for (j, t) in types.iter().enumerate() {
                r += &format!("if (got > {j}) drop_{}(v->{at}m{j}); ", tag(t));
            }
            (w, r + "} ")
        };
        match t {
            Ty::List(e) | Ty::Array(e, _) => {
                self.save(e, write);
                let (x, xc) = (tag(e), c_type(e));
                let fixed = if let Ty::Array(_, n) = t { Some(*n) } else { None };
                match (write, fixed) {
                    (true, None) => s += &format!("vp_puts(out, \"[\"); for (int64_t i = 0; i < v->len; i++) {{ if (i) vp_puts(out, \",\"); wr_{x}(out, v->data[i]); }} vp_puts(out, \"]\");"),
                    (true, Some(n)) => s += &format!("vp_puts(out, \"[\"); for (int i = 0; i < {n}; i++) {{ if (i) vp_puts(out, \",\"); wr_{x}(out, v.v[i]); }} vp_puts(out, \"]\");"),
                    (false, None) => s += &format!(
                        "if (!vd_open(r, '[')) return false; struct {g} *l = new_{g}(0); bool first = true; \
                         while (vd_more(r, &first, ']')) {{ {xc} x; if (!rd_{x}(r, &x)) break; add_{g}(l, x); }} \
                         if (r->problem) return drop_{g}(l), false; return *v = l, true;"
                    ),
                    (false, Some(n)) => s += &format!(
                        "if (!vd_open(r, '[')) return false; int n = 0; bool first = true; \
                         while (vd_more(r, &first, ']')) {{ if (n == {n}) {{ vd_bad(r, \"sobran valores en un array\", \"\", \"\"); break; }} if (!rd_{x}(r, &v->v[n])) break; n++; }} \
                         if (!r->problem && n == {n}) return true; while (n) drop_{x}(v->v[--n]); return vd_bad(r, \"faltan valores en un array\", \"\", \"\");"
                    ),
                }
            }
            Ty::Dict(k, e) => {
                self.save(k, write);
                self.save(e, write);
                let (kt, x, kc, xc) = (tag(k), tag(e), c_type(k), c_type(e));
                // Con claves de texto es un objeto; con otras, una lista de pares.
                let named = **k == Ty::Text;
                let (open, close) = if named { ('{', '}') } else { ('[', ']') };
                if write {
                    let pair = match named {
                        true => format!("wr_t(out, v->items[i].k); vp_puts(out, \":\"); wr_{x}(out, v->items[i].v);"),
                        false => format!("vp_puts(out, \"[\"); wr_{kt}(out, v->items[i].k); vp_puts(out, \",\"); wr_{x}(out, v->items[i].v); vp_puts(out, \"]\");"),
                    };
                    s += &format!("vp_puts(out, \"{open}\"); bool first = true; for (int64_t i = 0; i < v->used; i++) {{ if (!v->items[i].live) continue; if (!first) vp_puts(out, \",\"); first = false; {pair} }} vp_puts(out, \"{close}\");");
                } else {
                    let pair = match named {
                        true => format!("if (!vd_key(r, &k)) break; if (!rd_{x}(r, &x)) {{ drop_t(k); break; }}"),
                        false => format!(
                            "bool one = true; if (!vd_open(r, '[') || !vd_more(r, &one, ']') || !rd_{kt}(r, &k)) break; \
                             if (!vd_more(r, &one, ']') || !rd_{x}(r, &x)) {{ drop_{kt}(k); break; }} \
                             if (vd_more(r, &one, ']') || r->problem) {{ vd_bad(r, \"un par lleva dos valores\", \"\", \"\"); drop_{kt}(k); drop_{x}(x); break; }}"
                        ),
                    };
                    s += &format!(
                        "if (!vd_open(r, '{open}')) return false; struct {g} *d = new_{g}(0); bool first = true; \
                         while (vd_more(r, &first, '{close}')) {{ {kc} k; {xc} x; {pair} put_{g}(&d, k, x); }} \
                         if (r->problem) return drop_{g}(d), false; return *v = d, true;"
                    );
                }
            }
            Ty::Opt(e) if can(e) => {
                self.save(e, write);
                let x = tag(e);
                // Un opcional dentro de otro va entre corchetes, para distinguirlos.
                let twice = matches!(**e, Ty::Opt(_));
                s += &match (write, twice) {
                    (true, false) => format!("if (v.has) wr_{x}(out, v.v); else vp_puts(out, \"null\");"),
                    (true, true) => format!("if (v.has) {{ vp_puts(out, \"[\"); wr_{x}(out, v.v); vp_puts(out, \"]\"); }} else vp_puts(out, \"null\");"),
                    (false, false) => format!("memset(v, 0, sizeof *v); if (vd_word(r, \"null\")) return true; return v->has = rd_{x}(r, &v->v);"),
                    (false, true) => format!("memset(v, 0, sizeof *v); if (vd_word(r, \"null\")) return true; if (!vd_open(r, '[') || !rd_{x}(r, &v->v)) return false; r->depth--; return v->has = vd_eat(r, ']') || vd_bad(r, \"falta `]`\", \"\", \"\");"),
                };
            }
            Ty::Boxed(e) => {
                self.save(e, write);
                let (x, xc) = (tag(e), c_type(e));
                s += &match write {
                    true => format!("wr_{x}(out, *peek_{g}(v));"),
                    false => format!("{xc} x; return rd_{x}(r, &x) ? (*v = box_{g}(x), true) : false;"),
                };
            }
            Ty::Struct(i, args) => {
                let p = self.p;
                let def = &p.structs[*i];
                let fields = self.fields(t);
                for (_, t) in fields.iter().filter(|f| can(&f.1)) {
                    self.save(t, write);
                }
                if def.tuple {
                    let types: Vec<Ty> = fields.iter().map(|f| f.1.clone()).collect();
                    let (w, r) = row(&types, "");
                    s += &if write { w } else { format!("bool ok = false; {r} return ok;") };
                } else if write {
                    s += "vp_puts(out, \"{\"); ";
                    for (n, (j, (name, t))) in fields.iter().enumerate().filter(|f| can(&f.1 .1)).enumerate()
                    {
                        let label = format!("{}\"{name}\":", if n > 0 { "," } else { "" });
                        s += &format!("vp_puts(out, {}); wr_{}(out, v.m{j}); ", c_string(&label), tag(t));
                    }
                    s += "vp_puts(out, \"}\");";
                } else {
                    let n = fields.len().max(1);
                    s += &format!("bool got[{n}]; memset(got, 0, sizeof got); bool first = true; if (!vd_open(r, '{{')) return false; ");
                    s += "while (vd_more(r, &first, '}')) { VpText *k; if (!vd_key(r, &k)) break; int j = -1; ";
                    for (j, (name, _)) in fields.iter().enumerate().filter(|f| can(&f.1 .1)) {
                        s += &format!("if (vd_is(k, {})) j = {j}; else ", c_string(name));
                    }
                    s += "{} drop_t(k); switch (j) { ";
                    for (j, (_, t)) in fields.iter().enumerate().filter(|f| can(&f.1 .1)) {
                        let x = tag(t);
                        s += &format!("case {j}: if (got[{j}]) drop_{x}(v->m{j}); got[{j}] = rd_{x}(r, &v->m{j}); break; ");
                    }
                    s += "default: vd_skip(r); } } ";
                    // Lo que falta toma su valor inicial, como al crear uno nuevo.
                    for (j, (name, t)) in fields.iter().enumerate() {
                        let field = &def.fields[j];
                        let value = match (field.default, t) {
                            (Some(f), _) => format!("{}()", self.func_name(f, args)),
                            (None, Ty::Opt(_)) => "0".into(),
                            _ => {
                                let of = format!("` de `{}`", def.name);
                                s += &format!(
                                    "if (!r->problem && !got[{j}]) vd_bad(r, \"falta el campo `\", {}, {}); ",
                                    c_string(name),
                                    c_string(&of)
                                );
                                continue;
                            }
                        };
                        let set = match (t, value.as_str()) {
                            (Ty::Boxed(_), _) => format!("v->m{j} = box_{}({value})", tag(t)),
                            (_, "0") => format!("memset(&v->m{j}, 0, sizeof v->m{j})"),
                            _ => format!("v->m{j} = {value}"),
                        };
                        s += &format!("if (!r->problem && !got[{j}]) {set}, got[{j}] = true; ");
                    }
                    s += "if (!r->problem) return true; ";
                    for (j, (_, t)) in fields.iter().enumerate() {
                        s += &format!("if (got[{j}]) drop_{}(v->m{j}); ", tag(t));
                    }
                    s += "return false;";
                }
            }
            Ty::Enum(i, _) => {
                let name = self.p.enums[*i].name;
                let cases = self.cases(t);
                for t in cases.iter().flat_map(|c| &c.1) {
                    self.save(t, write);
                }
                if write {
                    s += "switch (v.tag) { ";
                    for (k, (name, data)) in cases.iter().enumerate() {
                        s += &match data.is_empty() {
                            true => format!(
                                "case {k}: vp_puts(out, {}); break; ",
                                c_string(&format!("\"{name}\""))
                            ),
                            false => {
                                let w = row(data, &format!("u.c{k}.")).0;
                                format!(
                                    "case {k}: vp_puts(out, {}); {w} vp_puts(out, \"}}\"); break; ",
                                    c_string(&format!("{{\"{name}\":"))
                                )
                            }
                        };
                    }
                    s += "}";
                } else {
                    s += "memset(v, 0, sizeof *v); VpText *k; bool ok = false, data = vd_peek(r) == '{'; ";
                    s += "if (data ? !vd_open(r, '{') || !vd_key(r, &k) : !rd_t(r, &k)) return false; int c = -1; ";
                    for (k, (name, _)) in cases.iter().enumerate() {
                        s += &format!("if (vd_is(k, {})) c = {k}; else ", c_string(name));
                    }
                    s += &format!("vd_bad(r, \"`{name}` no tiene el caso `\", k->data ? \"\" : \"\", \"\"), vp_put(&r->problem, k->data, k->len), vp_puts(&r->problem, \"`\"); drop_t(k); v->tag = c; switch (c) {{ ");
                    for (k, (_, data)) in cases.iter().enumerate() {
                        s += &match data.is_empty() {
                            true => format!("case {k}: ok = !data || vd_bad(r, \"ese caso no lleva datos\", \"\", \"\"); break; "),
                            false => {
                                let r = row(data, &format!("u.c{k}.")).1;
                                format!("case {k}: if (!data) {{ vd_bad(r, \"a ese caso le faltan sus datos\", \"\", \"\"); break; }} {{ {r} }} break; ")
                            }
                        };
                    }
                    s += "} if (ok && data) { r->depth--; ok = vd_eat(r, '}'); if (!ok) drop_";
                    s += &format!("{g}(*v), vd_bad(r, \"falta `}}`\", \"\", \"\"); }} return ok;");
                }
            }
            // Una función o un puntero no se pueden guardar.
            _ if write => s += "(void)v, vp_puts(out, \"null\");",
            _ => {
                s += "(void)v; return vd_bad(r, \"una función o un puntero no se pueden leer\", \"\", \"\");"
            }
        }
        self.saves[1] += &format!("{head} {{ {s} }}\n");
    }

    /// Una plantilla sin su comentario, y sin las copias si no hay tareas.
    fn template<'c>(&self, code: &'c str) -> &'c str {
        let end = code.find("/* Solo en los programas con tareas").filter(|_| !self.tasks);
        &code[code.find("*/").unwrap() + 3..end.unwrap_or(code.len())]
    }

    fn type_functions(&self, t: &Ty, out: &mut String) {
        let g = tag(t);
        let c = c_type(t);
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
            Ty::Array(v, n) => {
                let (c, v) = (c_type(v), tag(v));
                let each = format!("for (int i = 0; i < {n}; i++)");
                r += &format!("{each} retain_{v}(v.v[i]);");
                d += &format!("{each} drop_{v}(v.v[i]);");
                e += &format!("{each} if (!eq_{v}(a.v[i], b.v[i])) return false; return true;");
                s += &format!("{each} {{ vp_puts(out, i ? \", \" : \"[\"); show_{v}(out, v.v[i]); }} vp_puts(out, \"]\");");
                *out += &format!(
                    "static inline {c} *at_{g}(struct {g} *a, int64_t i, const char *at) {{ \
                     if (__builtin_expect((uint64_t)i >= {n}, 0)) vp_fail(at, \"la posición %lld no existe en un array de largo {n}\", (long long)i); \
                     return &a->v[i]; }}\n"
                );
            }
            Ty::Interface(_) => {
                r += "v->rc++;";
                d += "if (--v->rc == 0) v->table->release(v);";
                e += "return a == b || (a->table->id == b->table->id && a->table->eq(a, b));";
                s += "v->table->show(out, v);";
            }
            Ty::Boxed(inner) => {
                let (c, v) = (c_type(inner), tag(inner));
                // Un opcional vacío no ocupa nada.
                let is_opt = matches!(**inner, Ty::Opt(_));
                let none = if is_opt { "if (!v.has) return NULL; " } else { "" };
                r += "if (v) v->rc++;";
                d += &format!("if (v && --v->rc == 0) {{ drop_{v}(v->v); vp_give(v, sizeof *v); }}");
                e += &format!("return a == b || (a && b && eq_{v}(a->v, b->v));");
                s += &format!("if (v) show_{v}(out, v->v); else vp_puts(out, \"none\");");
                *out += &format!(
                    "static struct {g} *box_{g}({c} v) {{ {none}struct {g} *b = vp_get(sizeof *b); b->rc = 1, b->v = v; return b; }}\n\
                     static inline {c} *peek_{g}(struct {g} *b) {{ static {c} empty; return b ? &b->v : &empty; }}\n\
                     static {c} *own_{g}(struct {g} **p) {{ struct {g} *b = *p; \
                     if (!b || b->rc > 1) {{ struct {g} *n = vp_get(sizeof *n); n->rc = 1; \
                     if (b) n->v = retain_{v}(b->v), b->rc--; else memset(&n->v, 0, sizeof n->v); *p = b = n; }} \
                     return &b->v; }}\n"
                );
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
                let name = if def.tuple { "" } else { def.name };
                s += &format!("vp_puts(out, {}); ", c_string(&format!("{name}(")));
                for (j, (name, t)) in self.fields(t).iter().enumerate() {
                    let v = tag(t);
                    r += &format!("retain_{v}(v.m{j}); ");
                    d += &format!("drop_{v}(v.m{j}); ");
                    e += &format!(" && eq_{v}(a.m{j}, b.m{j})");
                    let name = if def.tuple { String::new() } else { format!("{name}: ") };
                    let label = format!("{}{name}", if j > 0 { ", " } else { "" });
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
        if self.tasks {
            self.copy_function(t, out);
        }
    }

    /// Una copia que no comparte nada con el original, para otra tarea.
    fn copy_function(&self, t: &Ty, out: &mut String) {
        let body = match t {
            Ty::Opt(i) => format!("if (v.has) v.v = copy_{}(v.v);", tag(i)),
            Ty::Result(i) => format!("if (v.ok) v.v = copy_{}(v.v); else v.err = copy_e(v.err);", tag(i)),
            Ty::Fn(..) => "v = copy_fn(v);".into(),
            Ty::Interface(_) => "v = v->table->copy(v);".into(),
            Ty::Array(i, n) => format!("for (int i = 0; i < {n}; i++) v.v[i] = copy_{}(v.v[i]);", tag(i)),
            Ty::Boxed(i) => format!("if (v) v = box_{}(copy_{}(v->v));", tag(t), tag(i)),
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
            Ty::Array(v, n) => format!("for (int i = 0; i < {n}; i++) h = hash_{}(h, v.v[i]);", tag(v)),
            Ty::Boxed(v) => format!("h = v ? hash_{}(vp_mix(h, 1), v->v) : vp_mix(h, 0);", tag(v)),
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

    /// Si recibe la dirección de su parámetro `id` en vez de una copia, porque es
    /// grande. Mientras se ejecuta nadie más lo puede cambiar. Las funciones sin
    /// nombre se llaman sin saber cuáles son, así que reciben todo igual.
    fn by_address(&self, f: &Func, id: usize) -> bool {
        id < f.params
            && !(id == 0 && f.changes_self)
            && f.name != "fn"
            && f.yields.is_none()
            && f.external.is_none()
            && !self.fits(&f.locals[id].1, &mut 4)
    }

    /// Si un valor ocupa hasta `left` palabras; le resta las que usa.
    fn fits(&self, t: &Ty, left: &mut usize) -> bool {
        let parts = match t {
            Ty::Struct(..) | Ty::Enum(..) => self.parts(t),
            Ty::Opt(t) | Ty::Result(t) | Ty::Array(t, _) => vec![Ty::Int, (**t).clone()],
            _ if *left == 0 => return false,
            _ => {
                *left -= 1;
                return true;
            }
        };
        parts.iter().all(|t| self.fits(t, left))
    }

    /// Cómo se pasan los valores `v` a la función `i`, desde su parámetro `first`.
    /// `es` son las expresiones de las que salieron.
    fn pass(&mut self, i: usize, types: &[Ty], first: usize, v: Vec<String>, es: &[Expr]) -> Vec<String> {
        let f = self.p.funcs[i].clone();
        // Solo importan sus variables, no su contenido.
        let locals = f.locals[..f.params].iter().map(|l| (l.0, l.1.with(types))).collect();
        let (yields, external) = (f.yields.clone(), f.external.clone());
        let f = Func {
            name: f.name,
            params: f.params,
            changes_self: f.changes_self,
            locals,
            yields,
            external,
            ..Func::default()
        };
        let mut out = vec![];
        for (k, v) in v.into_iter().enumerate() {
            if !self.by_address(&f, first + k) {
                out.push(v);
                continue;
            }
            let named = v.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
            out.push(match es.get(k) {
                Some(e) if !named && !is_place(e) => {
                    let t = self.temp(&e.ty, &v);
                    format!("&{t}")
                }
                _ => format!("&{v}"),
            });
        }
        out
    }

    /// Cómo se escribe una variable en C.
    fn local(&self, id: usize) -> String {
        let f = &self.cur;
        let name = format!("v{id}_{}", c_name(f.locals[id].0));
        if self.steps.is_some() {
            format!("g->{name}")
        } else if (id == 0 && f.changes_self) || self.by_address(f, id) {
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

    /// Reserva un lugar para una variable que se usa en varias instrucciones.
    /// Entrega cómo se escribe, y lo que va delante al darle su primer valor.
    fn place_for(&mut self, name: &str, c: &str) -> (String, String) {
        let Some(s) = &mut self.steps else { return (name.into(), format!("{c} {name}")) };
        if s.known.insert(name.into()) {
            write!(s.fields, " {c} {name};").unwrap();
        }
        (format!("g->{name}"), format!("g->{name}"))
    }

    /// Como `temp`, pero el valor sigue ahí después de un `yield`.
    fn keep(&mut self, t: &Ty, value: &str) -> String {
        if self.steps.is_none() {
            return self.temp(t, value);
        }
        self.temps += 1;
        let c = self.ty(t);
        let (name, set) = self.place_for(&format!("t{}", self.temps), &c);
        put!(self, "{set} = {value};");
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
            let by_ref = if (id == 0 && f.changes_self) || self.by_address(f, id) { "*" } else { "" };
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
        if f.yields.is_some() {
            self.stepped(f, n);
            put!(self, "}}\n");
            return;
        }
        self.body(f, "");
        put!(self, "}}\n");
    }

    /// Una función con `yield`. Llamarla solo guarda sus parámetros; el trabajo
    /// lo hace la función que entrega, un paso cada vez.
    fn stepped(&mut self, f: Arc<Func>, n: usize) {
        self.cur = f.clone();
        f.locals.iter().map(|l| &l.1).chain([&f.ret]).for_each(|t| self.need(t));
        let make = std::mem::take(&mut self.out);
        self.steps = Some(Steps::default());
        self.scopes = vec![Block { owned: vec![], loop_id: None, pending: 0, seen: 0, switch: false }];
        let mut sets = String::new();
        for (id, (name, t)) in f.locals[..f.params].iter().enumerate() {
            let name = format!("v{id}_{}", c_name(name));
            let (place, _) = self.place_for(&name, &c_type(t));
            let value = self.retain(t, &name);
            writeln!(sets, "{place} = {value};").unwrap();
            self.own(place, t);
        }
        self.free_state(0);
        self.block(&f.body, None);
        self.leave(0);
        let Ty::Fn(_, item) = &f.ret else { unreachable!() };
        let item = c_type(item);
        let body = std::mem::replace(&mut self.out, make);
        let s = self.steps.take().unwrap();
        writeln!(
            self.lifted,
            "struct env{n}_g {{ VpFn base; int64_t state;{} }};
static void free_env{n}_g(VpFn *f) {{ struct env{n}_g *g = (struct env{n}_g *)f;\nswitch (g->state) {{\n{}}}\nvp_give(g, sizeof *g); }}
static {item} lam{n}_g(VpFn *env) {{ struct env{n}_g *g = (struct env{n}_g *)env;\nswitch (g->state) {{\ncase 0:;\n{body}}}
g->state = -1;\nreturn ({item}){{ .has = false }}; }}",
            s.fields, s.frees
        )
        .unwrap();
        put!(
            self,
            "struct env{n}_g *g = vp_get(sizeof *g);\ng->base = (VpFn){{ 1, free_env{n}_g, (void (*)(void))lam{n}_g }};\n\
             g->state = 0;\n{sets}return &g->base;"
        );
    }

    /// Anota qué hay que liberar si la función se abandona en este punto.
    fn free_state(&mut self, state: usize) {
        let out = std::mem::take(&mut self.out);
        self.leave(0);
        let frees = std::mem::replace(&mut self.out, out);
        writeln!(self.steps.as_mut().unwrap().frees, "case {state}: {{ {frees}break; }}").unwrap();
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
        self.scopes = vec![Block { owned: vec![], loop_id: None, pending: 0, seen: 0, switch: false }];
        self.out += before;
        self.seen.clear();
        if self.debug_here() {
            let file = self.p.files[f.module];
            let name = if matches!(f.name, "" | "fn") { "(función)" } else { f.name };
            put!(
                self,
                "VdFrame vd_f; VdFrame *vd_p __attribute__((cleanup(vd_leave))) = vd_enter(&vd_f, {}, {}, 0);",
                c_string(name),
                c_string(&self.sources[file].name)
            );
            self.seen = (0..f.params).collect();
        }
        self.block(&f.body, None);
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
            CType::Floats32 => "const float *, int64_t".into(),
            CType::Bytes => "const uint8_t *, int64_t".into(),
            CType::Func => "void *, void *".into(),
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
                CType::Func => format!("(void *){v}->code, {v}"),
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
                CType::Ints | CType::Floats | CType::Floats32 | CType::Bytes => {
                    format!("{v}->data, {v}->len")
                }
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
        let steps = self.steps.take();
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
        self.steps = steps;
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
            let f = self.p.funcs[i].with(types);
            let args: Vec<_> = (0..ps.len())
                .map(|j| format!("{}a{j}", if self.by_address(&f, j) { "&" } else { "" }))
                .collect();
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
            if let Some(kind) = self.fold(e, 0) {
                return self.expr(&Expr { kind, ..e.clone() });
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

    /// Calcula al compilar lo que ya se puede saber, como `60 * 60 * 24`.
    fn fold(&self, e: &Expr, depth: usize) -> Option<Kind> {
        if depth > 64 {
            return None;
        }
        let get = |e: &Expr| self.fold(e, depth + 1);
        Some(match &e.kind {
            k @ (Kind::Int(_) | Kind::Float(_) | Kind::Bool(_) | Kind::Text(_)) => k.clone(),
            Kind::Const(i) => match self.p.funcs[self.p.consts[*i]].body.as_slice() {
                [Stmt::Return(Some(e))] => get(e)?,
                _ => return None,
            },
            Kind::Neg(v) => match get(v)? {
                Kind::Int(n) => Kind::Int(n.checked_neg()?),
                Kind::Float(n) => Kind::Float(-n),
                _ => return None,
            },
            Kind::Not(v) => match get(v)? {
                Kind::Bool(b) => Kind::Bool(!b),
                _ => return None,
            },
            Kind::Binary(op, l, r) => match (get(l)?, get(r)?) {
                (Kind::Int(a), Kind::Int(b)) => Kind::Int(match op {
                    BinOp::Add => a.checked_add(b)?,
                    BinOp::Sub => a.checked_sub(b)?,
                    BinOp::Mul => a.checked_mul(b)?,
                    BinOp::Div => a.checked_div(b)?,
                    BinOp::Rem => a.checked_rem(b)?,
                    BinOp::BitAnd => a & b,
                    BinOp::BitOr => a | b,
                    BinOp::BitXor => a ^ b,
                    BinOp::Shl if (0..64).contains(&b) => a << b,
                    BinOp::Shr if (0..64).contains(&b) => a >> b,
                    _ => return None,
                }),
                (Kind::Float(a), Kind::Float(b)) if e.ty == Ty::Float => {
                    let n = match op {
                        BinOp::Add => a + b,
                        BinOp::Sub => a - b,
                        BinOp::Mul => a * b,
                        BinOp::Div => a / b,
                        _ => return None,
                    };
                    Kind::Float(Some(n).filter(|n| n.is_finite())?)
                }
                (Kind::Text(a), Kind::Text(b)) if *op == BinOp::Add => Kind::Text(a + &b),
                _ => return None,
            },
            _ => return None,
        })
    }

    fn main(&mut self, tests: bool) {
        put!(
            self,
            "int main(int argc, char **argv) {{\nvp_start(argc, argv);{}",
            if self.debug { "\nvd_start();" } else { "" }
        );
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
            self.scopes.last_mut().unwrap().owned.push(Cleanup::Drop(name, t.clone()));
        }
    }

    /// Sale de los bloques desde `from` hacia adentro: libera lo que esperaba y
    /// sus variables, y ejecuta sus `defer`.
    fn leave(&mut self, from: usize) {
        for (name, t) in self.pending[self.scopes[from].pending..].iter().rev() {
            writeln!(self.out, "drop_{}({name});", tag(t)).unwrap();
        }
        for i in (from..self.scopes.len()).rev() {
            for j in (0..self.scopes[i].owned.len()).rev() {
                match &self.scopes[i].owned[j] {
                    Cleanup::Drop(name, t) => writeln!(self.out, "drop_{}({name});", tag(t)).unwrap(),
                    Cleanup::Defer(b) => {
                        let b = b.clone();
                        put!(self, "{{");
                        self.block(&b, None);
                        put!(self, "}}");
                    }
                }
            }
        }
    }

    fn block(&mut self, b: &[Stmt], loop_id: Option<usize>) {
        self.open(loop_id);
        let outside = std::mem::take(&mut self.last);
        let uses = if self.debug || self.steps.is_some() { vec![] } else { last_uses(b) };
        for (i, s) in b.iter().enumerate() {
            self.last.clear();
            let here = self.scopes.len() - 1;
            for id in uses.get(i).into_iter().flatten() {
                if self.owner_of(*id, here..here + 1).is_some() {
                    self.last.insert(*id, here);
                }
            }
            if self.debug {
                self.ask_debugger(s);
            }
            let before = self.seen.len();
            self.stmt(s);
            // Las variables de un ciclo terminan con él.
            if !matches!(s, Stmt::Let(..)) {
                self.seen.truncate(before);
            }
        }
        self.last = outside;
        self.close();
    }

    /// Cuál de esos bloques libera una variable.
    fn owner_of(&self, id: usize, blocks: std::ops::Range<usize>) -> Option<usize> {
        let name = self.local(id);
        let frees = |c: &Cleanup| matches!(c, Cleanup::Drop(n, _) if *n == name);
        blocks.into_iter().find(|i| self.scopes[*i].owned.iter().any(frees))
    }

    /// Al salir de la función, lo que entrega `e` se puede sacar de sus variables.
    fn giving(&mut self, e: &Expr) {
        self.last.clear();
        let waits = |b: &Block| b.owned.iter().any(|c| matches!(c, Cleanup::Defer(_)));
        if self.debug || self.steps.is_some() || self.scopes.iter().any(waits) {
            return;
        }
        let mut uses = HashMap::default();
        count_uses(e, false, &mut uses);
        for (id, n) in uses {
            if let (1, Some(block)) = (n, self.owner_of(id, 0..self.scopes.len())) {
                self.last.insert(id, block);
            }
        }
    }

    /// Solo se para en el código de quien programa, no en las bibliotecas.
    fn debug_here(&self) -> bool {
        self.debug && self.steps.is_none() && {
            let name = &self.sources[self.p.files[self.cur.module]].name;
            !name.starts_with(crate::LIBRARY_DIR)
        }
    }

    /// Antes de una instrucción, muestra las variables si hay que parar.
    fn ask_debugger(&mut self, s: &Stmt) {
        let Some(span) = span_of(s).filter(|_| self.halfway == 0 && self.debug_here()) else { return };
        let line = self.sources[span.file as usize].position(span.start).0;
        put!(self, "if (vd_here({line})) {{ VpText *vd = vp_text_new(\"\", 0); int64_t vn;");
        let mut names: Vec<&str> = vec![];
        for id in self.seen.clone().into_iter().rev() {
            let (name, t) = self.cur.locals[id].clone();
            // Una variable puede tapar a otra con el mismo nombre.
            if !name.starts_with(char::is_alphabetic) || names.contains(&name) || !shows(self.p, &t, 0) {
                continue;
            }
            names.push(name);
            self.need(&t);
            put!(self, "vn = vd_variable(&vd, {}, {});", c_string(name), c_string(&self.type_name(&t)));
            let v = self.local(id);
            self.show("vd", &v, &t);
            put!(self, "vd_value_end(&vd, vn);");
        }
        put!(self, "vd_done(vd); }}");
    }

    /// El nombre de un tipo, para quien depura.
    fn type_name(&self, t: &Ty) -> String {
        let all = |ts: &[Ty]| ts.iter().map(|t| self.type_name(t)).collect::<Vec<_>>().join(", ");
        match t {
            Ty::List(t) => format!("list[{}]", self.type_name(t)),
            Ty::Array(t, n) => format!("array[{}, {n}]", self.type_name(t)),
            Ty::Dict(k, v) => format!("dict[{}, {}]", self.type_name(k), self.type_name(v)),
            Ty::Opt(t) => format!("{}?", self.type_name(t)),
            Ty::Boxed(t) => self.type_name(t),
            Ty::Struct(i, ts) if self.p.structs[*i].tuple => format!("({})", all(ts)),
            Ty::Struct(i, _) => self.p.structs[*i].name.into(),
            Ty::Enum(i, _) => self.p.enums[*i].name.into(),
            Ty::Interface(i) => self.p.interfaces[*i].name.into(),
            t => format!("{t:?}").to_lowercase(),
        }
    }

    fn open(&mut self, loop_id: Option<usize>) {
        self.scopes.push(Block {
            owned: vec![],
            loop_id,
            pending: self.pending.len(),
            seen: self.seen.len(),
            switch: false,
        });
    }

    fn new_loop(&mut self) -> usize {
        self.temps += 1;
        self.temps
    }

    /// El lugar al que salta un `break` o `continue` que cruza varios ciclos.
    fn landing(&mut self, what: &str, id: usize) {
        let label = format!("{what}{id}");
        if self.jumps.remove(&label) {
            put!(self, "{label}:;");
        }
    }

    fn close(&mut self) {
        self.leave(self.scopes.len() - 1);
        let b = self.scopes.pop().unwrap();
        self.seen.truncate(b.seen);
    }

    fn declare(&mut self, id: usize, value: &str) {
        let t = self.cur.locals[id].1.clone();
        let c = self.ty(&t);
        let (name, set) = self.variable(id, &c);
        put!(self, "{set} = {value};");
        self.own(name, &t);
    }

    fn variable(&mut self, id: usize, c: &str) -> (String, String) {
        let name = format!("v{id}_{}", c_name(self.cur.locals[id].0));
        if self.debug {
            self.seen.push(id);
        }
        self.place_for(&name, c)
    }

    // ---- Instrucciones ----

    fn stmt(&mut self, s: &Stmt) {
        match s {
            Stmt::Let(id, value) => {
                let v = self.expr(value);
                self.declare(*id, &v);
            }
            Stmt::Set(id, value) => {
                let v = self.expr(value);
                put!(self, "{} = {v};", self.local(*id));
            }
            Stmt::Defer(b) => self.scopes.last_mut().unwrap().owned.push(Cleanup::Defer(b.clone())),
            Stmt::Yield(value) => {
                let v = self.expr(value);
                let s = self.steps.as_mut().unwrap();
                s.state += 1;
                let state = s.state;
                self.free_state(state);
                let Ty::Fn(_, item) = &self.cur.clone().ret else { unreachable!() };
                let item = c_type(item);
                put!(
                    self,
                    "g->state = {state};\nreturn ({item}){{ .has = true, .v = {v} }};\ncase {state}:;"
                );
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
                let all = self.pass(*func, types, 0, vec![format!("(*{p})"), v[0].clone()], &[]);
                let new = self.temp(&place.ty, &format!("{name}({})", all.join(", ")));
                self.release(vec![(format!("*{p}"), place.ty.clone())]);
                put!(self, "*{p} = {new};");
                self.release(owned);
            }
            Stmt::If { cond, then, other } => {
                put!(self, "{{");
                self.cond(cond, then, None, |g| {
                    if !other.is_empty() {
                        g.block(other, None);
                    }
                });
                put!(self, "}}");
            }
            Stmt::While { cond, body } => {
                put!(self, "while (1) {{");
                if self.parts {
                    put!(self, "if (vp_live_ready) vp_live_apply();");
                }
                let id = self.new_loop();
                self.cond(cond, body, Some(id), |g| put!(g, "break;"));
                self.landing("cont", id);
                put!(self, "}}");
                self.landing("brk", id);
            }
            Stmt::Range { var, from, to, step, inclusive, body, span } => {
                put!(self, "{{");
                let a = self.expr(from);
                let a = self.temp(&Ty::Int, &a);
                let b = self.expr(to);
                let b = self.keep(&Ty::Int, &b);
                let id = self.new_loop();
                let (k, start) = self.place_for(&format!("k{id}"), "int64_t");
                let eq = if *inclusive { "=" } else { "" };
                let (test, next) = match step {
                    None => (format!("{k} <{eq} {b}"), format!("{k}++")),
                    Some(s) if matches!(s.kind, Kind::Int(_)) => {
                        let Kind::Int(n) = &s.kind else { unreachable!() };
                        let sign = if *n > 0 { "<" } else { ">" };
                        (format!("{k} {sign}{eq} {b}"), format!("{k} += {}", int(*n)))
                    }
                    Some(s) => {
                        let s = self.expr(s);
                        let s = self.keep(&Ty::Int, &s);
                        let at = self.at(*span);
                        put!(
                            self,
                            "if (!{s}) vp_fail({at}, \"con `step 0` este ciclo no avanzaría nunca\");"
                        );
                        (format!("{s} > 0 ? {k} <{eq} {b} : {k} >{eq} {b}"), format!("{k} += {s}"))
                    }
                };
                put!(self, "for ({start} = {a}; {test}; {next}) {{");
                self.open(Some(id));
                self.declare(*var, &k);
                self.block(body, None);
                self.close();
                self.landing("cont", id);
                put!(self, "}}\n}}");
                self.landing("brk", id);
            }
            Stmt::Each { index, var, list, body } => {
                put!(self, "{{");
                self.open(None);
                let l = self.expr(list);
                let l = if self.steps.is_some() { self.keep(&list.ty, &l) } else { l };
                self.own(l.clone(), &list.ty);
                let id = self.new_loop();
                let (k, start) = self.place_for(&format!("k{id}"), "int64_t");
                let value = match &list.ty {
                    Ty::List(t) => {
                        put!(self, "for ({start} = 0; {k} < {l}->len; {k}++) {{");
                        self.retain(t, &format!("{l}->data[{k}]"))
                    }
                    Ty::Array(t, n) => {
                        put!(self, "for ({start} = 0; {k} < {n}; {k}++) {{");
                        self.retain(t, &format!("{l}.v[{k}]"))
                    }
                    Ty::Fn(_, item) => {
                        put!(self, "for ({start} = 0;; {k}++) {{");
                        let c = c_type(item);
                        let r = self.temp(item, &format!("(({c} (*)(VpFn *)){l}->code)({l})"));
                        put!(self, "if (!{r}.has) break;");
                        format!("{r}.v")
                    }
                    _ => unreachable!(),
                };
                self.open(Some(id));
                if let Some(i) = index {
                    self.declare(*i, &k);
                }
                self.declare(*var, &value);
                self.block(body, None);
                self.close();
                self.landing("cont", id);
                put!(self, "}}");
                self.landing("brk", id);
                self.close();
                put!(self, "}}");
            }
            Stmt::Pairs { key, value, dict, body } => {
                put!(self, "{{");
                self.open(None);
                let d = self.expr(dict);
                let d = if self.steps.is_some() { self.keep(&dict.ty, &d) } else { d };
                self.own(d.clone(), &dict.ty);
                let Ty::Dict(k, v) = &dict.ty else { unreachable!() };
                let id = self.new_loop();
                let (i, start) = self.place_for(&format!("k{id}"), "int64_t");
                put!(
                    self,
                    "for ({start} = 0; {i} < {d}->used; {i}++) {{\nif (!{d}->items[{i}].live) continue;"
                );
                self.open(Some(id));
                let (k, v) = (
                    self.retain(k, &format!("{d}->items[{i}].k")),
                    self.retain(v, &format!("{d}->items[{i}].v")),
                );
                self.declare(*key, &k);
                self.declare(*value, &v);
                self.block(body, None);
                self.close();
                self.landing("cont", id);
                put!(self, "}}");
                self.landing("brk", id);
                self.close();
                put!(self, "}}");
            }
            Stmt::Block(b) => {
                put!(self, "{{");
                self.block(b, None);
                put!(self, "}}");
            }
            Stmt::Match { value, arms, other } => self.matching(value, arms, other),
            Stmt::Return(value) => {
                let ret = self.cur.ret.clone();
                match value {
                    Some(v) => {
                        self.giving(v);
                        let blocks: Vec<usize> = self.last.values().copied().collect();
                        let owned: Vec<_> = blocks.iter().map(|b| self.scopes[*b].owned.clone()).collect();
                        let v = self.expr(v);
                        // Se guarda antes de liberar las variables.
                        let v = self.temp(&ret, &v);
                        self.leave(0);
                        put!(self, "return {v};");
                        // El código que sigue es de otro camino: ahí siguen vivas.
                        self.last.clear();
                        for (b, owned) in blocks.into_iter().zip(owned) {
                            self.scopes[b].owned = owned;
                        }
                    }
                    None => {
                        self.leave(0);
                        match ret {
                            Ty::Fn(_, item) if self.steps.is_some() => {
                                let item = c_type(&item);
                                put!(self, "g->state = -1;\nreturn ({item}){{ .has = false }};")
                            }
                            Ty::Unit => put!(self, "return;"),
                            _ => put!(self, "return ({}){{ .ok = true }};", c_type(&ret)),
                        }
                    }
                }
            }
            Stmt::Break(level) | Stmt::Continue(level) => {
                let loops = self.scopes.iter().enumerate().rev().filter(|b| b.1.loop_id.is_some());
                let from = loops.map(|b| b.0).nth(*level).unwrap();
                let id = self.scopes[from].loop_id.unwrap();
                self.leave(from);
                let stops = matches!(s, Stmt::Break(_));
                let inside = stops && self.scopes[from..].iter().any(|b| b.switch);
                if *level == 0 && !inside {
                    put!(self, "{};", if stops { "break" } else { "continue" });
                } else {
                    let label = format!("{}{id}", if stops { "brk" } else { "cont" });
                    put!(self, "goto {label};");
                    self.jumps.insert(label);
                }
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

    fn matching(&mut self, value: &Expr, arms: &[Arm], other: &[Stmt]) {
        put!(self, "{{");
        self.open(None);
        // Con condiciones, un caso que no se cumple tiene que probar los que siguen.
        let guarded = arms.iter().any(|a| a.guard.is_some());
        let simple = !guarded && self.steps.is_none();
        let v = if simple && !self.is_plain(&value.ty) && is_place(value) && !changes(value) {
            // Solo se mira antes de entrar a un caso, así que no hace falta una copia.
            self.need(&value.ty);
            let path = self.read(value, false);
            self.temps += 1;
            let p = format!("p{}", self.temps);
            put!(self, "{} *{p} = &{path};", c_type(&value.ty));
            format!("(*{p})")
        } else {
            let v = self.expr(value);
            let v = if self.steps.is_some() { self.keep(&value.ty, &v) } else { v };
            self.own(v.clone(), &value.ty);
            v
        };
        if simple && self.switches(value, arms) {
            self.switch(&v, value, arms, other);
            self.close();
            put!(self, "}}");
            return;
        }
        let end = self.new_loop();
        for arm in arms {
            let mut tests = vec![];
            for pattern in &arm.patterns {
                tests.push(match pattern {
                    Pattern::Case(c, _) => format!("{v}.tag == {c}"),
                    Pattern::Int(n) => format!("{v} == {}", int(*n)),
                    Pattern::Range(a, b) => format!("({v} >= {} && {v} <= {})", int(*a), int(*b)),
                    Pattern::Bool(b) => format!("{v} == {b}"),
                    Pattern::Text(s) => {
                        let t = self.text(s);
                        format!("eq_t({v}, {t})")
                    }
                });
            }
            put!(self, "if ({}) {{", tests.join(" || "));
            self.open(None);
            self.bind(&v, &value.ty, arm);
            if let Some(g) = &arm.guard {
                let g = self.expr(g);
                put!(self, "if ({g}) {{");
                self.block(&arm.body, None);
                self.leave(self.scopes.len() - 1);
                put!(self, "goto end{end};\n}}");
                self.close();
                put!(self, "}}");
                continue;
            }
            self.block(&arm.body, None);
            self.close();
            match guarded {
                true => put!(self, "goto end{end};\n}}"),
                false => put!(self, "}} else"),
            }
        }
        put!(self, "{{");
        self.block(other, None);
        put!(self, "}}");
        if guarded {
            put!(self, "end{end}:;");
        }
        self.close();
        put!(self, "}}");
    }

    /// Guarda en variables los datos del caso, los que se usan.
    fn bind(&mut self, v: &str, t: &Ty, arm: &Arm) {
        let [Pattern::Case(c, locals)] = arm.patterns.as_slice() else { return };
        if locals.is_empty() {
            return;
        }
        let mut uses = Uses::default();
        arm.guard.iter().for_each(|g| count_uses(g, true, &mut uses));
        arm.body.iter().for_each(|s| stmt_uses(s, true, &mut uses));
        let types = self.cases(t).swap_remove(*c).1;
        for (j, (id, stored)) in locals.iter().zip(types).enumerate() {
            if !uses.contains_key(id) && !self.debug {
                continue;
            }
            let t = self.cur.locals[*id].1.clone();
            let mut part = format!("{v}.u.c{c}.m{j}");
            if let Ty::Boxed(_) = stored {
                part = format!("(*peek_{}({part}))", tag(&stored));
            }
            let part = self.retain(&t, &part);
            self.declare(*id, &part);
        }
    }

    /// Si un `match` se puede escribir como un `switch`, que salta directo al caso.
    /// C no deja que dos casos incluyan el mismo número.
    fn switches(&self, value: &Expr, arms: &[Arm]) -> bool {
        let mut seen: Vec<(i64, i64)> = vec![];
        for p in arms.iter().flat_map(|a| &a.patterns) {
            seen.push(match p {
                Pattern::Case(c, _) => (*c as i64, *c as i64),
                Pattern::Int(n) => (*n, *n),
                Pattern::Range(a, b) => (*a, *b),
                Pattern::Text(_) | Pattern::Bool(_) => return false,
            });
        }
        seen.sort_unstable();
        matches!(value.ty, Ty::Enum(..) | Ty::Int)
            && arms.len() > 1
            && seen.windows(2).all(|w| w[0].1 < w[1].0)
    }

    fn switch(&mut self, v: &str, value: &Expr, arms: &[Arm], other: &[Stmt]) {
        let (of, mut left) = match &value.ty {
            Ty::Enum(i, _) => (format!("{v}.tag"), self.p.enums[*i].cases.len()),
            _ => (v.to_string(), usize::MAX),
        };
        put!(self, "switch ({of}) {{");
        for arm in arms {
            left -= arm.patterns.len();
            let cases = arm.patterns.iter().map(|p| match p {
                Pattern::Case(c, _) => format!("case {c}: "),
                Pattern::Int(n) => format!("case {}: ", int(*n)),
                Pattern::Range(a, b) => format!("case {} ... {}: ", int(*a), int(*b)),
                _ => unreachable!(),
            });
            put!(self, "{}{{", cases.collect::<String>());
            self.open(None);
            self.scopes.last_mut().unwrap().switch = true;
            self.bind(v, &value.ty, arm);
            self.block(&arm.body, None);
            self.close();
            put!(self, "}} break;");
        }
        if left == 0 {
            put!(self, "default: __builtin_unreachable();\n}}");
            return;
        }
        put!(self, "default: {{");
        self.open(None);
        self.scopes.last_mut().unwrap().switch = true;
        self.block(other, None);
        self.close();
        put!(self, "}}\n}}");
    }

    /// Escribe `if (cond) { then } else { other }`.
    fn cond(&mut self, c: &Cond, then: &[Stmt], loop_id: Option<usize>, other: impl FnOnce(&mut Self)) {
        match c {
            Cond::Bool(e) => {
                let v = self.expr(e);
                put!(self, "if ({v}) {{");
                self.block(then, loop_id);
                put!(self, "}} else {{");
            }
            Cond::Let(id, e) => {
                let v = self.expr(e);
                let fails = matches!(e.ty, Ty::Result(_));
                put!(self, "if ({v}.{}) {{", if fails { "ok" } else { "has" });
                self.open(loop_id);
                self.declare(*id, &format!("{v}.v"));
                self.block(then, None);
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
                if let Ty::Boxed(inner) = &t {
                    path = format!("(*own_{}(&{path}))", tag(&t));
                    t = (**inner).clone();
                }
                continue;
            }
            let g = tag(&t);
            if let (Ty::Array(e, _), Step::Index(_, span)) = (&t, s) {
                path = format!("(*at_{g}(&{path}, {}, {}))", indices.next().unwrap(), self.at(*span));
                t = (**e).clone();
                continue;
            }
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
        self.lend_apart(es, None)
    }

    /// Lo mismo, cuando se está por cambiar algo de la variable `changing`: lo que
    /// sale de ella no se presta.
    fn lend_apart(&mut self, es: &[&Expr], changing: Option<usize>) -> (Vec<String>, Vec<(String, Ty)>) {
        // Si calcular uno puede cambiar una variable, no se puede prestar otro.
        let safe = !es.iter().any(|e| changes(e));
        let start = self.pending.len();
        let mut out = vec![];
        for e in es {
            if safe && !self.is_plain(&e.ty) && is_place(e) && (changing.is_none() || root(e) != changing) {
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
            Kind::Float(n) => {
                let end = if e.ty == Ty::Float32 { "f" } else { "" };
                if n.is_sign_negative() {
                    format!("({n:e}{end})")
                } else {
                    format!("{n:e}{end}")
                }
            }
            Kind::Bool(b) => b.to_string(),
            Kind::None => format!("(({}){{ .has = false }})", c_type(&e.ty)),
            Kind::Text(s) => self.text(s),
            Kind::Interp(parts) => {
                // El lugar que seguramente va a ocupar, para no agrandarlo varias veces.
                let size = |p: &Expr| if let Kind::Text(s) = &p.kind { s.len() } else { 16 };
                let room: usize = parts.iter().map(size).sum();
                let t = self.temp(&Ty::Text, &format!("vp_text_room({room})"));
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
                    return v;
                }
                if let Some(block) = self.last.remove(id) {
                    self.scopes[block].owned.retain(|c| !matches!(c, Cleanup::Drop(n, _) if *n == v));
                    return v;
                }
                self.temp(&e.ty, &format!("retain_{}({v})", tag(&e.ty)))
            }
            Kind::List(items) if matches!(e.ty, Ty::Array(..)) => {
                let v = self.operands(&items.iter().collect::<Vec<_>>());
                self.temp(&e.ty, &format!("{{ .v = {{ {} }} }}", v.join(", ")))
            }
            Kind::Repeat(value, count) => {
                let v = self.operands(&[value, count]);
                let first = self.temp(&value.ty, &v[0]);
                let again = self.retain(&value.ty, &first);
                let out = match e.ty {
                    Ty::Array(_, n) => {
                        self.temps += 1;
                        let out = format!("t{}", self.temps);
                        put!(
                            self,
                            "{} {out};\nfor (int64_t i = 0; i < {n}; i++) {out}.v[i] = {again};",
                            c_type(&e.ty)
                        );
                        out
                    }
                    _ => {
                        let n = self.temp(&Ty::Int, &v[1]);
                        let at = at(self);
                        put!(self, "if ({n} < 0) vp_fail({at}, \"una lista no puede tener %lld elementos\", (long long){n});");
                        let out = self.temp(&e.ty, &format!("new_{}({n})", tag(&e.ty)));
                        put!(
                            self,
                            "for (int64_t i = 0; i < {n}; i++) {out}->data[i] = {again};\n{out}->len = {n};"
                        );
                        out
                    }
                };
                self.release(vec![(first, value.ty.clone())]);
                out
            }
            Kind::Block(stmts, slot) => {
                let name = slot.map(|id| {
                    let t = self.cur.locals[id].1.clone();
                    let c = self.ty(&t);
                    let (name, _) = self.variable(id, &c);
                    if self.steps.is_none() {
                        put!(self, "{c} {name};");
                    }
                    name
                });
                put!(self, "{{");
                self.halfway += 1;
                self.block(stmts, None);
                self.halfway -= 1;
                put!(self, "}}");
                name.unwrap_or("0".into())
            }
            Kind::Object(v) => {
                let Ty::Interface(i) = e.ty else { unreachable!() };
                let x = self.expr(v);
                self.object(&v.ty, Some(i), &x)
            }
            Kind::ErrorWith(v, text) => {
                let x = self.operands(&[v, text]);
                let object = self.object(&v.ty, None, &x[0]);
                self.temp(&Ty::Error, &format!("vp_error_with({}, {object})", x[1]))
            }
            Kind::Unwrap(v) => {
                let Ty::Opt(want) = &e.ty else { unreachable!() };
                let x = self.expr(v);
                let x = self.temp(&v.ty, &x);
                self.temps += 1;
                let o = format!("o{}", self.temps);
                let from = if v.ty == Ty::Error { format!("vp_error_object({x})") } else { x.clone() };
                self.object_type(want);
                let (g, id) = (tag(want), self.type_id(want));
                put!(self, "VpObj *{o} = {from};");
                let r = self.temp(&e.ty, "{ .has = false }");
                let inside = self.retain(want, &format!("((struct obj_{g} *){o})->v"));
                put!(self, "if ({o} && {o}->table->id == {id}) {r}.has = true, {r}.v = {inside};");
                self.release(vec![(x, v.ty.clone())]);
                r
            }
            Kind::CallObject(n, args) => {
                let (v, owned) = self.lend(&args.iter().collect::<Vec<_>>());
                let types: String = args[1..].iter().map(|a| format!(", {}", c_type(&a.ty))).collect();
                let code = format!("(({} (*)(VpObj *{types})){}->table->calls[{n}])", ret_type(&e.ty), v[0]);
                let r = self.call(&e.ty, &format!("{code}({})", v.join(", ")));
                self.release(owned);
                r
            }
            Kind::CallObjectChange(n, place, args) => {
                let steps = self.indices(place);
                let v = self.operands(&args.iter().collect::<Vec<_>>());
                let p = self.pointer(place, steps);
                let types: String = args.iter().map(|a| format!(", {}", c_type(&a.ty))).collect();
                let all: String = v.iter().map(|a| format!(", {a}")).collect();
                let code =
                    format!("(({} (*)(VpObj *{types}))vp_obj_own({p})->table->calls[{n}])", ret_type(&e.ty));
                let r = self.call(&e.ty, &format!("{code}(*{p}{all})"));
                self.release(v.into_iter().zip(args).map(|(v, a)| (v, a.ty.clone())).collect());
                r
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
                let (v, owned) = self.lend(&args.iter().collect::<Vec<_>>());
                let v = self.pass(*i, types, 0, v, args);
                let call = format!("{}({})", self.func_name(*i, types), v.join(", "));
                let r = self.call(&e.ty, &call);
                self.release(owned);
                r
            }
            Kind::CallChange(i, types, place, args) => {
                let steps = self.indices(place);
                // No se presta lo que puede ser parte del lugar que cambia.
                let (v, owned) = self.lend_apart(&args.iter().collect::<Vec<_>>(), Some(place.local));
                let v = self.pass(*i, types, 1, v, args);
                let p = self.pointer(place, steps);
                let all: String = v.iter().map(|a| format!(", {a}")).collect();
                let call = format!("{}({p}{all})", self.func_name(*i, types));
                let r = self.call(&e.ty, &call);
                self.release(owned);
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
                let types = self.fields(&e.ty);
                let set: Vec<_> = fields
                    .iter()
                    .zip(&v)
                    .map(|((f, _), v)| format!(".m{f} = {}", stored(&types[*f].1, v)))
                    .collect();
                let set = if set.is_empty() { "0".into() } else { set.join(", ") };
                self.temp(&e.ty, &format!("{{ {set} }}"))
            }
            Kind::Case(c, data) => {
                let v = self.operands(&data.iter().collect::<Vec<_>>());
                let types = self.cases(&e.ty).swap_remove(*c).1;
                let v: Vec<_> = v.iter().zip(&types).map(|(v, t)| stored(t, v)).collect();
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
            Kind::Flip(v) => {
                let v = self.expr(v);
                self.temp(&Ty::Int, &format!("~{v}"))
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
                let stops = matches!(r.kind, Kind::Builtin("panic", _));
                let r = self.expr(r);
                put!(self, "{}\n}}", if stops { String::new() } else { format!("{t} = {r};") });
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
            BinOp::BitAnd | BinOp::BitOr | BinOp::BitXor => return format!("{a} {} {b}", op.symbol()),
            BinOp::Shl => return format!("vp_shl({a}, {b})"),
            BinOp::Shr => return format!("vp_shr({a}, {b})"),
            _ => "rem",
        };
        match t {
            Ty::Int => format!("vp_{name}({a}, {b}, {})", self.at(span)),
            Ty::Float | Ty::Float32 if op == BinOp::Rem => format!("fmod({a}, {b})"),
            Ty::Float | Ty::Float32 => format!("{a} {} {b}", op.symbol()),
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
                Kind::Field(r, f) => {
                    let boxed = matches!(&r.ty, Ty::Struct(i, _) if self.p.structs[*i].fields[*f].boxed);
                    match boxed {
                        true => format!("(*peek_B{}({path}.m{f}))", tag(&c.ty)),
                        false => format!("{path}.m{f}"),
                    }
                }
                Kind::Index(r, _) if matches!(r.ty, Ty::Array(..)) => {
                    format!("(*at_{}(&{path}, {}, {}))", tag(&r.ty), indices.next().unwrap(), self.at(c.span))
                }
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

    /// Lo que se necesita para usar un tipo como `interface`: cómo se guarda y
    /// las operaciones comunes a todos.
    fn object_type(&mut self, t: &Ty) {
        self.need(t);
        let (g, c) = (tag(t), c_type(t));
        if !self.jobs.insert(format!("obj_{g}")) {
            return;
        }
        let copy = match self.tasks {
            true => format!(
                "static VpObj *objcopy_{g}(VpObj *o) {{ struct obj_{g} *r = vp_get(sizeof *r); *r = *(struct obj_{g} *)o; r->base.rc = 1, r->v = copy_{g}(r->v); return &r->base; }}\n"
            ),
            false => String::new(),
        };
        write!(
            self.lifted,
            "struct obj_{g} {{ VpObj base; {c} v; }};
static void objdrop_{g}(VpObj *o) {{ drop_{g}(((struct obj_{g} *)o)->v); vp_give(o, sizeof(struct obj_{g})); }}
static VpObj *objclone_{g}(VpObj *o) {{ struct obj_{g} *r = vp_get(sizeof *r); *r = *(struct obj_{g} *)o; r->base.rc = 1, retain_{g}(r->v); return &r->base; }}
static bool objeq_{g}(VpObj *a, VpObj *b) {{ return eq_{g}(((struct obj_{g} *)a)->v, ((struct obj_{g} *)b)->v); }}
static void objshow_{g}(VpText **out, VpObj *o) {{ show_{g}(out, ((struct obj_{g} *)o)->v); }}
{copy}"
        )
        .unwrap();
    }

    /// Un número que reconoce a un tipo. No depende de qué más hay en el
    /// programa, para que siga siendo el mismo al cambiarlo mientras corre.
    fn type_id(&self, t: &Ty) -> String {
        let name = match t {
            Ty::Struct(i, _) => {
                let same = self.p.structs[..*i].iter().filter(|s| s.name == self.p.structs[*i].name);
                format!("S{}#{}", self.p.structs[*i].name, same.count())
            }
            Ty::Enum(i, _) => {
                let same = self.p.enums[..*i].iter().filter(|s| s.name == self.p.enums[*i].name);
                format!("E{}#{}", self.p.enums[*i].name, same.count())
            }
            t => tag(t),
        };
        let mix = |h: u64, b: u8| (h ^ b as u64).wrapping_mul(0x0100_0000_01b3);
        let args = if let Ty::Struct(_, ts) | Ty::Enum(_, ts) = t { ts.to_vec() } else { vec![] };
        let inner: String = args.iter().map(|t| self.type_id(t)).collect();
        format!("UINT64_C({})", name.bytes().chain(inner.bytes()).fold(0xcbf2_9ce4_8422_2325, mix))
    }

    /// Guarda `value` como `interface` número `i`, o dentro de un error.
    fn object(&mut self, t: &Ty, i: Option<usize>, value: &str) -> String {
        self.object_type(t);
        let g = tag(t);
        let table = i.map_or(format!("table_{g}"), |i| format!("table{i}_{g}"));
        if self.jobs.insert(table.clone()) {
            let (Ty::Struct(_, args) | Ty::Enum(_, args)) = t else { unreachable!() };
            let own = match t {
                Ty::Struct(s, _) => &self.p.structs[*s].methods,
                Ty::Enum(e, _) => &self.p.enums[*e].methods,
                _ => unreachable!(),
            };
            let mut calls = vec![];
            for (n, m) in i.iter().flat_map(|i| self.p.interfaces[*i].methods.iter().enumerate()) {
                let func = own[m.name];
                let f = self.p.funcs[func].with(args);
                let by_ref = if f.changes_self || self.by_address(&f, 0) { "&" } else { "" };
                m.params.iter().map(|p| &p.1).chain([&m.ret]).for_each(|t| self.need(t));
                let name = self.func_name(func, args);
                let params: String =
                    m.params.iter().enumerate().map(|(j, p)| format!(", {} a{j}", c_type(&p.1))).collect();
                let given: String = (0..m.params.len())
                    .map(|j| format!(", {}a{j}", if self.by_address(&f, j + 1) { "&" } else { "" }))
                    .collect();
                let back = if m.ret == Ty::Unit { "" } else { "return " };
                let call = format!("call{n}_{table}");
                writeln!(
                    self.lifted,
                    "static {} {call}(VpObj *o{params}) {{ {back}{name}({by_ref}((struct obj_{g} *)o)->v{given}); }}",
                    ret_type(&m.ret)
                )
                .unwrap();
                calls.push(format!("(void (*)(void)){call}"));
            }
            calls.push("NULL".into());
            let copy = if self.tasks { format!("objcopy_{g}") } else { "NULL".into() };
            writeln!(
                self.lifted,
                "static const VpTable {table} = {{ {}, objdrop_{g}, objclone_{g}, objeq_{g}, objshow_{g}, {copy}, {{ {} }} }};",
                self.type_id(t),
                calls.join(", ")
            )
            .unwrap();
        }
        self.temps += 1;
        let o = format!("o{}", self.temps);
        put!(self, "struct obj_{g} *{o} = vp_get(sizeof *{o});");
        put!(self, "{o}->base = (VpObj){{ 1, &{table} }}, {o}->v = {value};");
        format!("((VpObj *){o})")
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
                let size = if let Ty::Array(_, n) = x.ty { n.to_string() } else { format!("{}->len", v[0]) };
                let n = self.temp(&Ty::Int, &size);
                self.release(owned);
                return n;
            }
        }
        if let ("text.byte_index_of", [_, _]) = (name, args) {
            let (v, owned) = self.lend(&args.iter().collect::<Vec<_>>());
            let n = self.temp(&Ty::Int, &format!("vp_find({}, {}, 0)", v[0], v[1]));
            self.release(owned);
            return self.temp(&e.ty, &format!("{{ .has = {n} >= 0, .v = {n} }}"));
        }
        if let "text.byte_at" | "text.byte_count" | "text.byte_slice" = name {
            let (v, owned) = self.lend(&args.iter().collect::<Vec<_>>());
            let value = match name {
                "text.byte_count" => format!("{}->len", v[0]),
                "text.byte_at" => format!("vp_byte_at({}, {})", v[0], v[1]),
                _ => format!("vp_byte_slice({}, {}, {}, {})", v[0], v[1], v[2], self.at(e.span)),
            };
            let r = self.temp(&e.ty, &value);
            self.release(owned);
            return r;
        }
        if let ("native.write", [x]) = (name, args) {
            self.save(&x.ty, true);
            let out = self.temp(&Ty::Text, "vp_text_new(\"\", 0)");
            self.pending.push((out.clone(), Ty::Text));
            let (v, owned) = self.lend(&[x]);
            put!(self, "wr_{}(&{out}, {});", tag(&x.ty), v[0]);
            self.release(owned);
            self.pending.pop();
            return out;
        }
        if let ("native.read", [x]) = (name, args) {
            let Ty::Result(t) = &e.ty else { unreachable!() };
            self.save(t, false);
            let (v, owned) = self.lend(&[x]);
            let c = self.ty(&e.ty);
            self.temps += 1;
            let out = format!("t{}", self.temps);
            put!(
                self,
                "{c} {out};\n{{ struct VpRead r = {{ {0}->data, {0}->data + {0}->len, NULL, 0 }};",
                v[0]
            );
            put!(self, "{out}.ok = rd_{}(&r, &{out}.v);", tag(t));
            put!(self, "if ({out}.ok && vd_peek(&r)) {{ drop_{}({out}.v); {out}.ok = vd_bad(&r, \"sobra algo al final\", \"\", \"\"); }}", tag(t));
            put!(self, "if (!{out}.ok) {out}.err = r.problem; }}");
            self.release(owned);
            return out;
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
            "float32" => format!("(float){}", v[0]),
            "byte" => format!("vp_byte({}, {at})", v[0]),
            "int" if t == Ty::Byte => format!("(int64_t){}", v[0]),
            "array.to_list" => {
                let Ty::Array(item, n) = &t else { unreachable!() };
                let l = self.temp(&e.ty, &format!("new_{}({n})", tag(&e.ty)));
                // Los valores pasan a la lista, así que no hay que liberarlos.
                put!(self, "memcpy({l}->data, {0}.v, sizeof {0}.v);\n{l}->len = {n};", v[0]);
                let _ = item;
                return l;
            }
            "float" if matches!(t, Ty::Int | Ty::Byte | Ty::Float32) => format!("(double){}", v[0]),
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
                put!(
                    self,
                    "if ({l}->len > 1) qsort(own_{g}(&{l})->data, {l}->len, sizeof *{l}->data, vp_sort_{});",
                    tag(item)
                );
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
            "native.sin" | "native.cos" | "native.pow" | "native.atan2" | "native.log" => {
                format!("vm_{}({})", &name[7..], v.join(", "))
            }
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
        (_, Ty::Int | Ty::Float | Ty::Bool | Ty::Float32 | Ty::Byte) => format!("{a} {s} {b}"),
        (BinOp::Eq, _) => format!("eq_{}({a}, {b})", tag(t)),
        (BinOp::Ne, _) => format!("!eq_{}({a}, {b})", tag(t)),
        _ => format!("cmp_t({a}, {b}) {s} 0"),
    }
}

/// Cómo se guarda `v` en un campo de tipo `t`, que puede ir aparte.
fn stored(t: &Ty, v: &str) -> String {
    match t {
        Ty::Boxed(_) => format!("box_{}({v})", tag(t)),
        _ => v.into(),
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

/// La variable de la que sale un lugar.
fn root(e: &Expr) -> Option<usize> {
    match &e.kind {
        Kind::Local(id) => Some(*id),
        Kind::Field(r, _) | Kind::Index(r, _) => root(r),
        _ => None,
    }
}

/// Si `e` es una variable o una parte de ella.
fn is_place(e: &Expr) -> bool {
    match &e.kind {
        Kind::Local(_) => true,
        Kind::Field(r, _) | Kind::Index(r, _) => is_place(r),
        _ => false,
    }
}

/// Cuántas veces usa `e` cada variable. Las que no se pueden entregar, porque su
/// uso depende de una condición o es solo de una parte, cuentan por dos.
type Uses = HashMap<usize, usize>;

fn count_uses(e: &Expr, maybe: bool, out: &mut Uses) {
    let one = |id: usize, sure: bool, out: &mut Uses| *out.entry(id).or_default() += if sure { 1 } else { 2 };
    match &e.kind {
        Kind::Local(id) => one(*id, !maybe, out),
        Kind::Int(_) | Kind::Float(_) | Kind::Bool(_) | Kind::None | Kind::Text(_) => {}
        Kind::Const(_) | Kind::Func(..) => {}
        Kind::Field(v, _) => count_uses(v, true, out),
        Kind::Index(a, b) => {
            count_uses(a, true, out);
            count_uses(b, maybe, out);
        }
        Kind::Binary(op, a, b) => {
            count_uses(a, maybe, out);
            count_uses(b, maybe || matches!(op, BinOp::And | BinOp::Or | BinOp::Default), out);
        }
        Kind::Interp(es) | Kind::List(es) | Kind::Case(_, es) | Kind::Builtin(_, es) => {
            es.iter().for_each(|e| count_uses(e, maybe, out))
        }
        Kind::CallObject(_, es) | Kind::Call(_, _, es) => es.iter().for_each(|e| count_uses(e, maybe, out)),
        Kind::CallValue(f, es) => {
            count_uses(f, maybe, out);
            es.iter().for_each(|e| count_uses(e, maybe, out));
        }
        Kind::CallObjectChange(_, p, es) | Kind::CallChange(_, _, p, es) | Kind::Change(_, p, es) => {
            place_uses(p, out);
            es.iter().for_each(|e| count_uses(e, maybe, out));
        }
        // El valor repetido se usa muchas veces.
        Kind::Repeat(a, b) => {
            count_uses(a, true, out);
            count_uses(b, maybe, out);
        }
        Kind::ErrorWith(a, b) => {
            count_uses(a, true, out);
            count_uses(b, true, out);
        }
        Kind::Dict(pairs) => pairs.iter().for_each(|(k, v)| {
            count_uses(k, maybe, out);
            count_uses(v, maybe, out);
        }),
        Kind::New(fields) => fields.iter().for_each(|f| count_uses(&f.1, maybe, out)),
        Kind::Block(b, id) => {
            b.iter().for_each(|s| stmt_uses(s, true, out));
            id.iter().for_each(|id| one(*id, false, out));
        }
        Kind::Closure(f) => f.captures.iter().for_each(|c| one(c.0, false, out)),
        Kind::Neg(v) | Kind::Not(v) | Kind::Flip(v) | Kind::Some(v) | Kind::Ok(v) | Kind::Fail(v) => {
            count_uses(v, maybe, out)
        }
        Kind::Try(v) | Kind::Object(v) | Kind::Unwrap(v) => count_uses(v, maybe, out),
    }
}

fn place_uses(p: &Place, out: &mut Uses) {
    *out.entry(p.local).or_default() += 2;
    for s in &p.steps {
        if let Step::Index(e, _) | Step::Key(e, _) = s {
            count_uses(e, true, out);
        }
    }
}

fn stmt_uses(s: &Stmt, maybe: bool, out: &mut Uses) {
    let block = |b: &[Stmt], out: &mut Uses| b.iter().for_each(|s| stmt_uses(s, true, out));
    let cond = |c: &Cond, maybe: bool, out: &mut Uses| match c {
        Cond::Bool(e) | Cond::Let(_, e) => count_uses(e, maybe, out),
    };
    match s {
        Stmt::Let(_, e) | Stmt::Set(_, e) | Stmt::Expr(e) => count_uses(e, maybe, out),
        Stmt::Yield(e) | Stmt::Assert(e, _) => count_uses(e, true, out),
        Stmt::Return(e) => e.iter().for_each(|e| count_uses(e, maybe, out)),
        Stmt::Assign { place, value, .. } | Stmt::AssignCall { place, value, .. } => {
            place_uses(place, out);
            count_uses(value, maybe, out);
        }
        Stmt::If { cond: c, then, other } => {
            cond(c, true, out);
            block(then, out);
            block(other, out);
        }
        Stmt::While { cond: c, body } => {
            cond(c, true, out);
            block(body, out);
        }
        Stmt::Range { from, to, step, body, .. } => {
            [from, to].into_iter().chain(step.as_deref()).for_each(|e| count_uses(e, true, out));
            block(body, out);
        }
        Stmt::Each { list: e, body, .. } | Stmt::Pairs { dict: e, body, .. } => {
            count_uses(e, true, out);
            block(body, out);
        }
        Stmt::Match { value, arms, other } => {
            count_uses(value, true, out);
            for a in arms {
                a.guard.iter().for_each(|e| count_uses(e, true, out));
                block(&a.body, out);
            }
            block(other, out);
        }
        Stmt::Block(b) | Stmt::Defer(b) => block(b, out),
        Stmt::Break(_) | Stmt::Continue(_) => {}
    }
}

/// Las variables que cada instrucción de un bloque usa por última vez, una sola
/// vez y siempre.
fn last_uses(b: &[Stmt]) -> Vec<Vec<usize>> {
    let mut later: crate::arena::HashSet<usize> = Default::default();
    // Lo que se deja para el final se ejecuta después de todo.
    for s in b {
        if let Stmt::Defer(_) = s {
            let mut uses = Uses::default();
            stmt_uses(s, true, &mut uses);
            later.extend(uses.into_keys());
        }
    }
    let mut out = vec![vec![]; b.len()];
    for (s, found) in b.iter().zip(&mut out).rev() {
        let mut uses = Uses::default();
        stmt_uses(s, false, &mut uses);
        for (id, n) in uses {
            if later.insert(id) && n == 1 {
                found.push(id);
            }
        }
    }
    out
}

/// Si calcular `e` puede cambiar alguna variable de la función actual.
fn changes(e: &Expr) -> bool {
    let any = |es: &[Expr]| es.iter().any(changes);
    match &e.kind {
        Kind::Change(..) | Kind::CallChange(..) | Kind::CallObjectChange(..) | Kind::Block(..) => true,
        Kind::CallObject(_, es) => any(es),
        Kind::Interp(es)
        | Kind::List(es)
        | Kind::Case(_, es)
        | Kind::Builtin(_, es)
        | Kind::Call(_, _, es) => any(es),
        Kind::CallValue(f, es) => changes(f) || any(es),
        Kind::Dict(pairs) => pairs.iter().any(|(k, v)| changes(k) || changes(v)),
        Kind::New(fields) => fields.iter().any(|f| changes(&f.1)),
        Kind::Index(a, b) | Kind::Binary(_, a, b) | Kind::Repeat(a, b) | Kind::ErrorWith(a, b) => {
            changes(a) || changes(b)
        }
        Kind::Field(e, _) | Kind::Neg(e) | Kind::Not(e) | Kind::Some(e) | Kind::Ok(e) => changes(e),
        Kind::Fail(e) | Kind::Try(e) | Kind::Flip(e) | Kind::Object(e) | Kind::Unwrap(e) => changes(e),
        // El contenido de una función guardada no se ejecuta aquí.
        Kind::Int(_) | Kind::Float(_) | Kind::Bool(_) | Kind::None | Kind::Text(_) => false,
        Kind::Local(_) | Kind::Const(_) | Kind::Func(..) | Kind::Closure(_) => false,
    }
}
