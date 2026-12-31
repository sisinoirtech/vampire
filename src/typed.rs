//! El programa ya revisado: cada expresión tiene su tipo y cada nombre apunta a
//! algo concreto.

use crate::arena::HashMap;
use crate::ast::BinOp;
use crate::diag::Span;
use std::sync::Arc;

#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
pub enum Ty {
    Int,
    Float,
    /// Con la mitad de los dígitos de `Float`.
    Float32,
    /// De 0 a 255.
    Byte,
    Bool,
    Text,
    /// Un error con su mensaje.
    Error,
    /// Una dirección de memoria que entregó C.
    Pointer,
    List(Box<Ty>),
    /// Una cantidad fija de valores, guardados en el lugar.
    Array(Box<Ty>, usize),
    Dict(Box<Ty>, Box<Ty>),
    /// Un valor de cualquier tipo que tenga las funciones de esa `interface`.
    Interface(usize),
    /// Un valor guardado aparte, para que un tipo pueda contenerse a sí mismo.
    /// Solo lo usa el generador de código.
    Boxed(Box<Ty>),
    /// `T?`
    Opt(Box<Ty>),
    /// `T or Error`
    Result(Box<Ty>),
    /// Su número y los tipos con que se completa.
    Struct(usize, Types),
    Enum(usize, Types),
    Fn(Types, Box<Ty>),
    /// Un tipo por elegir. Su número cuenta primero los del `struct` y luego
    /// los de la función.
    Param(usize, Bound, &'static &'static str),
    /// Ningún valor.
    #[default]
    Unit,
    /// Algo que ya se informó como error; no genera más mensajes.
    Bad,
}

/// Una lista de tipos que casi siempre está vacía: ocupa un solo puntero, para
/// que `Ty`, que aparece en cada expresión, sea chico.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
pub struct Types(#[allow(clippy::box_collection)] Option<Box<Vec<Ty>>>);

impl std::ops::Deref for Types {
    type Target = [Ty];

    fn deref(&self) -> &[Ty] {
        self.0.as_ref().map_or(&[], |v| v)
    }
}

impl From<Vec<Ty>> for Types {
    fn from(v: Vec<Ty>) -> Types {
        Types(if v.is_empty() { None } else { Some(Box::new(v)) })
    }
}

impl FromIterator<Ty> for Types {
    fn from_iter<I: IntoIterator<Item = Ty>>(i: I) -> Types {
        i.into_iter().collect::<Vec<_>>().into()
    }
}

/// Lo que se puede hacer con un tipo por elegir, además de copiarlo, mostrarlo
/// y compararlo con `==`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Bound {
    None,
    /// Usarlo como clave de un diccionario.
    Key,
    /// Compararlo con `<`.
    Order,
    /// Calcular con él.
    Number,
}

impl Ty {
    /// Cambia cada tipo directo que contiene.
    fn map(&self, f: &mut impl FnMut(&Ty) -> Ty) -> Ty {
        let mut all = |ts: &[Ty]| ts.iter().map(&mut *f).collect::<Types>();
        match self {
            Ty::Struct(i, ts) => Ty::Struct(*i, all(ts)),
            Ty::Enum(i, ts) => Ty::Enum(*i, all(ts)),
            Ty::Fn(ps, r) => Ty::Fn(all(ps), Box::new(f(r))),
            Ty::List(t) => Ty::List(Box::new(f(t))),
            Ty::Array(t, n) => Ty::Array(Box::new(f(t)), *n),
            Ty::Boxed(t) => Ty::Boxed(Box::new(f(t))),
            Ty::Dict(k, v) => Ty::Dict(Box::new(f(k)), Box::new(f(v))),
            Ty::Opt(t) => Ty::Opt(Box::new(f(t))),
            Ty::Result(t) => Ty::Result(Box::new(f(t))),
            _ => self.clone(),
        }
    }

    /// Reemplaza los tipos por elegir por los elegidos.
    pub fn with(&self, args: &[Ty]) -> Ty {
        match self {
            _ if args.is_empty() => self.clone(),
            Ty::Param(i, ..) => args.get(*i).unwrap_or(self).clone(),
            _ => self.map(&mut |t| t.with(args)),
        }
    }

    pub fn any(&self, f: &impl Fn(&Ty) -> bool) -> bool {
        f(self)
            || match self {
                Ty::Struct(_, ts) | Ty::Enum(_, ts) => ts.iter().any(|t| t.any(f)),
                Ty::Fn(ps, r) => ps.iter().any(|t| t.any(f)) || r.any(f),
                Ty::Dict(k, v) => k.any(f) || v.any(f),
                Ty::List(t) | Ty::Array(t, _) | Ty::Boxed(t) | Ty::Opt(t) | Ty::Result(t) => t.any(f),
                _ => false,
            }
    }

