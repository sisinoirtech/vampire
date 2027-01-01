//! Revisa nombres, tipos y permisos.
//!
//! Primero se leen las declaraciones de todos los archivos. Después cada
//! función se revisa por separado, usando solo esas declaraciones; por eso se
//! pueden revisar en paralelo.

pub mod ask;
mod body;
mod builtins;

use crate::arena::{HashMap, HashSet};
use crate::ast::{self, Name, SelfKind};
use crate::diag::{Diag, Span};
use crate::parser::TUPLE_FIELDS;
use crate::typed::*;
use body::{Body, Out};
use builtins::*;
use std::sync::{Arc, Mutex, OnceLock};

fn opt(t: Ty) -> Ty {
    Ty::Opt(Box::new(t))
}

fn list(t: Ty) -> Ty {
    Ty::List(Box::new(t))
}

fn result(t: Ty) -> Ty {
    Ty::Result(Box::new(t))
}

// ---- Declaraciones ----

#[derive(Clone, Copy)]
enum Item {
    Func(usize),
    Struct(usize),
    Enum(usize),
    Const(usize),
    Module(usize),
    Interface(usize),
    Alias(usize),
}

struct Scope {
    names: HashMap<&'static str, (Item, bool)>,
    uses: Vec<(&'static str, Span)>,
    bundled: bool,
}

struct Sig {
    name: &'static str,
    this: SelfKind,
    /// Los tipos por elegir: primero los del `struct` y luego los propios.
    generics: Vec<Ty>,
    params: Vec<(&'static str, Ty)>,
    /// Función que calcula cada parámetro que se puede omitir.
    defaults: Vec<Option<usize>>,
    ret: Ty,
    /// Está escrita en C.
    external: Option<Arc<External>>,
    /// Solo se usa desde el módulo que la define.
    private: bool,
    module: usize,
}

/// Un valor con nombre. Su tipo puede salir de su contenido, así que las
/// constantes se revisan antes que las funciones.
struct Const<'a> {
    public: bool,
    module: usize,
    func: usize,
    value: &'a ast::Expr,
    ty: OnceLock<Ty>,
    out: Mutex<Option<Out>>,
}

/// Otro nombre para un tipo.
struct Alias<'a> {
    module: usize,
    alias: &'a ast::Alias,
    generics: Vec<Ty>,
    /// Depende de sí mismo, así que no es ningún tipo.
    endless: bool,
}

struct Decls<'a> {
    scopes: Vec<Scope>,
    /// Al final van las tuplas, de 2 a 8 valores.
    structs: Vec<Struct>,
    tuples: usize,
    enums: Vec<Enum>,
    interfaces: Vec<Interface>,
    aliases: Vec<Alias<'a>>,
    consts: Vec<Const<'a>>,
    sigs: Vec<Sig>,
    /// Archivo con las funciones de listas escritas en Vampire.
    /// Archivos con las funciones de listas y de textos, si se cargaron.
    auto: [Option<usize>; 2],
}

