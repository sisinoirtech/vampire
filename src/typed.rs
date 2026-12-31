//! El programa ya revisado: cada expresión tiene su tipo y cada nombre apunta a
//! algo concreto.

use crate::arena::HashMap;
use crate::ast::BinOp;
use crate::diag::Span;

#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Ty {
    Int,
    Float,
    Bool,
    Text,
    /// Un error con su mensaje.
    Error,
    List(Box<Ty>),
    Dict(Box<Ty>, Box<Ty>),
    /// `T?`
    Opt(Box<Ty>),
    /// `T or Error`
    Result(Box<Ty>),
    Struct(usize),
    Enum(usize),
    /// Ningún valor.
    Unit,
    /// Algo que ya se informó como error; no genera más mensajes.
    Bad,
}

pub struct Program {
    /// Algún archivo declara un permiso.
    pub has_permissions: bool,
    pub structs: Vec<Struct>,
    pub enums: Vec<Enum>,
    pub funcs: Vec<Func>,
    /// Posición en `funcs` del bloque `molly` del archivo principal.
    pub molly: Option<usize>,
    /// Pruebas del archivo principal y su posición en `funcs`.
    pub tests: Vec<(String, usize)>,
}

pub struct Struct {
    pub name: &'static str,
    pub fields: Vec<Field>,
    pub methods: HashMap<&'static str, usize>,
}

pub struct Field {
    pub name: &'static str,
    pub ty: Ty,
    /// Función que calcula el valor inicial.
    pub default: Option<usize>,
}

pub struct Enum {
    pub name: &'static str,
    pub cases: Vec<(&'static str, Vec<(&'static str, Ty)>)>,
}

pub struct Func {
    pub name: &'static str,
    /// Las primeras `params` variables son los parámetros, incluido `self`.
    pub params: usize,
    /// El primer parámetro es `var self`: se recibe por referencia.
    pub changes_self: bool,
    pub locals: Vec<(&'static str, Ty)>,
    pub ret: Ty,
    pub body: Vec<Stmt>,
}

pub enum Stmt {
    Let(usize, Expr),
    Assign {
        place: Place,
        op: Option<BinOp>,
        value: Expr,
        span: Span,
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
        body: Vec<Stmt>,
    },
    Each {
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
    Match {
        value: Expr,
        arms: Vec<(Pattern, Vec<Stmt>)>,
        other: Vec<Stmt>,
    },
    Return(Option<Expr>),
    Break,
    Continue,
    Assert(Expr, Span),
    Expr(Expr),
}

pub enum Cond {
    Bool(Expr),
    /// Entra si hay valor, y lo guarda en la variable.
    Let(usize, Expr),
}

pub enum Pattern {
    Case(usize, Vec<usize>),
    Int(i64),
    Text(String),
    Bool(bool),
}

pub enum Step {
    Field(usize),
    Index(Expr, Span),
    /// El valor de una clave de un diccionario.
    Key(Expr, Span),
}

/// Una variable, o una parte de ella, que se puede cambiar.
pub struct Place {
    pub local: usize,
    pub steps: Vec<Step>,
    pub ty: Ty,
}

pub struct Expr {
    pub kind: Kind,
    pub ty: Ty,
    pub span: Span,
}

pub enum Kind {
    Int(i64),
    Float(f64),
    Bool(bool),
    None,
    Text(String),
    Interp(Vec<Expr>),
    Local(usize),
    List(Vec<Expr>),
    Dict(Vec<(Expr, Expr)>),
    Call(usize, Vec<Expr>),
    /// Llamada a una función con `var self`.
    CallChange(usize, Box<Place>, Vec<Expr>),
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
    /// `T` usado donde se espera `T?`.
    Some(Box<Expr>),
    /// `T` usado donde se espera `T or Error`.
    Ok(Box<Expr>),
    /// Un `Error` usado donde se espera `T or Error`.
    Fail(Box<Expr>),
    Try(Box<Expr>),
    Binary(BinOp, Box<Expr>, Box<Expr>),
}