    /// Cuántos tipos hay unos dentro de otros.
    pub fn depth(&self) -> usize {
        let max = |ts: &[Ty]| ts.iter().map(Ty::depth).max().unwrap_or(0);
        1 + match self {
            Ty::Struct(_, ts) | Ty::Enum(_, ts) => max(ts),
            Ty::Fn(ps, r) => max(ps).max(r.depth()),
            Ty::Dict(k, v) => k.depth().max(v.depth()),
            Ty::List(t) | Ty::Array(t, _) | Ty::Boxed(t) | Ty::Opt(t) | Ty::Result(t) => t.depth(),
            _ => 0,
        }
    }
}

pub struct Program {
    /// Algún archivo declara un permiso.
    pub has_permissions: bool,
    pub structs: Vec<Struct>,
    pub enums: Vec<Enum>,
    pub interfaces: Vec<Interface>,
    /// El archivo donde está cada módulo: dos `module` pueden compartirlo.
    pub files: Vec<usize>,
    pub funcs: Vec<Arc<Func>>,
    /// Función que calcula cada constante.
    pub consts: Vec<usize>,
    /// Posición en `funcs` del bloque `molly` del archivo principal.
    pub molly: Option<usize>,
    /// Pruebas del archivo principal y su posición en `funcs`.
    pub tests: Vec<(String, usize)>,
}

pub struct Struct {
    pub name: &'static str,
    pub generics: Vec<Ty>,
    pub fields: Vec<Field>,
    pub methods: HashMap<&'static str, usize>,
    /// Sus valores fijos, por su número de constante.
    pub consts: HashMap<&'static str, usize>,
    pub module: usize,
    /// Es una tupla: sus campos no se muestran con nombre.
    pub tuple: bool,
}

pub struct Interface {
    pub name: &'static str,
    pub methods: Vec<Method>,
}

/// Una función que pide una `interface`. `self` no está entre sus parámetros.
pub struct Method {
    pub name: &'static str,
    pub changes: bool,
    pub params: Vec<(&'static str, Ty)>,
    pub ret: Ty,
}

pub struct Field {
    pub name: &'static str,
    pub ty: Ty,
    /// Función que calcula el valor inicial.
    pub default: Option<usize>,
    pub private: bool,
    /// Se guarda aparte, porque dentro lleva otro valor del mismo tipo.
    pub boxed: bool,
}

pub struct Enum {
    pub name: &'static str,
    pub generics: Vec<Ty>,
    pub cases: Vec<Case>,
    /// Los datos que se guardan aparte: número de caso y de dato.
    pub boxed: Vec<(usize, usize)>,
    pub methods: HashMap<&'static str, usize>,
    pub consts: HashMap<&'static str, usize>,
}

/// Un caso y sus datos, con nombre y tipo.
pub type Case = (&'static str, Vec<(&'static str, Ty)>);

#[derive(Clone, Default)]
pub struct Func {
    pub name: &'static str,
    /// El archivo donde está escrita.
    pub module: usize,
    /// Las primeras `params` variables son los parámetros, incluido `self`.
    pub params: usize,
    /// El primer parámetro es `var self`: se recibe por referencia.
    pub changes_self: bool,
    pub locals: Vec<(&'static str, Ty)>,
    /// En una función guardada como valor, las variables de afuera que copia:
    /// su número afuera y su número adentro.
    pub captures: Vec<(usize, usize)>,
    pub ret: Ty,
    pub body: Vec<Stmt>,
    /// Está escrita en C.
    pub external: Option<Arc<External>>,
    /// Usa `yield`, y esto es lo que entrega cada vez.
    pub yields: Option<Ty>,
}

/// Cómo se llama en C una función declarada en `extern`.
pub struct External {
    pub params: Vec<CType>,
    /// `None` si no entrega nada.
    pub ret: Option<CType>,
    /// Bibliotecas y archivos `.c` que necesita, y el archivo que los nombra.
    pub links: Arc<Vec<(String, u32)>>,
    pub span: Span,
}

/// Tipos que se pueden pasar a C.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CType {
    /// Entero con signo o sin él, y sus bits.
    Int {
        signed: bool,
        bits: u8,
    },
    F32,
    F64,
    Bool,
    Text,
    /// `text?`: un puntero que puede ser nulo.
    OptText,
    Pointer,
    OptPointer,
    /// Listas: C recibe un puntero a los datos y el largo.
    Ints,
    Floats,
    Floats32,
    Bytes,
    /// Una función: C recibe dónde está y un puntero que debe devolverle.
    Func,
}

