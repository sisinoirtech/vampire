//! Revisa nombres, tipos y permisos.
//!
//! Primero se leen las declaraciones de todos los archivos. Después cada
//! función se revisa por separado, usando solo esas declaraciones; por eso se
//! pueden revisar en paralelo.

use crate::arena::{HashMap, HashSet};
use crate::ast::{self, BinOp, ExprKind, Iter, Name, SelfKind, StmtKind, StrPart};
use crate::diag::{Diag, Span};
use crate::typed::*;

// ---- Lo que trae el lenguaje ----

/// Permisos disponibles y para qué sirve cada uno.
pub const PERMISSIONS: &[(&str, &str)] =
    &[("files", "leer y escribir archivos"), ("args", "leer los argumentos con que se abrió el programa")];

/// Permisos con nombre decidido, todavía sin funciones.
const PLANNED: &[&str] = &["net", "camera", "microphone", "location"];

const TYPE_NAMES: &[&str] = &["int", "float", "text", "bool", "list", "dict", "Error"];

const FUNCTIONS: &[&str] = &["print", "input", "len", "max", "min", "abs", "panic"];

fn opt(t: Ty) -> Ty {
    Ty::Opt(Box::new(t))
}

fn list(t: Ty) -> Ty {
    Ty::List(Box::new(t))
}

fn result(t: Ty) -> Ty {
    Ty::Result(Box::new(t))
}

/// Funciones que exigen un permiso: `files.read(...)`.
fn guarded(module: &str, name: &str) -> Option<(&'static str, Vec<Ty>, Ty)> {
    Some(match (module, name) {
        ("files", "read") => ("files.read", vec![Ty::Text], result(Ty::Text)),
        ("files", "write") => ("files.write", vec![Ty::Text, Ty::Text], result(Ty::Unit)),
        ("files", "exists") => ("files.exists", vec![Ty::Text], Ty::Bool),
        ("args", "list") => ("args.list", vec![], list(Ty::Text)),
        _ => return None,
    })
}

struct Method {
    id: &'static str,
    params: Vec<Ty>,
    ret: Ty,
    changes: bool,
}

fn method(ty: &Ty, name: &str) -> Option<Method> {
    let m = |id, params, ret| Some(Method { id, params, ret, changes: false });
    let c = |id, params, ret| Some(Method { id, params, ret, changes: true });
    match (ty, name) {
        (Ty::Text, "contains") => m("text.contains", vec![Ty::Text], Ty::Bool),
        (Ty::Text, "starts_with") => m("text.starts_with", vec![Ty::Text], Ty::Bool),
        (Ty::Text, "ends_with") => m("text.ends_with", vec![Ty::Text], Ty::Bool),
        (Ty::Text, "trim") => m("text.trim", vec![], Ty::Text),
        (Ty::Text, "replace") => m("text.replace", vec![Ty::Text, Ty::Text], Ty::Text),
        (Ty::Text, "split") => m("text.split", vec![Ty::Text], list(Ty::Text)),
        (Ty::Text, "chars") => m("text.chars", vec![], list(Ty::Text)),
        (Ty::List(t), "contains") => m("list.contains", vec![(**t).clone()], Ty::Bool),
        (Ty::List(_), "slice") => m("list.slice", vec![Ty::Int, Ty::Int], ty.clone()),
        (Ty::List(t), "join") if **t == Ty::Text => m("list.join", vec![Ty::Text], Ty::Text),
        (Ty::List(t), "sorted") if matches!(**t, Ty::Int | Ty::Float | Ty::Text) => {
            m("list.sorted", vec![], ty.clone())
        }
        (Ty::List(t), "push") => c("push", vec![(**t).clone()], Ty::Unit),
        (Ty::List(t), "pop") => c("pop", vec![], opt((**t).clone())),
        (Ty::List(t), "remove") => c("remove", vec![Ty::Int], (**t).clone()),
        (Ty::Dict(k, _), "contains") => m("dict.contains", vec![(**k).clone()], Ty::Bool),
        (Ty::Dict(k, _), "keys") => m("dict.keys", vec![], list((**k).clone())),
        (Ty::Dict(_, v), "values") => m("dict.values", vec![], list((**v).clone())),
        (Ty::Dict(k, v), "remove") => c("dict.remove", vec![(**k).clone()], opt((**v).clone())),
        (Ty::Result(_), "error") => m("result.error", vec![], opt(Ty::Error)),
        _ => None,
    }
}

const MAYBE_NONE: &str = "puede ser `none`; revísalo con `if let` o da una alternativa con `??`";
const MAYBE_ERROR: &str = "puede ser un `Error`; usa `try`, `if let` o `??`";

// ---- Declaraciones ----

#[derive(Clone, Copy)]
enum Item {
    Func(usize),
    Struct(usize),
    Enum(usize),
    Module(usize),
}