enum Code<'a> {
    Func(&'a ast::Func),
    /// Valor inicial de un campo.
    Default(&'a ast::Expr),
    Const(usize),
    /// Un bloque `molly` o una prueba: ahí un `try` que falla cierra el programa.
    Top(&'a ast::Block),
}

pub struct Checked {
    /// `None` si hay errores.
    pub program: Option<Program>,
    pub diags: Vec<Diag>,
    /// Resumen de cada archivo para `vampire map`.
    pub outline: Vec<Vec<Line>>,
}

/// Una línea del resumen: un permiso, un tipo, un campo, una función.
pub struct Line {
    pub text: String,
    /// Su nombre, que apunta al texto del archivo.
    pub at: Option<&'static str>,
    /// No se ve desde otros archivos.
    pub private: bool,
}

/// `auto` son las posiciones de los archivos con funciones de listas y de textos,
/// si se cargaron. Con `trust` no se revisa por dentro lo que viene con Vampire,
/// que ya está probado: alcanza para buscar errores, no para compilar.
///
/// `files` dice en qué archivo está cada módulo.
pub fn check(
    modules: &[ast::Module],
    files: Vec<usize>,
    auto: [Option<usize>; 2],
    with_outline: bool,
    trust: bool,
) -> Checked {
    let mut diags = vec![];
    let (decls, code) = declare(modules, auto, &mut diags);
    for i in 0..decls.consts.len() {
        const_type(&decls, i, &[]);
    }

    // Preguntar cuántos núcleos hay cuesta más que revisar un archivo chico.
    let real = code.iter().filter(|(m, _)| !(trust && modules[*m].bundled)).count();
    let threads = if real > 400 { crate::cores() } else { 1 };
    let size = code.len().div_ceil(threads).max(1);
    let run = |start: usize, part: &[(usize, Code)]| -> Vec<Out> {
        let check = |(i, (m, c)): (usize, &(usize, Code))| match c {
            Code::Const(n) => decls.consts[*n].out.lock().unwrap().take().unwrap(),
            _ if trust && modules[*m].bundled => Out::default(),
            _ => Body::check(&decls, *m, start + i, c, &[]),
        };
        part.iter().enumerate().map(check).collect()
    };
    let bodies: Vec<Out> = if threads == 1 {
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
    for (out, (module, _)) in bodies.into_iter().zip(&code) {
        diags.extend(out.diags);
        used.extend(out.used.into_iter().map(|p| (*module, p)));
        funcs.push(Arc::new(out.func));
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
    let program = Program {
        has_permissions: decls.scopes.iter().any(|s| !s.uses.is_empty()),
        consts: decls.consts.iter().map(|c| c.func).collect(),
        structs: decls.structs,
        enums: decls.enums,
        interfaces: decls.interfaces,
        files,
        funcs,
        molly,
        tests,
    };
    Checked { program: ok.then_some(program), diags, outline }
}

/// El tipo de una constante. `None` si para saberlo hace falta la misma
/// constante, que está en `visiting`.
fn const_type(d: &Decls, i: usize, visiting: &[usize]) -> Option<Ty> {
    let c = &d.consts[i];
    if let (Some(t), false) = (c.ty.get(), visiting.is_empty() && c.out.lock().unwrap().is_none()) {
        return Some(t.clone());
    }
    if visiting.contains(&i) {
        return None;
    }
    let visiting = [visiting, &[i]].concat();
    let out = Body::check(d, c.module, c.func, &Code::Const(i), &visiting);
    let ty = c.ty.get_or_init(|| out.func.ret.clone()).clone();
    *c.out.lock().unwrap() = Some(out);
    Some(ty)
}

/// Quien importa un archivo tiene que declarar también sus permisos.
fn imported_permissions(
    modules: &[ast::Module],
    decls: &Decls,
    used: &mut HashSet<(usize, &'static str)>,
    diags: &mut Vec<Diag>,
) {
    for (m, module) in modules.iter().enumerate() {
        if let Some((_, span)) = module.links.first().filter(|_| !module.bundled) {
            used.insert((m, "c"));
            if !decls.scopes[m].uses.iter().any(|(p, _)| *p == "c") {
                diags.push(
                    Diag::error("usar código en C necesita el permiso `c`", *span)
                        .help("agrega `use c` en la cabecera, entre las líneas `---`"),
                );
            }
        }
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
            // Las bibliotecas incluidas pueden usarlo desde C.
            if !used.contains(&(m, *p)) && !module.bundled && !module.shared {
                let msg = format!("se pide el permiso `{p}`, pero no se usa");
                diags.push(Diag::warning(msg, *span).help("quítalo para pedir solo lo necesario"));
            }
        }
    }
}

fn declare<'a>(
    modules: &'a [ast::Module],
    auto: [Option<usize>; 2],
    diags: &mut Vec<Diag>,
) -> (Decls<'a>, Vec<(usize, Code<'a>)>) {
    let mut d = Decls {
        scopes: vec![],
        structs: vec![],
        tuples: 0,
        enums: vec![],
        interfaces: vec![],
        aliases: vec![],
        consts: vec![],
        sigs: vec![],
        auto,
    };
    let mut structs = vec![];
    let mut interfaces = vec![];
    let mut enums = vec![];

    // Nombres. Las funciones y constantes reciben su número más abajo.
    let mut next_func = 0;
    let mut next_const = 0;
    for (m, module) in modules.iter().enumerate() {
        let mut scope = Scope { names: HashMap::default(), uses: vec![], bundled: module.bundled };
        let mut add = |n: &Name, item, public, diags: &mut Vec<Diag>| {
            // Una biblioteca puede llamarse como una función: `input.x` e `input()`
            // no se confunden.
            let is_module = matches!(item, Item::Module(_));
            // Los tipos menos comunes no le quitan su nombre a nadie.
            let own = (TYPE_NAMES.contains(&n.text) && !NEW_TYPES.contains(&n.text))
                || (FUNCTIONS.contains(&n.text) && !is_module)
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
            let generics = generics(&s.generics, 0, diags);
            let name = s.name.text;
            d.structs.push(Struct {
                name,
                generics,
                fields: vec![],
                methods: HashMap::default(),
                consts: HashMap::default(),
                module: m,
                tuple: false,
            });
        }
        for i in &module.interfaces {
            add(&i.name, Item::Interface(interfaces.len()), i.public, diags);
            interfaces.push((m, i));
            d.interfaces.push(Interface { name: i.name.text, methods: vec![] });
        }
        for a in &module.aliases {
            add(&a.name, Item::Alias(d.aliases.len()), a.public, diags);
            let generics = generics(&a.generics, 0, diags);
            d.aliases.push(Alias { module: m, alias: a, generics, endless: false });
        }
        for e in &module.enums {
            add(&e.name, Item::Enum(enums.len()), e.public, diags);
            enums.push((m, e));
            let generics = generics(&e.generics, 0, diags);
            d.enums.push(Enum {
                name: e.name.text,
                generics,
                cases: vec![],
                boxed: vec![],
                methods: HashMap::default(),
                consts: HashMap::default(),
            });
        }
        for c in &module.consts {
            add(&c.name, Item::Const(next_const), c.public, diags);
            next_const += 1;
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

    d.tuples = d.structs.len();
    let most = if modules.iter().any(|m| m.tuples) { TUPLE_FIELDS.len() } else { 0 };
    for n in 2..=most {
        let generics: Vec<Ty> =
            TUPLE_FIELDS[..n].iter().enumerate().map(|(i, name)| Ty::Param(i, Bound::None, name)).collect();
        let field = |(i, ty): (usize, &Ty)| Field {
            name: TUPLE_FIELDS[i],
            ty: ty.clone(),
            default: None,
            private: false,
            boxed: false,
        };
        d.structs.push(Struct {
            name: "tuple",
            fields: generics.iter().enumerate().map(field).collect(),
            generics,
            methods: HashMap::default(),
            consts: HashMap::default(),
            module: usize::MAX,
            tuple: true,
        });
    }
    for i in 0..d.aliases.len() {
        if d.alias_loops(d.aliases[i].module, &d.aliases[i].alias.ty, &mut vec![i]) {
            let name = d.aliases[i].alias.name;
            diags.push(Diag::error(
                format!("el tipo `{}` se define a partir de sí mismo", name.text),
                name.span,
            ));
            d.aliases[i].endless = true;
        }
    }

    // Tipos de cada función, campo, caso y constante.
    let mut code = vec![];
    for (m, module) in modules.iter().enumerate() {
        let links = Arc::new(module.links.iter().map(|(n, s)| (n.clone(), s.file)).collect::<Vec<_>>());
        for f in &module.funcs {
            let sig = match f.external {
                true => external(f, m, &links, diags),
                false => signature(&d, m, f, None, diags),
            };
            d.sigs.push(sig);
            code.push((m, Code::Func(f)));
        }
    }
    let mut next = 0;
    for (m, module) in modules.iter().enumerate() {
        for f in &module.funcs {
            defaults(&mut d, &mut code, m, f, next, diags);
            next += 1;
        }
    }
    for (i, (m, t)) in interfaces.iter().enumerate() {
        let method = |f: &ast::Func| crate::typed::Method {
            name: f.name.text,
            changes: f.this == SelfKind::Change,
            params: f.params.iter().map(|p| (p.name.text, d.ty(*m, &p.ty, &[], diags))).collect(),
            ret: d.ret(*m, &f.ret, &[], diags),
        };
        d.interfaces[i].methods = t.methods.iter().map(method).collect();
    }
    for (i, (m, s)) in structs.iter().enumerate() {
        let gs = d.structs[i].generics.clone();
        let mut fields: Vec<Field> = vec![];
        for f in &s.fields {
            if fields.iter().any(|g| g.name == f.name.text) {
                diags.push(Diag::error(format!("el campo `{}` está repetido", f.name.text), f.name.span));
            }
            let ty = d.ty(*m, &f.ty, &gs, diags);
            let default = f.default.as_ref().map(|e| {
                d.sigs.push(value_sig(f.name.text, *m, gs.clone(), ty.clone()));
                code.push((*m, Code::Default(e)));
                code.len() - 1
            });
            fields.push(Field { name: f.name.text, ty, default, private: f.private, boxed: false });
        }
        for f in s.methods.iter().filter(|f| fields.iter().any(|g| g.name == f.name.text)) {
            diags.push(Diag::error(format!("`{}` ya está definido", f.name.text), f.name.span));
        }
        d.structs[i].fields = fields;
        let owner = Ty::Struct(i, gs.into());
        d.structs[i].methods = methods(&mut d, &mut code, *m, &s.methods, owner, diags);
    }
    for (i, (m, e)) in enums.iter().enumerate() {
        let gs = d.enums[i].generics.clone();
        let mut cases: Vec<Case> = vec![];
        for (name, data) in &e.cases {
            if cases.iter().any(|c| c.0 == name.text) {
                diags.push(Diag::error(format!("el caso `{}` está repetido", name.text), name.span));
            }
            let data = data.iter().map(|p| (p.name.text, d.ty(*m, &p.ty, &gs, diags))).collect();
            cases.push((name.text, data));
        }
        for f in e.methods.iter().filter(|f| cases.iter().any(|c| c.0 == f.name.text)) {
            diags.push(Diag::error(format!("`{}` ya está definido", f.name.text), f.name.span));
        }
        d.enums[i].cases = cases;
        d.enums[i].methods = methods(&mut d, &mut code, *m, &e.methods, Ty::Enum(i, gs.into()), diags);
    }
    for (m, module) in modules.iter().enumerate() {
        for c in &module.consts {
            constant(&mut d, &mut code, m, c, diags);
        }
    }
    for (i, (m, s)) in structs.iter().enumerate() {
        d.structs[i].consts = s
            .consts
            .iter()
            .map(|c| {
                if d.structs[i].methods.contains_key(c.name.text) {
                    diags.push(Diag::error(format!("`{}` ya está definido", c.name.text), c.name.span));
                }
                (c.name.text, constant(&mut d, &mut code, *m, c, diags))
            })
            .collect();
    }
    for (i, (m, e)) in enums.iter().enumerate() {
        d.enums[i].consts =
            e.consts.iter().map(|c| (c.name.text, constant(&mut d, &mut code, *m, c, diags))).collect();
    }

    // Lo que solo se puede revisar cuando todos los tipos están completos.
    // Un valor opcional del mismo tipo se guarda aparte: `next: Node?`.
    for i in 0..structs.len() {
        if d.contains_itself(Item::Struct(i)) {
            for j in 0..d.structs[i].fields.len() {
                let ty = d.structs[i].fields[j].ty.clone();
                if matches!(ty, Ty::Opt(_)) && d.reaches(vec![ty], Item::Struct(i)) {
                    d.structs[i].fields[j].boxed = true;
                }
            }
        }
    }
    for i in 0..enums.len() {
        if d.contains_itself(Item::Enum(i)) {
            let mut boxed = vec![];
            for (c, case) in d.enums[i].cases.iter().enumerate() {
                for (j, (_, ty)) in case.1.iter().enumerate() {
                    if d.reaches(vec![ty.clone()], Item::Enum(i)) {
                        boxed.push((c, j));
                    }
                }
            }
            d.enums[i].boxed = boxed;
        }
    }
    let struct_names = structs.iter().enumerate().map(|(i, s)| (Item::Struct(i), &s.1.name));
    let enum_names = enums.iter().enumerate().map(|(i, e)| (Item::Enum(i), &e.1.name));
    for (item, name) in struct_names.chain(enum_names) {
        if d.contains_itself(item) {
            let n = &name.text;
            let msg = format!("`{n}` se contiene a sí mismo, así que su tamaño sería infinito");
            diags.push(
                Diag::error(msg, name.span)
                    .help(format!("hazlo opcional, `{n}?`, o guárdalo en una lista: `list[{n}]`")),
            );
        }
    }
    if diags.iter().all(|d| d.warning) {
        d.box_large();
    }
    let sig_types = |f: &'a ast::Func| f.params.iter().map(|p| &p.ty).chain(&f.ret.ty);
    let funcs = modules.iter().enumerate().flat_map(|(m, module)| module.funcs.iter().map(move |f| (m, f)));
    for (i, (m, f)) in funcs.enumerate().filter(|(_, (_, f))| !f.external) {
        sig_types(f).for_each(|t| d.check_type(m, t, &d.sigs[i].generics, diags));
    }
    for (i, (m, s)) in structs.iter().enumerate() {
        let def = &d.structs[i];
        s.fields.iter().for_each(|p| d.check_type(*m, &p.ty, &def.generics, diags));
        for f in &s.methods {
            let gs = &d.sigs[def.methods[f.name.text]].generics;
            sig_types(f).for_each(|t| d.check_type(*m, t, gs, diags));
        }
    }
    for (m, t) in &interfaces {
        t.methods.iter().flat_map(sig_types).for_each(|t| d.check_type(*m, t, &[], diags));
    }
    for (i, (m, e)) in enums.iter().enumerate() {
        let data = e.cases.iter().flat_map(|c| &c.1);
        data.for_each(|p| d.check_type(*m, &p.ty, &d.enums[i].generics, diags));
        for f in &e.methods {
            let gs = &d.sigs[d.enums[i].methods[f.name.text]].generics;
            sig_types(f).for_each(|t| d.check_type(*m, t, gs, diags));
        }
    }
    for (m, module) in modules.iter().enumerate() {
        module.consts.iter().filter_map(|c| c.ty.as_ref()).for_each(|t| d.check_type(m, t, &[], diags));
    }

    for (m, module) in modules.iter().enumerate() {
        let blocks = module.molly.iter().map(|f| ("molly", &f.body));
        for (name, body) in blocks.chain(module.tests.iter().map(|t| ("test", &t.body))) {
            d.sigs.push(value_sig(name, m, vec![], Ty::Unit));
            code.push((m, Code::Top(body)));
        }
    }
    (d, code)
}

/// La forma de algo que se calcula sin recibir nada.
fn value_sig(name: &'static str, module: usize, generics: Vec<Ty>, ret: Ty) -> Sig {
    Sig {
        name,
        this: SelfKind::None,
        generics,
        params: vec![],
        defaults: vec![],
        ret,
        external: None,
        private: false,
        module,
    }
}

type Codes<'a> = Vec<(usize, Code<'a>)>;

/// Declara un valor con nombre y entrega su número de constante.
fn constant<'a>(
    d: &mut Decls<'a>,
    code: &mut Codes<'a>,
    m: usize,
    c: &'a ast::Const,
    diags: &mut Vec<Diag>,
) -> usize {
    let ty = OnceLock::new();
    if let Some(t) = &c.ty {
        let _ = ty.set(d.ty(m, t, &[], diags));
    }
    // Si no hay tipo escrito, el resultado se completa al revisarla.
    let ret = ty.get().cloned().unwrap_or(body::HOLE);
    d.sigs.push(value_sig(c.name.text, m, vec![], ret));
    code.push((m, Code::Const(d.consts.len())));
    let func = code.len() - 1;
    d.consts.push(Const { public: c.public, module: m, func, value: &c.value, ty, out: Mutex::new(None) });
    d.consts.len() - 1
}

/// Declara las funciones de un `struct` o `enum`.
fn methods<'a>(
    d: &mut Decls<'a>,
    code: &mut Codes<'a>,
    m: usize,
    funcs: &'a [ast::Func],
    owner: Ty,
    diags: &mut Vec<Diag>,
) -> HashMap<&'static str, usize> {
    let mut out = HashMap::default();
    for f in funcs {
        let i = code.len();
        if out.insert(f.name.text, i).is_some() {
            diags.push(Diag::error(format!("`{}` ya está definido", f.name.text), f.name.span));
        }
        let sig = signature(d, m, f, Some(owner.clone()), diags);
        d.sigs.push(sig);
        code.push((m, Code::Func(f)));
        defaults(d, code, m, f, i, diags);
    }
    out
}