#[derive(Clone)]
pub enum Stmt {
    Let(usize, Expr),
    /// Le da su primer valor a una variable de `Kind::Block`.
    Set(usize, Expr),
    Assign {
        place: Place,
        op: Option<BinOp>,
        value: Expr,
        span: Span,
    },
    /// `a += b` cuando `a` es un `struct` que define la operación.
    AssignCall {
        place: Place,
        func: usize,
        types: Vec<Ty>,
        value: Expr,
    },
    If {
        cond: Cond,
        then: Vec<Stmt>,
        other: Vec<Stmt>,
    },
    While {
        cond: Cond,
        body: Vec<Stmt>,
    },
    Range {
        var: usize,
        from: Expr,
        to: Expr,
        step: Option<Box<Expr>>,
        inclusive: bool,
        body: Vec<Stmt>,
        span: Span,
    },
    /// Recorre una lista, un `array` o una función que entrega valores de a uno.
    Each {
        /// La variable que lleva la cuenta, si hay.
        index: Option<usize>,
        var: usize,
        list: Expr,
        body: Vec<Stmt>,
    },
    /// Recorre un diccionario.
    Pairs {
        key: usize,
        value: usize,
        dict: Expr,
        body: Vec<Stmt>,
    },
    Block(Vec<Stmt>),
    Match {
        value: Expr,
        arms: Vec<Arm>,
        other: Vec<Stmt>,
    },
    Return(Option<Expr>),
    /// Cuántos ciclos más afuera está el que termina.
    Break(usize),
    Continue(usize),
    Defer(Vec<Stmt>),
    Yield(Expr),
    Assert(Expr, Span),
    Expr(Expr),
}

#[derive(Clone)]
pub struct Arm {
    pub patterns: Vec<Pattern>,
    pub guard: Option<Expr>,
    pub body: Vec<Stmt>,
}

#[derive(Clone)]
pub enum Cond {
    Bool(Expr),
    /// Entra si hay valor, y lo guarda en la variable.
    Let(usize, Expr),
}

#[derive(Clone)]
pub enum Pattern {
    Case(usize, Vec<usize>),
    Int(i64),
    Range(i64, i64),
    Text(String),
    Bool(bool),
}

#[derive(Clone)]
pub enum Step {
    Field(usize),
    Index(Expr, Span),
    /// El valor de una clave de un diccionario.
    Key(Expr, Span),
}

/// Una variable, o una parte de ella, que se puede cambiar.
#[derive(Clone)]
pub struct Place {
    pub local: usize,
    pub steps: Vec<Step>,
    pub ty: Ty,
}

#[derive(Clone)]
pub struct Expr {
    pub kind: Kind,
    pub ty: Ty,
    pub span: Span,
}