struct Scope {
    names: HashMap<&'static str, (Item, bool)>,
    uses: Vec<(&'static str, Span)>,
}

struct Sig {
    name: &'static str,
    this: SelfKind,
    params: Vec<(&'static str, Ty)>,
    ret: Ty,
}

struct Decls {
    scopes: Vec<Scope>,
    structs: Vec<Struct>,
    enums: Vec<Enum>,
    sigs: Vec<Sig>,
}

enum Code<'a> {
    Func(&'a ast::Func),
    /// Valor inicial de un campo.
    Default(&'a ast::Expr),
    /// Un bloque `molly` o una prueba: ahí un `try` que falla cierra el programa.
    Top(&'a ast::Block),
}

pub struct Checked {
    /// `None` si hay errores.
    pub program: Option<Program>,
    pub diags: Vec<Diag>,
    /// Resumen de cada archivo para `vampire map`.
    pub outline: Vec<Vec<String>>,
}

pub fn check(modules: &[ast::Module], with_outline: bool) -> Checked {
    let mut diags = vec![];
    let (decls, code) = declare(modules, &mut diags);

    // Preguntar cuántos núcleos hay cuesta más que revisar un archivo chico.
    let threads = if code.len() > 400 { crate::cores() } else { 1 };
    let size = code.len().div_ceil(threads).max(1);
    let run = |start: usize, part: &[(usize, Code)]| -> Vec<Body> {
        part.iter().enumerate().map(|(i, (m, c))| Body::check(&decls, *m, start + i, c)).collect()
    };
    let bodies: Vec<Body> = if threads == 1 {
        run(0, &code)
    } else {
        std::thread::scope(|s| {
            let jobs: Vec<_> = code
                .chunks(size)
                .enumerate()
                .map(|(i, part)| {
                    let run = &run;
                    std::thread::Builder::new()
                        .stack_size(crate::STACK)
                        .spawn_scoped(s, move || run(i * size, part))
                        .expect("no se pudo crear un hilo")
                })
                .collect();
            jobs.into_iter().flat_map(|j| j.join().unwrap()).collect()
        })
    };

    let mut funcs = vec![];
    let mut used: HashSet<(usize, &'static str)> = HashSet::default();
    for (b, (module, _)) in bodies.into_iter().zip(&code) {
        diags.extend(b.diags);
        used.extend(b.used.into_iter().map(|p| (*module, p)));
        funcs.push(Func {
            name: decls.sigs[funcs.len()].name,
            params: b.params,
            changes_self: decls.sigs[funcs.len()].this == SelfKind::Change,
            locals: b.locals,
            ret: b.ret,
            body: b.body,
        });
    }
    imported_permissions(modules, &decls, &mut used, &mut diags);

    // `molly` y las pruebas del archivo principal son lo último que se declaró
    // para ese archivo.
    let mut molly = None;
    let mut tests = vec![];
    let mut names = modules[0].tests.iter();
    for (i, (m, c)) in code.iter().enumerate() {
        if *m == 0 && matches!(c, Code::Top(_)) {
            if decls.sigs[i].name == "molly" {
                molly = Some(i);
            } else {
                tests.push((names.next().unwrap().name.clone(), i));
            }
        }
    }
    diags.sort_by_key(|d| (d.warning, d.span.file, d.span.start));
    let outline = if with_outline {
        (0..modules.len()).map(|m| outline(&modules[m], &decls, m)).collect()
    } else {
        vec![]
    };
    let ok = diags.iter().all(|d| d.warning);
    let has_permissions = decls.scopes.iter().any(|s| !s.uses.is_empty());
    let program =
        Program { has_permissions, structs: decls.structs, enums: decls.enums, funcs, molly, tests };
    Checked { program: ok.then_some(program), diags, outline }
}

/// Quien importa un archivo tiene que declarar también sus permisos.
fn imported_permissions(
    modules: &[ast::Module],
    decls: &Decls,
    used: &mut HashSet<(usize, &'static str)>,
    diags: &mut Vec<Diag>,
) {
    for (m, module) in modules.iter().enumerate() {
        for i in &module.imports {
            for (p, _) in &decls.scopes[i.module].uses {
                if decls.scopes[m].uses.iter().any(|(q, _)| q == p) {
                    used.insert((m, p));
                } else {
                    let msg = format!("`{}` necesita el permiso `{p}`", i.name.text);
                    let help = format!("agrega `use {p}` en la cabecera de este archivo");
                    diags.push(Diag::error(msg, i.name.span).help(help));
                }
            }
        }
        for (p, span) in &decls.scopes[m].uses {
            if !used.contains(&(m, *p)) {
                let msg = format!("se pide el permiso `{p}`, pero no se usa");
                diags.push(Diag::warning(msg, *span).help("quítalo para pedir solo lo necesario"));
            }
        }
    }
}

fn declare<'a>(modules: &'a [ast::Module], diags: &mut Vec<Diag>) -> (Decls, Vec<(usize, Code<'a>)>) {
    let mut d = Decls { scopes: vec![], structs: vec![], enums: vec![], sigs: vec![] };
    let mut structs = vec![];
    let mut enums = vec![];

    // Nombres. Las funciones reciben su número más abajo.
    let mut next_func = 0;
    for (m, module) in modules.iter().enumerate() {
        let mut scope = Scope { names: HashMap::default(), uses: vec![] };
        let mut add = |n: &Name, item, public, diags: &mut Vec<Diag>| {
            let own = TYPE_NAMES.contains(&n.text)
                || FUNCTIONS.contains(&n.text)
                || PERMISSIONS.iter().any(|p| p.0 == n.text);
            if own {
                diags.push(Diag::error(format!("`{}` ya es parte de Vampire", n.text), n.span));
            } else if scope.names.insert(n.text, (item, public)).is_some() {
                diags.push(Diag::error(format!("`{}` ya está definido", n.text), n.span));
            }
        };
        for i in &module.imports {
            add(&i.name, Item::Module(i.module), false, diags);
        }
        for s in &module.structs {
            add(&s.name, Item::Struct(structs.len()), s.public, diags);
            structs.push((m, s));
            let name = s.name.text;
            d.structs.push(Struct { name, fields: vec![], methods: HashMap::default() });
        }
        for e in &module.enums {
            add(&e.name, Item::Enum(enums.len()), e.public, diags);
            enums.push((m, e));
            d.enums.push(Enum { name: e.name.text, cases: vec![] });
        }
        for f in &module.funcs {
            add(&f.name, Item::Func(next_func), f.public, diags);
            next_func += 1;
        }
        for u in &module.uses {
            permission(u, &mut scope, diags);
        }
        d.scopes.push(scope);
    }

    // Tipos de cada función, campo y caso.
    let mut code = vec![];
    for (m, module) in modules.iter().enumerate() {
        for f in &module.funcs {
            let sig = signature(&d, m, f, None, diags);
            d.sigs.push(sig);
            code.push((m, Code::Func(f)));
        }
    }
    for (i, (m, s)) in structs.iter().enumerate() {
        let mut fields: Vec<Field> = vec![];
        for f in &s.fields {
            if fields.iter().any(|g| g.name == f.name.text) {
                diags.push(Diag::error(format!("el campo `{}` está repetido", f.name.text), f.name.span));
            }
            let ty = d.ty(*m, &f.ty, diags);
            let default = f.default.as_ref().map(|e| {
                d.sigs.push(Sig { name: f.name.text, this: SelfKind::None, params: vec![], ret: ty.clone() });
                code.push((*m, Code::Default(e)));
                code.len() - 1
            });
            fields.push(Field { name: f.name.text, ty, default });
        }
        let mut methods = HashMap::default();
        for f in &s.methods {
            if fields.iter().any(|g| g.name == f.name.text)
                || methods.insert(f.name.text, code.len()).is_some()
            {
                diags.push(Diag::error(format!("`{}` ya está definido", f.name.text), f.name.span));
            }
            let sig = signature(&d, *m, f, Some(Ty::Struct(i)), diags);
            d.sigs.push(sig);
            code.push((*m, Code::Func(f)));
        }
        d.structs[i].fields = fields;
        d.structs[i].methods = methods;
    }
    for (i, (m, e)) in enums.iter().enumerate() {
        let mut cases: Vec<(&'static str, Vec<(&'static str, Ty)>)> = vec![];
        for (name, data) in &e.cases {
            if cases.iter().any(|c| c.0 == name.text) {
                diags.push(Diag::error(format!("el caso `{}` está repetido", name.text), name.span));
            }
            let data = data.iter().map(|p| (p.name.text, d.ty(*m, &p.ty, diags))).collect();
            cases.push((name.text, data));
        }
        d.enums[i].cases = cases;
    }

    let names = structs.iter().map(|s| &s.1.name).enumerate().map(|(i, n)| (Ty::Struct(i), n));
    let enum_names = enums.iter().map(|e| &e.1.name).enumerate().map(|(i, n)| (Ty::Enum(i), n));
    for (ty, name) in names.chain(enum_names) {
        if d.contains(&ty, &ty, &mut HashSet::default()) {
            let n = &name.text;
            let msg = format!("`{n}` se contiene a sí mismo, así que su tamaño sería infinito");
            diags.push(Diag::error(msg, name.span).help(format!("guárdalo en una lista: `list[{n}]`")));
        }
    }

    for (m, module) in modules.iter().enumerate() {
        let methods = module.structs.iter().flat_map(|s| &s.methods);
        for f in module.funcs.iter().chain(methods) {
            f.params.iter().map(|p| &p.ty).chain(&f.ret.ty).for_each(|t| d.check_keys(m, t, diags));
        }
        let fields = module.structs.iter().flat_map(|s| &s.fields);
        let data = module.enums.iter().flat_map(|e| &e.cases).flat_map(|c| &c.1);
        fields.chain(data).for_each(|p| d.check_keys(m, &p.ty, diags));
    }

    for (m, module) in modules.iter().enumerate() {
        let blocks = module.molly.iter().map(|f| ("molly", &f.body));
        for (name, body) in blocks.chain(module.tests.iter().map(|t| ("test", &t.body))) {
            let sig = Sig { name, this: SelfKind::None, params: vec![], ret: Ty::Unit };
            d.sigs.push(sig);
            code.push((m, Code::Top(body)));
        }
    }
    (d, code)
}

fn permission(u: &Name, scope: &mut Scope, diags: &mut Vec<Diag>) {
    if let Some((p, _)) = PERMISSIONS.iter().find(|p| p.0 == u.text) {
        if scope.uses.iter().any(|(q, _)| q == p) {
            diags.push(Diag::error(format!("el permiso `{p}` está repetido"), u.span));
        } else {
            scope.uses.push((p, u.span));
        }
    } else if PLANNED.contains(&u.text) {
        let msg = format!("el permiso `{}` todavía no está disponible", u.text);
        diags.push(Diag::error(msg, u.span));
    } else {
        let names: Vec<_> = PERMISSIONS.iter().map(|p| format!("`{}`", p.0)).collect();
        diags.push(Diag::error(format!("no existe el permiso `{}`", u.text), u.span).help(format!(
            "los disponibles son {}; para usar otro archivo escribe `import {}`",
            names.join(" y "),
            u.text
        )));
    }
}

fn signature(d: &Decls, m: usize, f: &ast::Func, this: Option<Ty>, diags: &mut Vec<Diag>) -> Sig {
    let mut params: Vec<(&'static str, Ty)> = this.into_iter().map(|t| ("self", t)).collect();
    for p in &f.params {
        params.push((p.name.text, d.ty(m, &p.ty, diags)));
    }
    let mut ret = f.ret.ty.as_ref().map_or(Ty::Unit, |t| d.ty(m, t, diags));
    if f.ret.fails {
        ret = result(ret);
    }
    Sig { name: f.name.text, this: f.this, params, ret }
}

fn outline(module: &ast::Module, d: &Decls, m: usize) -> Vec<String> {
    let mut out = vec![];
    for (p, _) in &d.scopes[m].uses {
        out.push(format!("use {p}"));
    }
    for i in &module.imports {
        out.push(format!("import {}", i.name.text));
    }
    let public = |p: bool| if p { "pub " } else { "" };
    let func = |i: usize, p: bool| {
        let s = &d.sigs[i];
        let mut params = vec![];
        for (j, (n, t)) in s.params.iter().enumerate() {
            params.push(match s.this {
                SelfKind::Read if j == 0 => "self".to_string(),
                SelfKind::Change if j == 0 => "var self".to_string(),
                _ => format!("{n}: {}", d.show(t)),
            });
        }
        let ret = match &s.ret {
            Ty::Unit => String::new(),
            t => format!(" -> {}", d.show(t)),
        };
        format!("{}fn {}({}){ret}", public(p), s.name, params.join(", "))
    };
    for s in &module.structs {
        let Some((Item::Struct(i), _)) = d.scopes[m].names.get(s.name.text) else { continue };
        out.push(format!("{}struct {}", public(s.public), s.name.text));
        for f in &d.structs[*i].fields {
            out.push(format!("    {}: {}", f.name, d.show(&f.ty)));
        }
        for f in &s.methods {
            out.push(format!("    {}", func(d.structs[*i].methods[f.name.text], false)));
        }
    }
    for e in &module.enums {
        let Some((Item::Enum(i), _)) = d.scopes[m].names.get(e.name.text) else { continue };
        out.push(format!("{}enum {}", public(e.public), e.name.text));
        for (name, data) in &d.enums[*i].cases {
            let data: Vec<_> = data.iter().map(|(n, t)| format!("{n}: {}", d.show(t))).collect();
            let data = if data.is_empty() { String::new() } else { format!("({})", data.join(", ")) };
            out.push(format!("    {name}{data}"));
        }
    }
    for f in &module.funcs {
        if let Some((Item::Func(i), p)) = d.scopes[m].names.get(f.name.text) {
            out.push(func(*i, *p));
        }
    }
    if module.molly.is_some() {
        out.push("molly".into());
    }
    out.extend(module.tests.iter().map(|t| format!("test {:?}", t.name)));
    out
}

impl Decls {
    fn show(&self, t: &Ty) -> String {
        match t {
            Ty::Int => "int".into(),
            Ty::Float => "float".into(),
            Ty::Bool => "bool".into(),
            Ty::Text => "text".into(),
            Ty::Error => "Error".into(),
            Ty::List(t) => format!("list[{}]", self.show(t)),
            Ty::Dict(k, v) => format!("dict[{}, {}]", self.show(k), self.show(v)),
            Ty::Opt(t) => format!("{}?", self.show(t)),
            Ty::Result(t) => format!("{} or Error", self.show(t)),
            Ty::Struct(i) => self.structs[*i].name.into(),
            Ty::Enum(i) => self.enums[*i].name.into(),
            Ty::Unit => "none".into(),
            Ty::Bad => "?".into(),
        }
    }

    fn ty(&self, m: usize, t: &ast::Type, diags: &mut Vec<Diag>) -> Ty {
        let (module, n) = match t {
            ast::Type::List(t) => return list(self.ty(m, t, diags)),
            ast::Type::Dict(k, v, _) => {
                return Ty::Dict(Box::new(self.ty(m, k, diags)), Box::new(self.ty(m, v, diags)));
            }
            ast::Type::Opt(t) => return opt(self.ty(m, t, diags)),
            ast::Type::Name(module, n) => (module, n),
        };
        let mut from = m;
        if let Some(module) = module {
            match self.scopes[m].names.get(module.text) {
                Some((Item::Module(i), _)) => from = *i,
                _ => {
                    let msg = format!("no hay ningún archivo importado como `{}`", module.text);
                    diags.push(Diag::error(msg, module.span));
                    return Ty::Bad;
                }
            }
        } else {
            match n.text {
                "int" => return Ty::Int,
                "float" => return Ty::Float,
                "bool" => return Ty::Bool,
                "text" => return Ty::Text,
                "Error" => return Ty::Error,
                _ => {}
            }
        }
        let found = self.scopes[from].names.get(n.text);
        let ty = match found {
            Some((Item::Struct(i), _)) => Ty::Struct(*i),
            Some((Item::Enum(i), _)) => Ty::Enum(*i),
            _ => {
                let d = Diag::error(format!("no existe el tipo `{}`", n.text), n.span);
                diags.push(match n.text.to_lowercase().as_str() {
                    "str" | "string" | "text" | "texto" => d.help("los textos son de tipo `text`"),
                    "int" | "integer" | "entero" => d.help("los números enteros son de tipo `int`"),
                    "float" | "double" => d.help("los números con decimales son de tipo `float`"),
                    "bool" | "boolean" => d.help("verdadero o falso es de tipo `bool`"),
                    _ => d,
                });
                return Ty::Bad;
            }
        };
        if from != m && !found.unwrap().1 {
            diags.push(private(n));
        }
        ty
    }

    /// Revisa que las claves de cada `dict` escrito en un tipo se puedan buscar.
    /// Necesita que los campos de todos los `struct` ya estén definidos.
    fn check_keys(&self, m: usize, t: &ast::Type, diags: &mut Vec<Diag>) {
        match t {
            ast::Type::List(t) | ast::Type::Opt(t) => self.check_keys(m, t, diags),
            ast::Type::Dict(k, v, span) => {
                // Los errores de estos tipos ya se informaron al resolverlos.
                diags.extend(self.bad_key(&self.ty(m, k, &mut vec![]), *span));
                if let ast::Type::Opt(_) = **v {
                    diags.push(optional_value(*span));
                }
                self.check_keys(m, k, diags);
                self.check_keys(m, v, diags);
            }
            ast::Type::Name(..) => {}
        }
    }

    fn bad_key(&self, t: &Ty, span: Span) -> Option<Diag> {
        let part = self.unfit_key(t, &mut HashSet::default())?;
        let msg = format!("`{}` no sirve como clave de un `dict`", self.show(t));
        let help = match part {
            Ty::Float => "un `float` se redondea, así que dos claves que parecen iguales pueden no serlo",
            _ => "sirven `int`, `text`, `bool`, y los `struct`, `enum` y listas hechos con ellos",
        };
        Some(Diag::error(msg, span).help(help))
    }

    /// El primer tipo dentro de `t` que impide usarlo como clave.
    fn unfit_key(&self, t: &Ty, seen: &mut HashSet<Ty>) -> Option<Ty> {
        let parts: Vec<&Ty> = match t {
            Ty::Int | Ty::Text | Ty::Bool | Ty::Bad => return None,
            Ty::List(t) | Ty::Opt(t) => vec![t],
            Ty::Struct(i) => self.structs[*i].fields.iter().map(|f| &f.ty).collect(),
            Ty::Enum(i) => self.enums[*i].cases.iter().flat_map(|c| c.1.iter().map(|p| &p.1)).collect(),
            _ => return Some(t.clone()),
        };
        if !seen.insert(t.clone()) {
            return None;
        }
        parts.iter().find_map(|p| self.unfit_key(p, seen))
    }

    /// Si un valor de tipo `t` guarda dentro otro de tipo `target`. Las listas
    /// no cuentan, porque su contenido vive aparte.
    fn contains(&self, t: &Ty, target: &Ty, seen: &mut HashSet<Ty>) -> bool {
        let parts: Vec<&Ty> = match t {
            Ty::Opt(t) => vec![t],
            Ty::Struct(i) => self.structs[*i].fields.iter().map(|f| &f.ty).collect(),
            Ty::Enum(i) => self.enums[*i].cases.iter().flat_map(|c| c.1.iter().map(|p| &p.1)).collect(),
            _ => return false,
        };
        if !seen.insert(t.clone()) {
            return false;
        }
        parts.iter().any(|p| *p == target || self.contains(p, target, seen))
    }
}

/// Con valores opcionales no se distinguiría una clave que falta de una que
/// está y guarda `none`.
fn optional_value(span: Span) -> Diag {
    Diag::error("los valores de un `dict` no pueden ser opcionales", span)
        .help("no hace falta: leer una clave que no está ya entrega `none`")
}

fn private(n: &Name) -> Diag {
    Diag::error(format!("`{}` es privado de su archivo", n.text), n.span)
        .help("escribe `pub` antes de su definición para poder usarlo desde otros")
}

fn has_bad(t: &Ty) -> bool {
    match t {
        Ty::Bad => true,
        Ty::List(t) | Ty::Opt(t) | Ty::Result(t) => has_bad(t),
        Ty::Dict(k, v) => has_bad(k) || has_bad(v),
        _ => false,
    }
}

// ---- Funciones ----

struct Var {
    name: &'static str,
    id: usize,
    mutable: bool,
    /// Se creó con `let`, así que se arregla cambiándolo por `var`.
    by_let: bool,
}

struct Body<'d> {
    d: &'d Decls,
    module: usize,
    diags: Vec<Diag>,
    used: HashSet<&'static str>,
    params: usize,
    locals: Vec<(&'static str, Ty)>,
    scopes: Vec<Vec<Var>>,
    ret: Ty,
    body: Vec<Stmt>,
    top: bool,
    loops: usize,
}

impl<'d> Body<'d> {
    fn check(d: &'d Decls, module: usize, index: usize, code: &Code) -> Body<'d> {
        let sig = &d.sigs[index];
        let mut b = Body {
            d,
            module,
            diags: vec![],
            used: HashSet::default(),
            params: sig.params.len(),
            locals: vec![],
            scopes: vec![vec![]],
            ret: sig.ret.clone(),
            body: vec![],
            top: matches!(code, Code::Top(_)),
            loops: 0,
        };
        match code {
            Code::Func(f) => {
                let skip = (sig.this != SelfKind::None) as usize;
                for (i, (name, ty)) in sig.params.iter().enumerate() {
                    let span = if i < skip { f.name.span } else { f.params[i - skip].name.span };
                    let mutable = i < skip && sig.this == SelfKind::Change;
                    b.add_var(&Name { text: name, span }, ty.clone(), mutable, false);
                }
                let (body, ends) = b.block(&f.body);
                b.body = body;
                if !ends && !matches!(b.ret, Ty::Unit | Ty::Bad) && b.ret != result(Ty::Unit) {
                    let msg =
                        format!("`{}` debe entregar {} en todos los caminos", f.name.text, b.show(&b.ret));
                    b.error_help(msg, f.name.span, "falta un `return`");
                }
            }
            Code::Default(e) => {
                let ret = b.ret.clone();
                let v = b.want(e, &ret);
                b.body = vec![Stmt::Return(Some(v))];
            }
            Code::Top(body) => b.body = b.block(body).0,
        }
        b
    }

    fn error(&mut self, msg: impl Into<String>, span: Span) {
        self.diags.push(Diag::error(msg, span));
    }

    fn error_help(&mut self, msg: impl Into<String>, span: Span, help: impl Into<String>) {
        self.diags.push(Diag::error(msg, span).help(help));
    }

    fn show(&self, t: &Ty) -> String {
        format!("`{}`", self.d.show(t))
    }

    /// Informa un tipo que no sirve, con la ayuda que corresponda si es
    /// opcional o puede fallar.
    fn wrong_type(&mut self, msg: String, ty: &Ty, span: Span) {
        match ty {
            Ty::Opt(_) => self.error_help(msg, span, MAYBE_NONE),
            Ty::Result(_) => self.error_help(msg, span, MAYBE_ERROR),
            _ => self.error(msg, span),
        }
    }

    fn add_var(&mut self, name: &Name, ty: Ty, mutable: bool, by_let: bool) -> usize {
        let id = self.locals.len();
        if name.text != "_" && self.scopes.last().unwrap().iter().any(|v| v.name == name.text) {
            self.error(format!("`{}` ya existe en este bloque", name.text), name.span);
        }
        self.locals.push((name.text, ty));
        let var = Var { name: name.text, id, mutable, by_let };
        self.scopes.last_mut().unwrap().push(var);
        id
    }

    fn find(&self, name: &str) -> Option<&Var> {
        if name == "_" {
            return None;
        }
        self.scopes.iter().rev().flat_map(|s| s.iter().rev()).find(|v| v.name == name)
    }

    // ---- Instrucciones ----

    /// El segundo valor dice si la ejecución nunca pasa de este bloque.
    fn block(&mut self, b: &ast::Block) -> (Vec<Stmt>, bool) {
        self.scopes.push(vec![]);
        let mut ends = false;
        let mut out = vec![];
        for s in b {
            let (s, e) = self.stmt(s);
            out.extend(s);
            ends |= e;
        }
        self.scopes.pop();
        (out, ends)
    }

    fn looped(&mut self, body: &ast::Block) -> Vec<Stmt> {
        self.loops += 1;
        let (body, _) = self.block(body);
        self.loops -= 1;
        body
    }

    fn cond(&mut self, c: &ast::Cond) -> Cond {
        match c {
            ast::Cond::Expr(e) => Cond::Bool(self.want(e, &Ty::Bool)),
            ast::Cond::Let(name, e) => {
                let v = self.expr(e, None);
                let ty = match &v.ty {
                    Ty::Opt(t) | Ty::Result(t) if **t != Ty::Unit => (**t).clone(),
                    Ty::Bad => Ty::Bad,
                    Ty::Result(_) => {
                        self.error_help(
                            "esto no entrega ningún valor que guardar",
                            e.span,
                            "para saber si falló usa `if let e = valor.error() { ... }`",
                        );
                        Ty::Bad
                    }
                    t => {
                        let msg = format!("esto siempre es {}, no hay nada que revisar", self.show(t));
                        self.error_help(
                            msg,
                            e.span,
                            "`let` en una condición es para valores opcionales, como `int?`",
                        );
                        Ty::Bad
                    }
                };
                Cond::Let(self.add_var(name, ty, false, false), v)
            }
        }
    }

    fn stmt(&mut self, s: &ast::Stmt) -> (Option<Stmt>, bool) {
        let mut ends = false;
        let out = match &s.kind {
            StmtKind::Let { name, mutable, ty, value } => {
                let v = match ty {
                    Some(t) => {
                        self.d.check_keys(self.module, t, &mut self.diags);
                        let t = self.d.ty(self.module, t, &mut self.diags);
                        self.want(value, &t)
                    }
                    None => self.value(value, None),
                };
                let ty = match ty {
                    // Si el valor tiene un error, el tipo escrito sigue valiendo.
                    Some(t) if v.ty == Ty::Bad => self.d.ty(self.module, t, &mut vec![]),
                    _ => v.ty.clone(),
                };
                Stmt::Let(self.add_var(name, ty, *mutable, !*mutable), v)
            }
            StmtKind::Assign { target, op, value } => {
                let Some(place) = self.place(target) else {
                    self.expr(value, None);
                    return (None, false);
                };
                let value = self.want(value, &place.ty);
                if let Some(op) = op {
                    if !has_bad(&value.ty) && !supports(*op, &place.ty) {
                        let msg = format!("`{}=` no funciona con {}", op.symbol(), self.show(&place.ty));
                        self.wrong_type(msg, &place.ty, s.span);
                    }
                }
                Stmt::Assign { place, op: *op, value, span: s.span }
            }
            StmtKind::If { cond, then, other } => {
                self.scopes.push(vec![]);
                let cond = self.cond(cond);
                let (then, a) = self.block(then);
                self.scopes.pop();
                let (other, b) = other.as_ref().map_or((vec![], false), |o| self.block(o));
                ends = a && b;
                Stmt::If { cond, then, other }
            }
            StmtKind::While { cond, body } => {
                self.scopes.push(vec![]);
                let cond = self.cond(cond);
                let body = self.looped(body);
                self.scopes.pop();
                let forever = matches!(&cond, Cond::Bool(Expr { kind: Kind::Bool(true), .. }));
                ends = forever && !has_break(&body);
                Stmt::While { cond, body }
            }
            StmtKind::For { name, second: Some(value), iter, body } => {
                self.for_pairs(name, value, iter, body)
            }
            StmtKind::For { name, second: None, iter, body } => {
                let iter = match iter {
                    Iter::Range(from, to) => {
                        let from = self.want(from, &Ty::Int);
                        (Ty::Int, from, Some(self.want(to, &Ty::Int)))
                    }
                    Iter::Each(e) => {
                        let l = self.value(e, None);
                        let ty = match &l.ty {
                            Ty::List(t) => (**t).clone(),
                            Ty::Bad => Ty::Bad,
                            t => {
                                let msg = format!("`for` no puede recorrer {}", self.show(t));
                                match t {
                                    Ty::Text => self.error_help(
                                        msg,
                                        e.span,
                                        "usa `.chars()` para recorrer sus letras",
                                    ),
                                    Ty::Int => {
                                        self.error_help(msg, e.span, "para contar usa un rango: `0..10`")
                                    }
                                    _ => self.wrong_type(msg, t, e.span),
                                }
                                Ty::Bad
                            }
                        };
                        (ty, l, None)
                    }
                };
                self.scopes.push(vec![]);
                let var = self.add_var(name, iter.0, false, false);
                let body = self.looped(body);
                self.scopes.pop();
                match iter.2 {
                    Some(to) => Stmt::Range { var, from: iter.1, to, body },
                    None => Stmt::Each { var, list: iter.1, body },
                }
            }
            StmtKind::Match { value, arms, other } => {
                let (s, e) = self.match_stmt(value, arms, other.as_ref(), s.span);
                ends = e;
                s
            }
            StmtKind::Return(value) => {
                ends = true;
                Stmt::Return(self.ret_value(value.as_ref(), s.span))
            }
            StmtKind::Break | StmtKind::Continue => {
                let (word, out) = match s.kind {
                    StmtKind::Break => ("break", Stmt::Break),
                    _ => ("continue", Stmt::Continue),
                };
                if self.loops == 0 {
                    self.error(format!("`{word}` solo funciona dentro de un ciclo"), s.span);
                }
                out
            }
            StmtKind::Assert(e) => Stmt::Assert(self.want(e, &Ty::Bool), s.span),
            StmtKind::Expr(e) => {
                let v = self.expr(e, None);
                if let Ty::Result(_) = v.ty {
                    self.error_help(
                        "esto puede fallar y nadie revisa el error",
                        e.span,
                        "escribe `try` delante, o revísalo con `if let e = valor.error() { ... }`",
                    );
                }
                ends = matches!(v.kind, Kind::Builtin("panic", _));
                Stmt::Expr(v)
            }
        };
        (Some(out), ends)
    }

    /// `for clave, valor in diccionario`.
    fn for_pairs(&mut self, key: &Name, value: &Name, iter: &Iter, body: &ast::Block) -> Stmt {
        let (dict, span) = match iter {
            Iter::Each(e) => (self.value(e, None), e.span),
            Iter::Range(from, to) => {
                self.want(from, &Ty::Int);
                self.want(to, &Ty::Int);
                let span = from.span.to(to.span);
                self.error("un rango entrega un solo valor: usa un solo nombre", span);
                (Self::bad(span), span)
            }
        };
        let (k, v) = match &dict.ty {
            Ty::Dict(k, v) => ((**k).clone(), (**v).clone()),
            t => {
                if !has_bad(t) {
                    let msg =
                        format!("con dos nombres, `for` recorre un `dict`, pero esto es {}", self.show(t));
                    self.wrong_type(msg, &t.clone(), span);
                }
                (Ty::Bad, Ty::Bad)
            }
        };
        self.scopes.push(vec![]);
        let key = self.add_var(key, k, false, false);
        let value = self.add_var(value, v, false, false);
        let body = self.looped(body);
        self.scopes.pop();
        Stmt::Pairs { key, value, dict, body }
    }

    fn ret_value(&mut self, value: Option<&ast::Expr>, span: Span) -> Option<Expr> {
        let ret = self.ret.clone();
        match value {
            Some(e) if ret == Ty::Unit => {
                self.expr(e, None);
                if self.top {
                    self.error("este bloque no entrega ningún valor", e.span);
                } else {
                    self.error_help(
                        "esta función no entrega ningún valor",
                        e.span,
                        "agrega `-> tipo` antes de la `{` de la función",
                    );
                }
                None
            }
            Some(e) => Some(self.want(e, &ret)),
            None => {
                if !matches!(ret, Ty::Unit | Ty::Bad) && ret != result(Ty::Unit) {
                    let msg = format!("este `return` necesita un valor de tipo {}", self.show(&ret));
                    self.error(msg, span);
                }
                None
            }
        }
    }

    fn match_stmt(
        &mut self,
        value: &ast::Expr,
        arms: &[ast::Arm],
        other: Option<&(Span, ast::Block)>,
        span: Span,
    ) -> (Stmt, bool) {
        let v = self.value(value, None);
        let ty = v.ty.clone();
        if !matches!(ty, Ty::Enum(_) | Ty::Int | Ty::Text | Ty::Bool | Ty::Bad) {
            let msg = format!("`match` no funciona con {}", self.show(&ty));
            self.wrong_type(msg, &ty, value.span);
        }
        let mut out = vec![];
        let mut seen: HashSet<String> = HashSet::default();
        let mut all_end = true;
        for arm in arms {
            self.scopes.push(vec![]);
            let (key, pattern) = self.pattern(arm, &ty);
            if !seen.insert(key.clone()) {
                self.error(format!("el caso `{key}` está repetido"), arm.span);
            }
            let (body, ends) = self.block(&arm.body);
            self.scopes.pop();
            all_end &= ends;
            if let Some(p) = pattern {
                out.push((p, body));
            }
        }
        let missing: Vec<String> = match &ty {
            Ty::Enum(i) => {
                let names = self.d.enums[*i].cases.iter().map(|c| c.0);
                names.filter(|n| !seen.contains(*n)).map(|n| format!("`{n}`")).collect()
            }
            Ty::Bool => {
                ["true", "false"].iter().filter(|b| !seen.contains(**b)).map(|b| format!("`{b}`")).collect()
            }
            Ty::Bad => vec![],
            _ => vec!["`else`".into()],
        };
        let other = match other {
            Some((span, block)) => {
                if missing.is_empty() && ty != Ty::Bad {
                    self.error("este `else` sobra: ya están todos los casos", *span);
                }
                let (b, ends) = self.block(block);
                all_end &= ends;
                b
            }
            None => {
                if !missing.is_empty() {
                    let msg = format!("a este `match` le falta {}", missing.join(", "));
                    let start = Span { end: value.span.end, ..span };
                    self.error_help(msg, start, "agrega lo que falta o un `else: ...` para el resto");
                }
                vec![]
            }
        };
        (Stmt::Match { value: v, arms: out, other }, all_end)
    }

    fn pattern(&mut self, arm: &ast::Arm, ty: &Ty) -> (String, Option<Pattern>) {
        let found = match &arm.pattern {
            ast::Pattern::Case(name, data) => {
                let Ty::Enum(i) = ty else {
                    for n in data {
                        self.add_var(n, Ty::Bad, false, false);
                    }
                    if *ty != Ty::Bad {
                        let msg = format!("`{}` no es un caso de {}", name.text, self.show(ty));
                        self.error(msg, name.span);
                    }
                    return (name.text.into(), None);
                };
                let e = &self.d.enums[*i];
                let case = e.cases.iter().position(|c| c.0 == name.text);
                let types: Vec<Ty> =
                    case.map_or(vec![], |c| e.cases[c].1.iter().map(|p| p.1.clone()).collect());
                if case.is_none() {
                    self.error(format!("`{}` no tiene el caso `{}`", e.name, name.text), name.span);
                } else if types.len() != data.len() {
                    let msg = format!(
                        "`{}` tiene {}, pero aquí hay {}",
                        name.text,
                        count(types.len(), "dato"),
                        data.len()
                    );
                    self.error_help(msg, arm.span, "usa `_` para los que no necesites");
                }
                let mut locals = vec![];
                for (j, n) in data.iter().enumerate() {
                    let ty = types.get(j).cloned().unwrap_or(Ty::Bad);
                    locals.push(self.add_var(n, ty, false, false));
                }
                return (name.text.into(), case.map(|c| Pattern::Case(c, locals)));
            }
            ast::Pattern::Int(n) => (Ty::Int, n.to_string(), Pattern::Int(*n)),
            ast::Pattern::Text(s) => (Ty::Text, format!("{s:?}"), Pattern::Text(s.clone())),
            ast::Pattern::Bool(b) => (Ty::Bool, b.to_string(), Pattern::Bool(*b)),
        };
        if *ty != Ty::Bad && *ty != found.0 {
            let msg = format!("se esperaba un caso de {}, pero hay {}", self.show(ty), self.show(&found.0));
            self.error(msg, arm.span);
        }
        (found.1, Some(found.2))
    }

    /// Resuelve algo que se va a cambiar.
    fn place(&mut self, e: &ast::Expr) -> Option<Place> {
        match &e.kind {
            ExprKind::Var(name) => {
                let Some(v) = self.find(name) else {
                    self.expr(e, None);
                    return None;
                };
                let (local, mutable, by_let) = (v.id, v.mutable, v.by_let);
                if !mutable {
                    let help = if *name == "self" {
                        "declara la función con `var self`".to_string()
                    } else if by_let {
                        format!("créalo con `var {name}` en vez de `let {name}`")
                    } else {
                        format!("haz una copia que pueda cambiar: `var copia = {name}`")
                    };
                    self.error_help(format!("`{name}` no puede cambiar"), e.span, help);
                    return None;
                }
                Some(Place { local, steps: vec![], ty: self.locals[local].1.clone() })
            }
            ExprKind::Field(recv, name) => {
                let mut p = self.place(recv)?;
                let (i, ty) = self.field(&p.ty, name)?;
                p.steps.push(Step::Field(i));
                p.ty = ty;
                Some(p)
            }
            ExprKind::Index(recv, index) => {
                let mut p = self.place(recv)?;
                if let Ty::Dict(k, v) = p.ty {
                    let key = self.want(index, &k);
                    p.steps.push(Step::Key(key, e.span));
                    p.ty = *v;
                    return Some(p);
                }
                let index = self.want(index, &Ty::Int);
                p.ty = self.element(&p.ty, recv.span)?;
                p.steps.push(Step::Index(index, e.span));
                Some(p)
            }
            _ => {
                self.error("esto no se puede cambiar; solo se puede cambiar una variable", e.span);
                None
            }
        }
    }

    fn field(&mut self, ty: &Ty, name: &Name) -> Option<(usize, Ty)> {
        let mut is_method = method(ty, name.text).is_some();
        if let Ty::Struct(s) = ty {
            let s = &self.d.structs[*s];
            if let Some(i) = s.fields.iter().position(|f| f.name == name.text) {
                return Some((i, s.fields[i].ty.clone()));
            }
            is_method = s.methods.contains_key(name.text);
        }
        if !has_bad(ty) {
            let msg = format!("{} no tiene el campo `{}`", self.show(ty), name.text);
            if is_method {
                self.error_help(msg, name.span, format!("es una función: `.{}(...)`", name.text));
            } else {
                self.wrong_type(msg, ty, name.span);
            }
        }
        None
    }

    fn element(&mut self, ty: &Ty, span: Span) -> Option<Ty> {
        match ty {
            Ty::List(t) => return Some((**t).clone()),
            Ty::Bad => {}
            Ty::Text => self.error_help(
                "un `text` no se lee con `[ ]`",
                span,
                "usa `.chars()` para obtener la lista de sus letras",
            ),
            _ => {
                let msg =
                    format!("{} no se lee con `[ ]`; solo las listas y los diccionarios", self.show(ty));
                self.wrong_type(msg, ty, span);
            }
        }
        None
    }

    // ---- Expresiones ----

    fn bad(span: Span) -> Expr {
        Expr { kind: Kind::None, ty: Ty::Bad, span }
    }

    /// Una expresión que debe ser justo del tipo `ty`.
    fn want(&mut self, e: &ast::Expr, ty: &Ty) -> Expr {
        let v = self.expr(e, Some(ty));
        self.fit(v, ty)
    }

    fn fits(v: Expr, ty: &Ty) -> Result<Expr, Expr> {
        let span = v.span;
        let wrap = |f: fn(Box<Expr>) -> Kind, v| Expr { kind: f(Box::new(v)), ty: ty.clone(), span };
        if has_bad(&v.ty) || has_bad(ty) || v.ty == *ty {
            return Ok(v);
        }
        match ty {
            Ty::Float => match v.kind {
                // Un número entero escrito directamente sirve como `float`.
                Kind::Int(n) if n.unsigned_abs() <= 1 << 53 => {
                    Ok(Expr { kind: Kind::Float(n as f64), ty: Ty::Float, span })
                }
                _ => Err(v),
            },
            Ty::Opt(t) => Self::fits(v, t).map(|v| wrap(Kind::Some, v)),
            Ty::Result(_) if v.ty == Ty::Error => Ok(wrap(Kind::Fail, v)),
            Ty::Result(t) => Self::fits(v, t).map(|v| wrap(Kind::Ok, v)),
            _ => Err(v),
        }
    }

    fn fit(&mut self, v: Expr, ty: &Ty) -> Expr {
        let v = match Self::fits(v, ty) {
            Ok(v) => return v,
            Err(v) => v,
        };
        let msg = if v.ty == Ty::Unit {
            format!("se esperaba {}, pero esto no entrega ningún valor", self.show(ty))
        } else {
            format!("se esperaba {}, pero esto es {}", self.show(ty), self.show(&v.ty))
        };
        match (&v.ty, ty) {
            (Ty::Int, Ty::Float) => self.error_help(msg, v.span, "conviértelo con `float(...)`"),
            (Ty::Float, Ty::Int) => {
                self.error_help(msg, v.span, "conviértelo con `int(...)`, que entrega `int?`")
            }
            (Ty::Text, Ty::Int) => {
                self.error_help(msg, v.span, "conviértelo con `int(...)`, que entrega `int?`")
            }
            (Ty::Int | Ty::Float | Ty::Bool, Ty::Text) => {
                self.error_help(msg, v.span, "ponlo dentro de un texto: \"{valor}\"")
            }
            (t, _) => self.wrong_type(msg, &t.clone(), v.span),
        }
        Self::bad(v.span)
    }

    /// Una expresión que debe entregar algún valor.
    fn value(&mut self, e: &ast::Expr, expected: Option<&Ty>) -> Expr {
        let v = self.expr(e, expected);
        if v.ty == Ty::Unit {
            self.error("esto no entrega ningún valor", e.span);
            return Self::bad(e.span);
        }
        v
    }

    /// `expected` solo orienta a los valores sin tipo propio, como `none` y
    /// `[]`; quien llama revisa el resultado.
    fn expr(&mut self, e: &ast::Expr, expected: Option<&Ty>) -> Expr {
        let span = e.span;
        let make = |kind, ty| Expr { kind, ty, span };
        let expected = match expected {
            Some(Ty::Result(t)) => Some(&**t),
            t => t,
        };
        match &e.kind {
            ExprKind::Int(n) => make(Kind::Int(*n), Ty::Int),
            ExprKind::Float(n) => make(Kind::Float(*n), Ty::Float),
            ExprKind::Bool(b) => make(Kind::Bool(*b), Ty::Bool),
            ExprKind::None => {
                match expected {
                    Some(t @ Ty::Opt(_)) => return make(Kind::None, t.clone()),
                    Some(Ty::Bad) => {}
                    Some(Ty::Unit) => self.error("aquí no se puede usar `none`", span),
                    Some(t) => {
                        let msg = format!("se esperaba {}, que nunca es `none`", self.show(t));
                        let help = format!("para permitirlo usa el tipo `{}?`", self.d.show(t));
                        self.error_help(msg, span, help);
                    }
                    None => self.error_help(
                        "no se sabe de qué tipo es este `none`",
                        span,
                        "escribe el tipo, por ejemplo `let x: int? = none`",
                    ),
                }
                Self::bad(span)
            }
            ExprKind::Str(parts) => match parts.as_slice() {
                [] => make(Kind::Text(String::new()), Ty::Text),
                [StrPart::Lit(s)] => make(Kind::Text(s.clone()), Ty::Text),
                _ => {
                    let mut out = vec![];
                    for p in parts {
                        out.push(match p {
                            StrPart::Lit(s) => make(Kind::Text(s.clone()), Ty::Text),
                            StrPart::Code(e) => self.value(e, None),
                        });
                    }
                    make(Kind::Interp(out), Ty::Text)
                }
            },
            ExprKind::Var(name) => self.variable(name, span),
            ExprKind::List(items) => self.list_literal(items, expected, span),
            ExprKind::Dict(pairs) => self.dict_literal(pairs, expected, span),
            ExprKind::Call(name, args) => self.call(name, args, span),
            ExprKind::Method(recv, name, args) => self.method_call(recv, name, args, span),
            ExprKind::Field(recv, name) => {
                if let Some(e) = self.qualified(recv, name, None, span) {
                    return e;
                }
                let r = self.value(recv, None);
                if r.ty == Ty::Error && name.text == "message" {
                    return make(Kind::Builtin("Error.message", vec![r]), Ty::Text);
                }
                match self.field(&r.ty, name) {
                    Some((i, ty)) => make(Kind::Field(Box::new(r), i), ty),
                    None => Self::bad(span),
                }
            }
            ExprKind::Index(recv, index) => {
                let r = self.value(recv, None);
                if let Ty::Dict(k, v) = &r.ty {
                    let (k, v) = ((**k).clone(), (**v).clone());
                    let key = self.want(index, &k);
                    return make(Kind::Builtin("dict.get", vec![r, key]), opt(v));
                }
                let i = self.want(index, &Ty::Int);
                match self.element(&r.ty, recv.span) {
                    Some(ty) => make(Kind::Index(Box::new(r), Box::new(i)), ty),
                    None => Self::bad(span),
                }
            }
            ExprKind::Neg(e) => {
                let v = self.value(e, None);
                match v.ty {
                    Ty::Int | Ty::Float => {
                        let ty = v.ty.clone();
                        make(Kind::Neg(Box::new(v)), ty)
                    }
                    Ty::Bad => v,
                    _ => {
                        let msg = format!("`-` no funciona con {}", self.show(&v.ty));
                        self.wrong_type(msg, &v.ty, span);
                        Self::bad(span)
                    }
                }
            }
            ExprKind::Not(e) => make(Kind::Not(Box::new(self.want(e, &Ty::Bool))), Ty::Bool),
            ExprKind::Try(e) => self.try_expr(e, span),
            ExprKind::Binary(op, l, r) => self.binary(*op, l, r, expected, span),
        }
    }

    fn variable(&mut self, name: &str, span: Span) -> Expr {
        if let Some(v) = self.find(name) {
            return Expr { kind: Kind::Local(v.id), ty: self.locals[v.id].1.clone(), span };
        }
        let msg = format!("no existe `{name}`");
        let item = self.d.scopes[self.module].names.get(name).map(|i| i.0);
        match item {
            _ if name == "self" => self.error("`self` solo existe en las funciones de un `struct`", span),
            _ if name == "_" => self.error("`_` descarta un dato; no se puede leer", span),
            Some(Item::Func(_)) => {
                self.error_help(msg, span, format!("es una función; llámala con `{name}(...)`"))
            }
            Some(Item::Struct(_)) => {
                self.error_help(msg, span, format!("es un `struct`; créalo con `{name}(...)`"))
            }
            Some(Item::Enum(_)) => {
                self.error_help(msg, span, format!("es un `enum`; elige un caso con `{name}.caso`"))
            }
            Some(Item::Module(_)) => {
                self.error_help(msg, span, format!("es un archivo; usa algo suyo con `{name}.nombre`"))
            }
            None if FUNCTIONS.contains(&name) => {
                self.error_help(msg, span, format!("es una función; llámala con `{name}(...)`"))
            }
            None => {
                let lower = name.to_lowercase();
                match lower.as_str() {
                    "true" | "false" | "none" => {
                        self.error_help(msg, span, format!("se escribe `{lower}`, con minúscula"))
                    }
                    "null" | "nil" => self.error_help(msg, span, "un valor ausente es `none`"),
                    _ => self.error(msg, span),
                }
            }
        }
        Self::bad(span)
    }

    fn list_literal(&mut self, items: &[ast::Expr], expected: Option<&Ty>, span: Span) -> Expr {
        let expected = match expected {
            Some(Ty::Opt(t)) => Some(&**t),
            t => t,
        };
        if let (true, Some(t @ Ty::Dict(..))) = (items.is_empty(), expected) {
            return Expr { kind: Kind::Dict(vec![]), ty: t.clone(), span };
        }
        let mut elem = match expected {
            Some(Ty::List(t)) => Some((**t).clone()),
            _ => None,
        };
        let mut out = vec![];
        for i in items {
            let v = match &elem {
                Some(t) => self.want(i, &t.clone()),
                None => self.value(i, None),
            };
            elem.get_or_insert_with(|| v.ty.clone());
            out.push(v);
        }
        match elem {
            Some(t) => Expr { kind: Kind::List(out), ty: list(t), span },
            None => {
                if expected != Some(&Ty::Bad) {
                    self.error_help(
                        "no se sabe qué contiene esta lista vacía",
                        span,
                        "escribe el tipo, por ejemplo `var xs: list[int] = []` o `var d: dict[text, int] = []`",
                    );
                }
                Self::bad(span)
            }
        }
    }

    fn dict_literal(&mut self, pairs: &[(ast::Expr, ast::Expr)], expected: Option<&Ty>, span: Span) -> Expr {
        let expected = match expected {
            Some(Ty::Opt(t)) => Some(&**t),
            t => t,
        };
        let mut types = match expected {
            Some(Ty::Dict(k, v)) => Some(((**k).clone(), (**v).clone())),
            _ => None,
        };
        let known = types.is_some();
        let mut out = vec![];
        let mut seen: HashSet<String> = HashSet::default();
        for (key, value) in pairs {
            let (k, v) = match &types {
                Some((k, v)) => (self.want(key, &k.clone()), self.want(value, &v.clone())),
                None => (self.value(key, None), self.value(value, None)),
            };
            if types.is_none() {
                self.diags.extend(self.d.bad_key(&k.ty, k.span));
                if let Ty::Opt(_) = v.ty {
                    self.diags.push(optional_value(v.span));
                }
                types = Some((k.ty.clone(), v.ty.clone()));
            }
            let text = match &k.kind {
                Kind::Int(n) => Some(n.to_string()),
                Kind::Text(s) => Some(format!("{s:?}")),
                _ => None,
            };
            if let Some(t) = text {
                if !seen.insert(t.clone()) {
                    self.error(format!("la clave {t} está repetida"), k.span);
                }
            }
            out.push((k, v));
        }
        let (k, v) = types.unwrap_or((Ty::Bad, Ty::Bad));
        // Un tipo que no sirve como clave ya se informó; no se sigue con él.
        if !known && self.d.bad_key(&k, span).is_some() {
            return Self::bad(span);
        }
        Expr { kind: Kind::Dict(out), ty: Ty::Dict(Box::new(k), Box::new(v)), span }
    }

    fn try_expr(&mut self, e: &ast::Expr, span: Span) -> Expr {
        let v = self.expr(e, None);
        let ty = match &v.ty {
            Ty::Result(t) => (**t).clone(),
            Ty::Bad => return v,
            _ => {
                self.error("`try` sobra: esto no puede fallar", span);
                return v;
            }
        };
        if !self.top && !matches!(self.ret, Ty::Result(_) | Ty::Bad) {
            let help = match &self.ret {
                Ty::Unit => "agrega `-> none or Error` a la función".to_string(),
                t => format!("cambia lo que entrega la función a `{} or Error`", self.d.show(t)),
            };
            self.error_help("`try` pasa el error a quien llamó, y esta función no puede fallar", span, help);
        }
        Expr { kind: Kind::Try(Box::new(v)), ty, span }
    }

    fn binary(
        &mut self,
        op: BinOp,
        left: &ast::Expr,
        right: &ast::Expr,
        expected: Option<&Ty>,
        span: Span,
    ) -> Expr {
        let make = |l, r, ty| Expr { kind: Kind::Binary(op, Box::new(l), Box::new(r)), ty, span };
        match op {
            BinOp::And | BinOp::Or => {
                let l = self.want(left, &Ty::Bool);
                let r = self.want(right, &Ty::Bool);
                make(l, r, Ty::Bool)
            }
            BinOp::Default => {
                let l = self.value(left, None);
                let ty = match &l.ty {
                    Ty::Opt(t) | Ty::Result(t) if **t != Ty::Unit => (**t).clone(),
                    t => {
                        if *t != Ty::Bad {
                            let msg = format!("esto es {}, que siempre tiene un valor", self.show(t));
                            self.error_help(msg, left.span, "`??` es para valores que pueden faltar");
                        }
                        self.expr(right, expected);
                        return Self::bad(span);
                    }
                };
                let r = self.want(right, &ty);
                make(l, r, ty)
            }
            BinOp::Eq | BinOp::Ne => {
                // `none` y `[]` toman el tipo del otro lado.
                let guided = matches!(&left.kind, ExprKind::None)
                    || matches!(&left.kind, ExprKind::List(v) if v.is_empty());
                let (l, r) = if guided {
                    let r = self.value(right, None);
                    (self.value(left, Some(&r.ty)), r)
                } else {
                    let l = self.value(left, None);
                    let r = self.value(right, Some(&l.ty));
                    (l, r)
                };
                let (l, r) = self.same(l, r);
                make(l, r, Ty::Bool)
            }
            _ => {
                let hint = if op == BinOp::Add { expected } else { None };
                let l = self.value(left, hint);
                let r = self.value(right, Some(&l.ty));
                if has_bad(&l.ty) || has_bad(&r.ty) {
                    return Self::bad(span);
                }
                for (v, e) in [(&l, left), (&r, right)] {
                    if !supports(op, &v.ty) {
                        let msg = format!("`{}` no funciona con {}", op.symbol(), self.show(&v.ty));
                        self.wrong_type(msg, &v.ty, e.span);
                        return Self::bad(span);
                    }
                }
                if op == BinOp::Add && (l.ty == Ty::Text) != (r.ty == Ty::Text) {
                    let msg = format!("no se puede sumar {} con {}", self.show(&l.ty), self.show(&r.ty));
                    self.error_help(msg, span, "arma el texto con llaves: \"total: {valor}\"");
                    return Self::bad(span);
                }
                let (l, r) = self.same(l, r);
                if has_bad(&l.ty) || has_bad(&r.ty) {
                    return Self::bad(span);
                }
                let compares = matches!(op, BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge);
                let ty = if compares { Ty::Bool } else { l.ty.clone() };
                make(l, r, ty)
            }
        }
    }

    /// Lleva dos valores al mismo tipo.
    fn same(&mut self, l: Expr, r: Expr) -> (Expr, Expr) {
        let ty = r.ty.clone();
        match Self::fits(l, &ty) {
            Ok(l) => (l, r),
            Err(l) => {
                let ty = l.ty.clone();
                let r = self.fit(r, &ty);
                (l, r)
            }
        }
    }

    // ---- Llamadas ----

    /// Argumentos por posición. `None` acepta cualquier tipo.
    fn args(&mut self, name: &str, args: &[ast::Arg], params: &[Option<Ty>], span: Span) -> Vec<Expr> {
        if args.len() != params.len() {
            let msg =
                format!("`{name}` recibe {}, pero aquí hay {}", count(params.len(), "valor"), args.len());
            self.error(msg, span);
        }
        let mut out = vec![];
        for (i, a) in args.iter().enumerate() {
            if let Some(n) = &a.name {
                self.error_help(
                    "los nombres solo se usan al crear un `struct`",
                    n.span,
                    "escribe solo el valor; importa su posición",
                );
            }
            out.push(match params.get(i) {
                Some(Some(t)) => self.want(&a.value, t),
                _ => self.value(&a.value, None),
            });
        }
        out
    }

    fn call(&mut self, name: &Name, args: &[ast::Arg], span: Span) -> Expr {
        let make = |kind, ty| Expr { kind, ty, span };
        let text = name.text;
        match self.d.scopes[self.module].names.get(text) {
            Some((item @ (Item::Func(_) | Item::Struct(_)), _)) => {
                return self.call_item(*item, name, args, span)
            }
            Some((Item::Enum(_), _)) => {
                let help = format!("elige un caso con `{text}.caso`");
                self.error_help(format!("`{text}` es un `enum`"), name.span, help);
                return Self::bad(span);
            }
            _ => {}
        }
        let any = [None];
        match text {
            "print" => make(Kind::Builtin("print", self.args(text, args, &any, span)), Ty::Unit),
            "panic" => {
                let args = self.args(text, args, &[Some(Ty::Text)], span);
                make(Kind::Builtin("panic", args), Ty::Unit)
            }
            "Error" => {
                let args = self.args(text, args, &[Some(Ty::Text)], span);
                make(Kind::Builtin("Error", args), Ty::Error)
            }
            "input" => {
                let params = if args.is_empty() { vec![] } else { vec![Some(Ty::Text)] };
                make(Kind::Builtin("input", self.args(text, args, &params, span)), opt(Ty::Text))
            }
            "len" => {
                let args = self.args(text, args, &any, span);
                self.only(text, &args, |t| matches!(t, Ty::Text | Ty::List(_) | Ty::Dict(..)));
                make(Kind::Builtin("len", args), Ty::Int)
            }
            "abs" => {
                let args = self.args(text, args, &any, span);
                self.only(text, &args, |t| matches!(t, Ty::Int | Ty::Float));
                let ty = args.first().map_or(Ty::Bad, |a| a.ty.clone());
                make(Kind::Builtin("abs", args), ty)
            }
            "max" | "min" => {
                let mut v = self.args(text, args, &[None, None], span);
                self.only(text, &v, |t| matches!(t, Ty::Int | Ty::Float));
                if v.len() != 2 || v.iter().any(|a| has_bad(&a.ty)) {
                    return Self::bad(span);
                }
                let r = v.pop().unwrap();
                let l = v.pop().unwrap();
                let (l, r) = self.same(l, r);
                let ty = l.ty.clone();
                make(Kind::Builtin(if text == "max" { "max" } else { "min" }, vec![l, r]), ty)
            }
            "int" => {
                let args = self.args(text, args, &any, span);
                self.only(text, &args, |t| matches!(t, Ty::Text | Ty::Float));
                make(Kind::Builtin("int", args), opt(Ty::Int))
            }
            "float" => {
                let args = self.args(text, args, &any, span);
                self.only(text, &args, |t| matches!(t, Ty::Text | Ty::Int));
                let from_text = args.first().is_some_and(|a| a.ty == Ty::Text);
                let ty = if from_text { opt(Ty::Float) } else { Ty::Float };
                make(Kind::Builtin("float", args), ty)
            }
            _ => {
                let msg = format!("no existe la función `{text}`");
                match text {
                    "str" | "text" | "string" => {
                        self.error_help(msg, name.span, "ponlo dentro de un texto: \"{valor}\"")
                    }
                    "range" => self.error_help(msg, name.span, "un rango se escribe `0..10`"),
                    "open" => self.error_help(msg, name.span, "usa `files.read(...)` o `files.write(...)`"),
                    _ => self.error(msg, name.span),
                }
                for a in args {
                    self.expr(&a.value, None);
                }
                Self::bad(span)
            }
        }
    }

    fn only(&mut self, name: &str, args: &[Expr], ok: fn(&Ty) -> bool) {
        for a in args {
            if !has_bad(&a.ty) && !ok(&a.ty) {
                let msg = format!("`{name}` no funciona con {}", self.show(&a.ty));
                self.wrong_type(msg, &a.ty, a.span);
            }
        }
    }

    fn call_item(&mut self, item: Item, name: &Name, args: &[ast::Arg], span: Span) -> Expr {
        match item {
            Item::Func(i) => {
                let sig = &self.d.sigs[i];
                let params: Vec<_> = sig.params.iter().map(|p| Some(p.1.clone())).collect();
                let args = self.args(name.text, args, &params, span);
                Expr { kind: Kind::Call(i, args), ty: sig.ret.clone(), span }
            }
            Item::Struct(i) => self.build(i, name, args, span),
            _ => Self::bad(span),
        }
    }

    fn build(&mut self, i: usize, name: &Name, args: &[ast::Arg], span: Span) -> Expr {
        let fields = &self.d.structs[i].fields;
        let mut out: Vec<(usize, Expr)> = vec![];
        let mut complete = true;
        for a in args {
            let Some(n) = &a.name else {
                let first = fields.first().map_or("campo", |f| f.name);
                self.error_help(
                    format!("al crear `{}` cada valor lleva el nombre de su campo", name.text),
                    a.value.span,
                    format!("escribe `{}({first}: ...)`", name.text),
                );
                self.expr(&a.value, None);
                complete = false;
                continue;
            };
            let Some(f) = fields.iter().position(|f| f.name == n.text) else {
                self.error(format!("`{}` no tiene el campo `{}`", name.text, n.text), n.span);
                self.expr(&a.value, None);
                continue;
            };
            if out.iter().any(|(g, _)| *g == f) {
                self.error(format!("el campo `{}` está repetido", n.text), n.span);
            }
            let v = self.want(&a.value, &fields[f].ty);
            out.push((f, v));
        }
        let mut missing = vec![];
        for (f, field) in fields.iter().enumerate() {
            if out.iter().any(|(g, _)| *g == f) {
                continue;
            }
            match field.default {
                Some(d) => out.push((f, Expr { kind: Kind::Call(d, vec![]), ty: field.ty.clone(), span })),
                None => missing.push(format!("`{}`", field.name)),
            }
        }
        if complete && !missing.is_empty() {
            self.error(format!("a `{}` le falta {}", name.text, missing.join(", ")), span);
        }
        Expr { kind: Kind::New(out), ty: Ty::Struct(i), span }
    }

    /// `a.b` o `a.b(...)` cuando `a` no es un valor, sino un archivo importado,
    /// un permiso o un `enum`.
    fn qualified(
        &mut self,
        recv: &ast::Expr,
        name: &Name,
        args: Option<&[ast::Arg]>,
        span: Span,
    ) -> Option<Expr> {
        let d = self.d;
        // `archivo.Enum.Caso`
        if let ExprKind::Field(module, e) = &recv.kind {
            let ExprKind::Var(module) = &module.kind else { return None };
            if self.find(module).is_some() {
                return None;
            }
            let Some((Item::Module(m), _)) = d.scopes[self.module].names.get(module) else { return None };
            let Some((Item::Enum(i), public)) = d.scopes[*m].names.get(e.text) else { return None };
            if !public {
                self.diags.push(private(e));
            }
            return Some(self.case(*i, name, args, span));
        }
        let ExprKind::Var(first) = &recv.kind else { return None };
        if self.find(first).is_some() {
            return None;
        }
        match d.scopes[self.module].names.get(first) {
            Some((Item::Enum(i), _)) => return Some(self.case(*i, name, args, span)),
            Some((Item::Module(m), _)) => {
                match d.scopes[*m].names.get(name.text) {
                    Some((item @ (Item::Func(_) | Item::Struct(_)), public)) => {
                        if !public {
                            self.diags.push(private(name));
                        }
                        if let Some(args) = args {
                            return Some(self.call_item(*item, name, args, span));
                        }
                        let help = format!("escribe `{first}.{}(...)`", name.text);
                        self.error_help(format!("a `{}` le faltan los paréntesis", name.text), span, help);
                    }
                    Some((Item::Enum(_), _)) => {
                        self.error(format!("`{}` es un `enum`; elige uno de sus casos", name.text), span)
                    }
                    _ => self.error(format!("`{first}` no tiene `{}`", name.text), name.span),
                }
                return Some(Self::bad(span));
            }
            _ => {}
        }
        let (permission, _) = PERMISSIONS.iter().find(|p| p.0 == *first)?;
        let Some((id, params, ret)) = guarded(permission, name.text) else {
            self.error(format!("`{permission}` no tiene `{}`", name.text), name.span);
            return Some(Self::bad(span));
        };
        self.used.insert(permission);
        if !d.scopes[self.module].uses.iter().any(|(p, _)| p == permission) {
            let help = format!("agrega `use {permission}` en la cabecera, entre las líneas `---`");
            self.error_help(format!("`{id}` necesita el permiso `{permission}`"), span, help);
        }
        let Some(args) = args else {
            self.error_help(
                format!("a `{id}` le faltan los paréntesis"),
                span,
                format!("escribe `{id}(...)`"),
            );
            return Some(Self::bad(span));
        };
        let params: Vec<_> = params.into_iter().map(Some).collect();
        let args = self.args(id, args, &params, span);
        Some(Expr { kind: Kind::Builtin(id, args), ty: ret, span })
    }

    fn case(&mut self, i: usize, name: &Name, args: Option<&[ast::Arg]>, span: Span) -> Expr {
        let e = &self.d.enums[i];
        let Some(c) = e.cases.iter().position(|c| c.0 == name.text) else {
            self.error(format!("`{}` no tiene el caso `{}`", e.name, name.text), name.span);
            return Self::bad(span);
        };
        let params: Vec<_> = e.cases[c].1.iter().map(|p| Some(p.1.clone())).collect();
        if params.is_empty() && args.is_some() {
            self.error(format!("el caso `{}` no lleva datos: quita los paréntesis", name.text), span);
        }
        let args = self.args(name.text, args.unwrap_or(&[]), &params, span);
        Expr { kind: Kind::Case(c, args), ty: Ty::Enum(i), span }
    }

    fn method_call(&mut self, recv: &ast::Expr, name: &Name, args: &[ast::Arg], span: Span) -> Expr {
        if let Some(e) = self.qualified(recv, name, Some(args), span) {
            return e;
        }
        let make = |kind, ty| Expr { kind, ty, span };
        if let Some(e) = self.change_call(recv, name, args, span) {
            return e;
        }
        let r = self.value(recv, None);
        if let Ty::Struct(s) = r.ty {
            if let Some(&i) = self.d.structs[s].methods.get(name.text) {
                let sig = &self.d.sigs[i];
                if sig.this == SelfKind::Change {
                    self.place(recv);
                    return Self::bad(span);
                }
                let params: Vec<_> = sig.params[1..].iter().map(|p| Some(p.1.clone())).collect();
                let mut all = vec![r];
                all.extend(self.args(name.text, args, &params, span));
                return make(Kind::Call(i, all), sig.ret.clone());
            }
        }
        match method(&r.ty, name.text) {
            Some(m) if m.changes => {
                self.place(recv);
                Self::bad(span)
            }
            Some(m) => {
                let params: Vec<_> = m.params.into_iter().map(Some).collect();
                let mut all = vec![r];
                all.extend(self.args(name.text, args, &params, span));
                make(Kind::Builtin(m.id, all), m.ret)
            }
            None => {
                if !has_bad(&r.ty) {
                    let msg = format!("{} no tiene la función `{}`", self.show(&r.ty), name.text);
                    match name.text {
                        "append" => self.error_help(msg, name.span, "para agregar al final usa `.push(...)`"),
                        "len" | "length" | "size" => self.error_help(msg, name.span, "usa `len(...)`"),
                        "get" | "has" if matches!(r.ty, Ty::Dict(..)) => self.error_help(
                            msg,
                            name.span,
                            "usa `d[clave]` para leer y `.contains(clave)` para saber si está",
                        ),
                        _ => self.wrong_type(msg, &r.ty, name.span),
                    }
                }
                for a in args {
                    self.expr(&a.value, None);
                }
                Self::bad(span)
            }
        }
    }

    /// Una llamada que cambia el lugar donde se hace, como `xs.push(1)`. Se
    /// resuelve antes de leer el objeto, porque leer `d[clave]` entrega un
    /// opcional, mientras que para cambiarlo la clave tiene que existir.
    fn change_call(&mut self, recv: &ast::Expr, name: &Name, args: &[ast::Arg], span: Span) -> Option<Expr> {
        let ty = self.place_type(recv)?;
        if let Ty::Struct(s) = ty {
            let i = *self.d.structs[s].methods.get(name.text)?;
            let sig = &self.d.sigs[i];
            if sig.this != SelfKind::Change {
                return None;
            }
            let params: Vec<_> = sig.params[1..].iter().map(|p| Some(p.1.clone())).collect();
            let place = self.place(recv);
            let args = self.args(name.text, args, &params, span);
            let call = |p| Expr { kind: Kind::CallChange(i, Box::new(p), args), ty: sig.ret.clone(), span };
            return Some(place.map_or_else(|| Self::bad(span), call));
        }
        let m = method(&ty, name.text).filter(|m| m.changes)?;
        let params: Vec<_> = m.params.into_iter().map(Some).collect();
        let place = self.place(recv);
        let args = self.args(name.text, args, &params, span);
        let call = |p| Expr { kind: Kind::Change(m.id, Box::new(p), args), ty: m.ret, span };
        Some(place.map_or_else(|| Self::bad(span), call))
    }

    /// El tipo de una variable o de una parte de ella, sin informar errores.
    fn place_type(&self, e: &ast::Expr) -> Option<Ty> {
        match &e.kind {
            ExprKind::Var(name) => Some(self.locals[self.find(name)?.id].1.clone()),
            ExprKind::Field(recv, name) => match self.place_type(recv)? {
                Ty::Struct(s) => {
                    let mut fields = self.d.structs[s].fields.iter();
                    fields.find(|f| f.name == name.text).map(|f| f.ty.clone())
                }
                _ => None,
            },
            ExprKind::Index(recv, _) => match self.place_type(recv)? {
                Ty::List(t) => Some(*t),
                Ty::Dict(_, v) => Some(*v),
                _ => None,
            },
            _ => None,
        }
    }
}

fn count(n: usize, what: &str) -> String {
    match (n, what) {
        (1, w) => format!("1 {w}"),
        (n, "valor") => format!("{n} valores"),
        (n, w) => format!("{n} {w}s"),
    }
}

fn supports(op: BinOp, t: &Ty) -> bool {
    match op {
        BinOp::Add => matches!(t, Ty::Int | Ty::Float | Ty::Text | Ty::List(_)),
        BinOp::Sub | BinOp::Mul | BinOp::Div | BinOp::Rem => matches!(t, Ty::Int | Ty::Float),
        BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge => matches!(t, Ty::Int | Ty::Float | Ty::Text),
        _ => true,
    }
}

/// Si algún `break` de estas instrucciones sale del ciclo que las rodea.
fn has_break(b: &[Stmt]) -> bool {
    b.iter().any(|s| match s {
        Stmt::Break => true,
        Stmt::If { then, other, .. } => has_break(then) || has_break(other),
        Stmt::Match { arms, other, .. } => arms.iter().any(|a| has_break(&a.1)) || has_break(other),
        _ => false,
    })
}