/// Declara los valores que toman los parámetros que se omiten en la función `i`.
fn defaults<'a>(
    d: &mut Decls<'a>,
    code: &mut Codes<'a>,
    m: usize,
    f: &'a ast::Func,
    i: usize,
    diags: &mut Vec<Diag>,
) {
    if f.params.iter().all(|p| p.default.is_none()) {
        return;
    }
    let first = d.sigs[i].params.len() - f.params.len();
    let mut out = vec![None; first];
    for (j, p) in f.params.iter().enumerate() {
        out.push(match &p.default {
            Some(e) => {
                let (gs, ty) = (d.sigs[i].generics.clone(), d.sigs[i].params[first + j].1.clone());
                d.sigs.push(value_sig(p.name.text, m, gs, ty));
                code.push((m, Code::Default(e)));
                Some(code.len() - 1)
            }
            None => {
                if out.last().is_some_and(Option::is_some) {
                    let msg =
                        format!("`{}` necesita un valor inicial, como el parámetro anterior", p.name.text);
                    diags.push(
                        Diag::error(msg, p.name.span)
                            .help("los parámetros que se pueden omitir van al final"),
                    );
                }
                None
            }
        });
    }
    d.sigs[i].defaults = out;
}

fn generics(gs: &[ast::Generic], first: usize, diags: &mut Vec<Diag>) -> Vec<Ty> {
    let mut out = vec![];
    for (i, g) in gs.iter().enumerate() {
        let bound = match g.bound.as_ref().map(|b| b.text) {
            None => Bound::None,
            Some("key") => Bound::Key,
            Some("order") => Bound::Order,
            Some("number") => Bound::Number,
            Some(b) => {
                let msg = format!("no existe la condición `{b}`");
                diags.push(
                    Diag::error(msg, g.bound.unwrap().span)
                        .help("son `key` (sirve como clave), `order` (se puede ordenar) y `number`"),
                );
                Bound::None
            }
        };
        out.push(Ty::Param(first + i, bound, Box::leak(Box::new(g.name.text))));
    }
    out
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
            names.join(", "),
            u.text
        )));
    }
}