#[derive(Clone)]
pub enum Kind {
    Int(i64),
    Float(f64),
    Bool(bool),
    None,
    Text(String),
    Interp(Vec<Expr>),
    Local(usize),
    Const(usize),
    List(Vec<Expr>),
    /// `[valor; cantidad]`, en una lista o un `array`.
    Repeat(Box<Expr>, Box<Expr>),
    /// Instrucciones que dejan su valor en una variable, si entregan uno.
    Block(Vec<Stmt>, Option<usize>),
    /// Un valor usado como `interface`.
    Object(Box<Expr>),
    /// `Tipo.from(objeto)`: el valor que hay adentro, si es de ese tipo.
    Unwrap(Box<Expr>),
    /// Un error con un valor propio, y el texto que lo explica.
    ErrorWith(Box<Expr>, Box<Expr>),
    /// Función de una `interface`: su número, el objeto y los argumentos.
    CallObject(usize, Vec<Expr>),
    CallObjectChange(usize, Box<Place>, Vec<Expr>),
    Dict(Vec<(Expr, Expr)>),
    /// Función, tipos elegidos y argumentos.
    Call(usize, Vec<Ty>, Vec<Expr>),
    /// Llamada a una función con `var self`.
    CallChange(usize, Vec<Ty>, Box<Place>, Vec<Expr>),
    CallValue(Box<Expr>, Vec<Expr>),
    /// Una función con nombre usada como valor.
    Func(usize, Vec<Ty>),
    Closure(Arc<Func>),
    New(Vec<(usize, Expr)>),
    Case(usize, Vec<Expr>),
    /// Función incluida en el lenguaje. En los métodos, el objeto va primero.
    Builtin(&'static str, Vec<Expr>),
    /// Método incluido que cambia su lista o diccionario.
    Change(&'static str, Box<Place>, Vec<Expr>),
    Field(Box<Expr>, usize),
    Index(Box<Expr>, Box<Expr>),
    Neg(Box<Expr>),
    Not(Box<Expr>),
    Flip(Box<Expr>),
    /// `T` usado donde se espera `T?`.
    Some(Box<Expr>),
    /// `T` usado donde se espera `T or Error`.
    Ok(Box<Expr>),
    /// Un `Error` usado donde se espera `T or Error`.
    Fail(Box<Expr>),
    Try(Box<Expr>),
    Binary(BinOp, Box<Expr>, Box<Expr>),
}

// ---- Copias con los tipos ya elegidos ----

impl Func {
    /// La misma función con `args` en lugar de sus tipos por elegir.
    pub fn with(&self, args: &[Ty]) -> Func {
        let mut f = self.clone();
        f.ret = f.ret.with(args);
        f.yields = f.yields.map(|t| t.with(args));
        f.locals.iter_mut().for_each(|l| l.1 = l.1.with(args));
        block(&mut f.body, args);
        f
    }
}

fn block(b: &mut [Stmt], args: &[Ty]) {
    for s in b {
        match s {
            Stmt::Let(_, e) | Stmt::Set(_, e) | Stmt::Assert(e, _) | Stmt::Expr(e) | Stmt::Yield(e) => {
                e.choose(args)
            }
            Stmt::Assign { place, value, .. } => {
                place.choose(args);
                value.choose(args);
            }
            Stmt::AssignCall { place, types, value, .. } => {
                place.choose(args);
                types.iter_mut().for_each(|t| *t = t.with(args));
                value.choose(args);
            }
            Stmt::If { cond, then, other } => {
                cond.choose(args);
                block(then, args);
                block(other, args);
            }
            Stmt::While { cond, body } => {
                cond.choose(args);
                block(body, args);
            }
            Stmt::Range { from, to, step, body, .. } => {
                from.choose(args);
                to.choose(args);
                step.iter_mut().for_each(|e| e.choose(args));
                block(body, args);
            }
            Stmt::Each { list: e, body, .. } | Stmt::Pairs { dict: e, body, .. } => {
                e.choose(args);
                block(body, args);
            }
            Stmt::Match { value, arms, other } => {
                value.choose(args);
                for a in arms {
                    a.guard.iter_mut().for_each(|e| e.choose(args));
                    block(&mut a.body, args);
                }
                block(other, args);
            }
            Stmt::Block(b) | Stmt::Defer(b) => block(b, args),
            Stmt::Return(e) => e.iter_mut().for_each(|e| e.choose(args)),
            Stmt::Break(_) | Stmt::Continue(_) => {}
        }
    }
}

impl Cond {
    fn choose(&mut self, args: &[Ty]) {
        let (Cond::Bool(e) | Cond::Let(_, e)) = self;
        e.choose(args);
    }
}

impl Place {
    fn choose(&mut self, args: &[Ty]) {
        self.ty = self.ty.with(args);
        for s in &mut self.steps {
            if let Step::Index(e, _) | Step::Key(e, _) = s {
                e.choose(args);
            }
        }
    }
}

impl Expr {
    fn choose(&mut self, args: &[Ty]) {
        self.ty = self.ty.with(args);
        let types = |ts: &mut Vec<Ty>| ts.iter_mut().for_each(|t| *t = t.with(args));
        let all = |es: &mut Vec<Expr>| es.iter_mut().for_each(|e| e.choose(args));
        match &mut self.kind {
            Kind::Int(_) | Kind::Float(_) | Kind::Bool(_) | Kind::None | Kind::Text(_) => {}
            Kind::Local(_) | Kind::Const(_) => {}
            Kind::Interp(es) | Kind::List(es) | Kind::Case(_, es) | Kind::Builtin(_, es) => all(es),
            Kind::CallObject(_, es) => all(es),
            Kind::Block(b, _) => block(b, args),
            Kind::CallObjectChange(_, p, es) => {
                p.choose(args);
                all(es);
            }
            Kind::Dict(pairs) => pairs.iter_mut().for_each(|(k, v)| {
                k.choose(args);
                v.choose(args);
            }),
            Kind::Call(_, ts, es) => {
                types(ts);
                all(es);
            }
            Kind::CallChange(_, ts, p, es) => {
                types(ts);
                p.choose(args);
                all(es);
            }
            Kind::CallValue(f, es) => {
                f.choose(args);
                all(es);
            }
            Kind::Func(_, ts) => types(ts),
            Kind::Closure(f) => *f = Arc::new(f.with(args)),
            Kind::New(fields) => fields.iter_mut().for_each(|f| f.1.choose(args)),
            Kind::Change(_, p, es) => {
                p.choose(args);
                all(es);
            }
            Kind::Index(a, b) | Kind::Binary(_, a, b) | Kind::Repeat(a, b) | Kind::ErrorWith(a, b) => {
                a.choose(args);
                b.choose(args);
            }
            Kind::Field(e, _) | Kind::Neg(e) | Kind::Not(e) | Kind::Some(e) | Kind::Ok(e) => e.choose(args),
            Kind::Fail(e) | Kind::Try(e) | Kind::Flip(e) | Kind::Object(e) | Kind::Unwrap(e) => {
                e.choose(args)
            }
        }
    }
}