/// `owner` es el `struct` o `enum` que la contiene.
fn signature(d: &Decls, m: usize, f: &ast::Func, owner: Option<Ty>, diags: &mut Vec<Diag>) -> Sig {
    let mut all = match &owner {
        Some(Ty::Struct(_, gs) | Ty::Enum(_, gs)) => gs.to_vec(),
        _ => vec![],
    };
    all.extend(generics(&f.generics, all.len(), diags));
    let mut params: Vec<(&'static str, Ty)> =
        owner.into_iter().filter(|_| f.this != SelfKind::None).map(|t| ("self", t)).collect();
    for p in &f.params {
        params.push((p.name.text, d.ty(m, &p.ty, &all, diags)));
    }
    let ret = d.ret(m, &f.ret, &all, diags);
    if f.yields && yielded(&ret).is_none() && !has_bad(&ret) {
        diags.push(
            Diag::error("una función con `yield` entrega sus valores de a uno", f.name.span)
                .help("se escribe `-> fn() -> int?`: cada llamada da el siguiente, o `none` al terminar"),
        );
    }
    if f.yields && f.this == SelfKind::Change {
        diags.push(
            Diag::error("una función con `yield` no puede cambiar el objeto", f.name.span)
                .help("usa `self`: trabaja con su propia copia"),
        );
    }
    let defaults = vec![None; params.len()];
    Sig {
        name: f.name.text,
        this: f.this,
        generics: all,
        params,
        defaults,
        ret,
        external: None,
        private: f.private,
        module: m,
    }
}

/// Lo que entrega cada vez una función que recorre algo: `fn() -> T?`.
fn yielded(t: &Ty) -> Option<Ty> {
    match t {
        Ty::Fn(ps, r) if ps.is_empty() => match &**r {
            Ty::Opt(t) => Some((**t).clone()),
            _ => None,
        },
        _ => None,
    }
}

/// Una función que C puede llamar solo usa valores simples.
fn c_callback(t: &ast::Type) -> Option<Ty> {
    let ast::Type::Fn(ps, r) = t else { return None };
    let simple = |t: &ast::Type| {
        c_type(t).filter(|(c, _)| {
            matches!(c, CType::Int { signed: true, bits: 64 } | CType::F64 | CType::Bool | CType::Pointer)
        })
    };
    let ps: Option<Vec<Ty>> = ps.iter().map(|p| simple(p).map(|t| t.1)).collect();
    let ret = match &r.ty {
        Some(t) => simple(t)?.1,
        None => Ty::Unit,
    };
    Some(Ty::Fn(ps?.into(), Box::new(ret)))
}

fn external(f: &ast::Func, module: usize, links: &Arc<Vec<(String, u32)>>, diags: &mut Vec<Diag>) -> Sig {
    let mut convert = |t: &ast::Type, span: Span, back: bool| {
        // Una lista no se puede recibir: C no dice su largo.
        let lists = [CType::Ints, CType::Floats, CType::Floats32, CType::Bytes];
        let found = c_type(t).filter(|(c, _)| !(back && lists.contains(c)));
        let found = found.or_else(|| c_callback(t).filter(|_| !back).map(|t| (CType::Func, t)));
        found.unwrap_or_else(|| {
            let what = if back { "entregarse desde" } else { "pasarse a" };
            diags.push(Diag::error(format!("este tipo no puede {what} C"), span).help(
                "sirven `int`, `i8` a `i64`, `u8` a `u64`, `float`, `f32`, `bool`, `text`, `pointer`, \
                 y como parámetros `list[int]`, `list[float]`, `list[float32]`, `list[byte]` y funciones \
                 con valores simples",
            ));
            (CType::Bool, Ty::Bad)
        })
    };
    let params: Vec<_> = f.params.iter().map(|p| (p.name.text, convert(&p.ty, p.name.span, false))).collect();
    let ret = f.ret.ty.as_ref().map(|t| convert(t, f.name.span, true));
    let external = External {
        params: params.iter().map(|p| p.1 .0).collect(),
        ret: ret.as_ref().map(|r| r.0),
        links: links.clone(),
        span: f.name.span,
    };
    Sig {
        name: f.name.text,
        this: SelfKind::None,
        generics: vec![],
        defaults: vec![None; params.len()],
        params: params.into_iter().map(|(n, (_, t))| (n, t)).collect(),
        ret: ret.map_or(Ty::Unit, |r| r.1),
        external: Some(Arc::new(external)),
        private: false,
        module,
    }
}

/// Los permisos que hay, y para qué sirve cada uno.
pub fn permissions() -> &'static [(&'static str, &'static str)] {
    PERMISSIONS
}

fn outline(module: &ast::Module, d: &Decls, m: usize) -> Vec<Line> {
    let mut out: Vec<Line> = vec![];
    let mut add =
        |text: String, at: Option<&'static str>, private: bool| out.push(Line { text, at, private });
    for (p, _) in &d.scopes[m].uses {
        add(format!("use {p}"), None, true);
    }
    for i in &module.imports {
        add(format!("import {}", i.name.text), None, true);
    }
    let public = |p: bool| if p { "pub " } else { "" };
    for c in &module.consts {
        if let Some((Item::Const(i), p)) = d.scopes[m].names.get(c.name.text) {
            let ty = d.consts[*i].ty.get().map_or("?".into(), |t| d.show(t));
            add(format!("{}let {}: {ty}", public(*p), c.name.text), Some(c.name.text), !p);
        }
    }
    for s in &module.structs {
        let Some((Item::Struct(i), _)) = d.scopes[m].names.get(s.name.text) else { continue };
        let def = &d.structs[*i];
        add(
            format!("{}struct {}{}", public(s.public), s.name.text, d.brackets(&def.generics)),
            Some(s.name.text),
            !s.public,
        );
        for f in &def.fields {
            add(format!("    {}: {}", f.name, d.show(&f.ty)), Some(f.name), f.private);
        }
        for f in &s.methods {
            let i = def.methods[f.name.text];
            add(format!("    {}", d.signature(i, def.generics.len(), 0)), Some(f.name.text), f.private);
        }
    }
    for e in &module.enums {
        let Some((Item::Enum(i), _)) = d.scopes[m].names.get(e.name.text) else { continue };
        let def = &d.enums[*i];
        add(
            format!("{}enum {}{}", public(e.public), e.name.text, d.brackets(&def.generics)),
            Some(e.name.text),
            !e.public,
        );
        for (name, data) in &def.cases {
            let data: Vec<_> = data.iter().map(|(n, t)| format!("{n}: {}", d.show(t))).collect();
            let data = if data.is_empty() { String::new() } else { format!("({})", data.join(", ")) };
            add(format!("    {name}{data}"), Some(name), false);
        }
        for f in &e.methods {
            let i = def.methods[f.name.text];
            add(format!("    {}", d.signature(i, def.generics.len(), 0)), Some(f.name.text), f.private);
        }
    }
    for t in &module.interfaces {
        let Some((Item::Interface(i), _)) = d.scopes[m].names.get(t.name.text) else { continue };
        add(format!("{}interface {}", public(t.public), t.name.text), Some(t.name.text), !t.public);
        for f in &d.interfaces[*i].methods {
            let own = if f.changes { "var self" } else { "self" };
            let params: String = f.params.iter().map(|(n, t)| format!(", {n}: {}", d.show(t))).collect();
            let ret = if f.ret == Ty::Unit { String::new() } else { format!(" -> {}", d.show(&f.ret)) };
            add(format!("    fn {}({own}{params}){ret}", f.name), Some(f.name), false);
        }
    }
    for a in &module.aliases {
        let Some((Item::Alias(i), _)) = d.scopes[m].names.get(a.name.text) else { continue };
        let gs = &d.aliases[*i].generics;
        let ty = d.show(&d.ty(m, &a.ty, gs, &mut vec![]));
        add(
            format!("{}type {}{} = {ty}", public(a.public), a.name.text, d.brackets(gs)),
            Some(a.name.text),
            !a.public,
        );
    }
    for f in &module.funcs {
        if let Some((Item::Func(i), p)) = d.scopes[m].names.get(f.name.text) {
            add(format!("{}{}", public(*p), d.signature(*i, 0, 0)), Some(f.name.text), !p);
        }
    }
    if module.molly.is_some() {
        add("molly".into(), None, true);
    }
    module.tests.iter().for_each(|t| add(format!("test {:?}", t.name), None, true));
    out
}

// ---- Tipos ----

impl Decls<'_> {
    fn show(&self, t: &Ty) -> String {
        let all = |ts: &[Ty]| ts.iter().map(|t| self.show(t)).collect::<Vec<_>>().join(", ");
        let named = |name: &str, ts: &[Ty]| match ts {
            [] => name.to_string(),
            ts => format!("{name}[{}]", all(ts)),
        };
        match t {
            Ty::Int => "int".into(),
            Ty::Float => "float".into(),
            Ty::Bool => "bool".into(),
            Ty::Float32 => "float32".into(),
            Ty::Byte => "byte".into(),
            Ty::Text => "text".into(),
            Ty::Error => "Error".into(),
            Ty::Pointer => "pointer".into(),
            Ty::List(t) => format!("list[{}]", self.show(t)),
            Ty::Dict(k, v) => format!("dict[{}, {}]", self.show(k), self.show(v)),
            Ty::Opt(t) if matches!(**t, Ty::Fn(..)) => format!("({})?", self.show(t)),
            Ty::Opt(t) => format!("{}?", self.show(t)),
            Ty::Result(t) => format!("{} or Error", self.show(t)),
            Ty::Array(t, n) => format!("array[{}, {n}]", self.show(t)),
            Ty::Boxed(t) => self.show(t),
            Ty::Interface(i) => self.interfaces[*i].name.into(),
            Ty::Struct(i, ts) if self.structs[*i].tuple => format!("({})", all(ts)),
            Ty::Struct(i, ts) => named(self.structs[*i].name, ts),
            Ty::Enum(i, ts) => named(self.enums[*i].name, ts),
            Ty::Fn(ps, r) if **r == Ty::Unit => format!("fn({})", all(ps)),
            Ty::Fn(ps, r) => format!("fn({}) -> {}", all(ps), self.show(r)),
            Ty::Param(_, _, name) => name.to_string(),
            Ty::Unit => "none".into(),
            Ty::Bad => "?".into(),
        }
    }

    /// Una tupla con esos tipos.
    fn tuple(&self, types: Types) -> Ty {
        Ty::Struct(self.tuples + types.len() - 2, types)
    }

    /// Si para saber qué es `t` hace falta alguno de los tipos de `seen`.
    fn alias_loops(&self, m: usize, t: &ast::Type, seen: &mut Vec<usize>) -> bool {
        let mut inside = |t: &ast::Type| self.alias_loops(m, t, seen);
        match t {
            ast::Type::List(t) | ast::Type::Opt(t) | ast::Type::Array(t, _) => inside(t),
            ast::Type::Dict(k, v, _) => inside(k) || inside(v),
            ast::Type::Fn(ps, r) => ps.iter().chain(&r.ty).any(inside),
            ast::Type::Tuple(ts, _) => ts.iter().any(inside),
            ast::Type::Name(module, n, args) => {
                if args.iter().any(inside) {
                    return true;
                }
                let from = match module {
                    None => m,
                    Some(name) => match self.scopes[m].names.get(name.text) {
                        Some((Item::Module(i), _)) => *i,
                        _ => return false,
                    },
                };
                let Some((Item::Alias(i), _)) = self.scopes[from].names.get(n.text) else { return false };
                if seen.contains(i) {
                    return true;
                }
                seen.push(*i);
                let loops = self.alias_loops(self.aliases[*i].module, &self.aliases[*i].alias.ty, seen);
                seen.pop();
                loops
            }
        }
    }

    /// `gs` son los tipos por elegir que se conocen en ese lugar.
    fn ty(&self, m: usize, t: &ast::Type, gs: &[Ty], diags: &mut Vec<Diag>) -> Ty {
        let (module, n, args) = match t {
            ast::Type::List(t) => return list(self.ty(m, t, gs, diags)),
            ast::Type::Dict(k, v, _) => {
                return Ty::Dict(Box::new(self.ty(m, k, gs, diags)), Box::new(self.ty(m, v, gs, diags)));
            }
            ast::Type::Opt(t) => return opt(self.ty(m, t, gs, diags)),
            ast::Type::Array(t, n) => return Ty::Array(Box::new(self.ty(m, t, gs, diags)), *n),
            ast::Type::Tuple(ts, span) => {
                let types: Types = ts.iter().map(|t| self.ty(m, t, gs, diags)).collect();
                if types.len() > TUPLE_FIELDS.len() {
                    diags.push(Diag::error("una tupla lleva hasta 8 valores", *span));
                    return Ty::Bad;
                }
                return self.tuple(types);
            }
            ast::Type::Fn(ps, r) => {
                let ps = ps.iter().map(|p| self.ty(m, p, gs, diags)).collect();
                return Ty::Fn(ps, Box::new(self.ret(m, r, gs, diags)));
            }
            ast::Type::Name(module, n, args) => (module, n, args),
        };
        let args: Types = args.iter().map(|t| self.ty(m, t, gs, diags)).collect();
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
            let simple = match n.text {
                "int" => Some(Ty::Int),
                "float" => Some(Ty::Float),
                "float32" => Some(Ty::Float32),
                "byte" => Some(Ty::Byte),
                "bool" => Some(Ty::Bool),
                "text" => Some(Ty::Text),
                "Error" => Some(Ty::Error),
                "pointer" => Some(Ty::Pointer),
                name => gs.iter().find(|g| matches!(g, Ty::Param(_, _, n) if **n == name)).cloned(),
            };
            if let Some(t) = simple {
                if !args.is_empty() {
                    diags.push(Diag::error(
                        format!("`{}` no lleva otro tipo entre corchetes", n.text),
                        n.span,
                    ));
                }
                return t;
            }
        }
        let found = self.scopes[from].names.get(n.text);
        let (ty, wanted) = match found {
            Some((Item::Struct(i), _)) => (Ty::Struct(*i, args), &self.structs[*i].generics),
            Some((Item::Enum(i), _)) => (Ty::Enum(*i, args), &self.enums[*i].generics),
            Some((Item::Interface(i), _)) => (Ty::Interface(*i), &NO_TYPES),
            Some((Item::Alias(i), _)) if self.aliases[*i].endless => return Ty::Bad,
            Some((Item::Alias(i), _)) => {
                let a = &self.aliases[*i];
                // El tipo queda en `Fn` solo para llevar también los elegidos.
                (
                    Ty::Fn(args, Box::new(self.ty(a.module, &a.alias.ty, &a.generics, &mut vec![]))),
                    &a.generics,
                )
            }
            _ if ask::is_asked(n.text) => {
                ask::found(self.type_hints(from));
                return Ty::Bad;
            }
            _ => {
                let d = Diag::error(format!("no existe el tipo `{}`", n.text), n.span);
                diags.push(match n.text.to_lowercase().as_str() {
                    "str" | "string" | "text" | "texto" => d.help("los textos son de tipo `text`"),
                    "int" | "integer" | "entero" => d.help("los números enteros son de tipo `int`"),
                    "float" | "double" => d.help("los números con decimales son de tipo `float`"),
                    "bool" | "boolean" => d.help("verdadero o falso es de tipo `bool`"),
                    "i8" | "i16" | "i32" | "i64" | "u8" | "u16" | "u32" | "u64" => {
                        d.help("ese tipo solo existe dentro de `extern`; aquí usa `int`")
                    }
                    "f32" => d.help("ese tipo solo existe dentro de `extern`; aquí usa `float`"),
                    _ => d,
                });
                return Ty::Bad;
            }
        };
        if from != m && !found.unwrap().1 {
            diags.push(private(n));
        }
        let args: &[Ty] = match &ty {
            Ty::Struct(_, args) | Ty::Enum(_, args) | Ty::Fn(args, _) => args,
            _ => &[],
        };
        if args.len() != wanted.len() {
            let example: Vec<_> = wanted.iter().map(|g| self.show(g)).collect();
            let msg = format!("`{}` lleva {} entre corchetes", n.text, count(wanted.len(), "tipo"));
            let d = Diag::error(msg, n.span);
            diags.push(match example.as_slice() {
                [] => d.help(format!("escribe solo `{}`", n.text)),
                e => d.help(format!(
                    "se escribe `{}[{}]`, con los tipos que quieras usar",
                    n.text,
                    e.join(", ")
                )),
            });
            return Ty::Bad;
        }
        match ty {
            Ty::Fn(args, of) => of.with(&args),
            ty => ty,
        }
    }

    fn ret(&self, m: usize, r: &ast::Ret, gs: &[Ty], diags: &mut Vec<Diag>) -> Ty {
        let t = r.ty.as_ref().map_or(Ty::Unit, |t| self.ty(m, t, gs, diags));
        if r.fails {
            result(t)
        } else {
            t
        }
    }

    /// Revisa las claves de cada `dict` y las condiciones de cada tipo escrito.
    /// Necesita que los campos de todos los `struct` ya estén definidos. Los
    /// tipos que no se conocen no se informan, porque `ty` ya lo hizo.
    fn check_type(&self, m: usize, t: &ast::Type, gs: &[Ty], diags: &mut Vec<Diag>) {
        match t {
            ast::Type::List(t) | ast::Type::Opt(t) | ast::Type::Array(t, _) => {
                self.check_type(m, t, gs, diags)
            }
            ast::Type::Tuple(ts, _) => ts.iter().for_each(|t| self.check_type(m, t, gs, diags)),
            ast::Type::Dict(k, v, span) => {
                diags.extend(self.unmet(Bound::Key, &self.ty(m, k, gs, &mut vec![]), *span));
                if let ast::Type::Opt(_) = **v {
                    diags.push(optional_value(*span));
                }
                self.check_type(m, k, gs, diags);
                self.check_type(m, v, gs, diags);
            }
            ast::Type::Fn(ps, r) => {
                ps.iter().chain(&r.ty).for_each(|t| self.check_type(m, t, gs, diags));
            }
            ast::Type::Name(_, _, args) if args.is_empty() => {}
            ast::Type::Name(_, n, args) => {
                if let Ty::Struct(_, chosen) | Ty::Enum(_, chosen) = &self.ty(m, t, gs, &mut vec![]) {
                    let ty = self.ty(m, t, gs, &mut vec![]);
                    for (g, c) in self.generics_of(&ty).iter().zip(chosen.iter()) {
                        diags.extend(self.unmet(bound(g), c, n.span));
                    }
                }
                args.iter().for_each(|t| self.check_type(m, t, gs, diags));
            }
        }
    }

    fn generics_of(&self, t: &Ty) -> &[Ty] {
        match t {
            Ty::Struct(i, _) => &self.structs[*i].generics,
            Ty::Enum(i, _) => &self.enums[*i].generics,
            _ => &[],
        }
    }

    /// El error que corresponde si `t` no cumple la condición.
    fn unmet(&self, b: Bound, t: &Ty, span: Span) -> Option<Diag> {
        if t.any(&|t| *t == Ty::Bad) {
            return None;
        }
        let show = self.show(t);
        match b {
            Bound::Key => {
                let part = self.unfit_key(t, &mut HashSet::default())?;
                let d = Diag::error(format!("`{show}` no sirve como clave de un `dict`"), span);
                Some(match part {
                    Ty::Float => d.help(
                        "un `float` se redondea, así que dos claves que parecen iguales pueden no serlo",
                    ),
                    Ty::Param(_, _, n) => d.help(format!("exige que sirva como clave: `[{n}: key]`")),
                    _ => d.help(
                        "sirven `int`, `text`, `bool`, y los `struct`, `enum` y listas hechos con ellos",
                    ),
                })
            }
            Bound::Order if !is_ordered(t) => Some(
                Diag::error(format!("`{show}` no se puede ordenar"), span)
                    .help("se pueden ordenar `int`, `float` y `text`"),
            ),
            Bound::Number if !is_number(t) => {
                Some(Diag::error(format!("`{show}` no es un número"), span).help("sirven `int` y `float`"))
            }
            _ => None,
        }
    }

    /// El primer tipo dentro de `t` que impide usarlo como clave.
    fn unfit_key(&self, t: &Ty, seen: &mut HashSet<Ty>) -> Option<Ty> {
        let parts: Vec<Ty> = match t {
            Ty::Int | Ty::Byte | Ty::Text | Ty::Bool | Ty::Bad | Ty::Param(_, Bound::Key, _) => return None,
            Ty::List(t) | Ty::Opt(t) | Ty::Array(t, _) => vec![(**t).clone()],
            Ty::Struct(..) | Ty::Enum(..) => self.parts(t),
            _ => return Some(t.clone()),
        };
        // Un tipo que crece sin fin no se puede usar de todos modos.
        if t.depth() > MAX_TYPE_DEPTH || !seen.insert(t.clone()) {
            return None;
        }
        parts.iter().find_map(|p| self.unfit_key(p, seen))
    }

    /// Los tipos que guarda un `struct` o `enum`, ya completos.
    fn parts(&self, t: &Ty) -> Vec<Ty> {
        match t {
            Ty::Struct(i, args) => self.structs[*i].fields.iter().map(|f| f.ty.with(args)).collect(),
            Ty::Enum(i, args) => {
                self.enums[*i].cases.iter().flat_map(|c| &c.1).map(|p| p.1.with(args)).collect()
            }
            _ => vec![],
        }
    }

    /// Como `parts`, sin lo que se guarda aparte.
    fn inside(&self, t: &Ty) -> Vec<Ty> {
        match t {
            Ty::Struct(i, args) => {
                self.structs[*i].fields.iter().filter(|f| !f.boxed).map(|f| f.ty.with(args)).collect()
            }
            Ty::Enum(i, args) if !self.enums[*i].boxed.is_empty() => {
                let e = &self.enums[*i];
                let mut out = vec![];
                for (c, case) in e.cases.iter().enumerate() {
                    let kept = case.1.iter().enumerate().filter(|(j, _)| !e.boxed.contains(&(c, *j)));
                    out.extend(kept.map(|(_, p)| p.1.with(args)));
                }
                out
            }
            t => self.parts(t),
        }
    }

    /// Un `enum` ocupa lo que su caso más grande. Los datos que pasan de `LARGE`
    /// palabras se guardan aparte, para que los demás casos no paguen por ellos.
    fn box_large(&mut self) {
        for i in 0..self.enums.len() {
            let mut boxed = self.enums[i].boxed.clone();
            for (c, case) in self.enums[i].cases.iter().enumerate() {
                for (j, (_, ty)) in case.1.iter().enumerate() {
                    if !boxed.contains(&(c, j)) && self.words(ty, 0) > LARGE && !self.is_plain(ty, 0) {
                        boxed.push((c, j));
                    }
                }
            }
            self.enums[i].boxed = boxed;
        }
    }

    /// Cuántas palabras de memoria ocupa un valor.
    fn words(&self, t: &Ty, depth: usize) -> usize {
        if depth > MAX_TYPE_DEPTH {
            return 1;
        }
        let of = |t: &Ty| self.words(t, depth + 1);
        match t {
            Ty::Opt(t) | Ty::Result(t) => 1 + of(t),
            Ty::Array(t, n) => of(t) * n,
            Ty::Struct(i, ts) => {
                let fields = self.structs[*i].fields.iter();
                fields.map(|f| if f.boxed { 1 } else { of(&f.ty.with(ts)) }).sum()
            }
            Ty::Enum(i, ts) => {
                let e = &self.enums[*i];
                let data = |c: usize, j: usize, t: &Ty| match e.boxed.contains(&(c, j)) {
                    true => 1,
                    false => {
                        Some(of(&t.with(ts))).filter(|n| *n <= LARGE || self.is_plain(t, 0)).unwrap_or(1)
                    }
                };
                let size = |(c, case): (usize, &Case)| {
                    case.1.iter().enumerate().map(|(j, d)| data(c, j, &d.1)).sum::<usize>()
                };
                1 + e.cases.iter().enumerate().map(size).max().unwrap_or(0)
            }
            _ => 1,
        }
    }

    /// Si copiarlo es solo copiar sus bytes.
    fn is_plain(&self, t: &Ty, depth: usize) -> bool {
        match t {
            Ty::Int | Ty::Float | Ty::Bool | Ty::Unit | Ty::Pointer | Ty::Float32 | Ty::Byte => true,
            Ty::Param(..) => true,
            Ty::Opt(t) | Ty::Array(t, _) => self.is_plain(t, depth + 1),
            Ty::Struct(..) | Ty::Enum(..) if depth <= MAX_TYPE_DEPTH => {
                self.parts(t).iter().all(|t| self.is_plain(t, depth + 1))
            }
            _ => false,
        }
    }

    /// Si guarda dentro otro valor de su mismo tipo. Las listas no cuentan,
    /// porque su contenido vive aparte.
    fn contains_itself(&self, item: Item) -> bool {
        let start = match item {
            Item::Struct(i) => Ty::Struct(i, self.structs[i].generics.clone().into()),
            Item::Enum(i) => Ty::Enum(i, self.enums[i].generics.clone().into()),
            _ => return false,
        };
        self.reaches(self.inside(&start), item)
    }

    /// Si alguno de esos tipos es `item` o lo guarda dentro.
    fn reaches(&self, mut pending: Vec<Ty>, item: Item) -> bool {
        let same = |t: &Ty| match (t, item) {
            (Ty::Struct(a, _), Item::Struct(b)) | (Ty::Enum(a, _), Item::Enum(b)) => *a == b,
            _ => false,
        };
        let mut seen: HashSet<Ty> = HashSet::default();
        while let Some(t) = pending.pop() {
            if same(&t) {
                return true;
            }
            if let Ty::Opt(t) | Ty::Array(t, _) = t {
                pending.push(*t);
            } else if t.depth() <= MAX_TYPE_DEPTH && seen.insert(t.clone()) {
                pending.extend(self.inside(&t));
            }
        }
        false
    }
}

static NO_TYPES: Vec<Ty> = Vec::new();

/// Cuántas palabras puede ocupar un dato dentro de un `enum`.
const LARGE: usize = 8;

/// Más allá de esto, un tipo que se usa a sí mismo crecería sin fin.
pub const MAX_TYPE_DEPTH: usize = 24;

fn bound(g: &Ty) -> Bound {
    if let Ty::Param(_, b, _) = g {
        *b
    } else {
        Bound::None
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
    t.any(&|t| *t == Ty::Bad)
}

fn count(n: usize, what: &str) -> String {
    match (n, what) {
        (1, w) => format!("1 {w}"),
        (n, "valor") => format!("{n} valores"),
        (n, w) => format!("{n} {w}s"),
    }
}
