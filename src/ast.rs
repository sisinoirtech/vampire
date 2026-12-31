//! El programa tal como está escrito, antes de revisar los tipos.

use crate::diag::Span;

/// Un archivo.
#[derive(Default)]
pub struct Module {
    pub uses: Vec<Name>,
    pub imports: Vec<Import>,
    pub consts: Vec<Const>,
    /// Bibliotecas y archivos de C de los bloques `extern`.
    pub links: Vec<(String, Span)>,
    pub structs: Vec<Struct>,
    pub enums: Vec<Enum>,
    pub funcs: Vec<Func>,
    pub molly: Option<Func>,
    pub tests: Vec<Test>,
    /// Usa alguna función de listas o de textos escrita en Vampire; ver
    /// `lib/lists.vamp` y `lib/texts.vamp`.
    pub needs: [bool; 2],
    /// Viene con Vampire, así que puede usar funciones `native_...`.
    pub bundled: bool,
}

/// Un valor con nombre fuera de las funciones.
pub struct Const {
    pub public: bool,
    pub name: Name,
    pub ty: Option<Type>,
    pub value: Expr,
}

/// Un tipo por elegir: `T` en `fn primero[T](...)`.
#[derive(Clone, Copy)]
pub struct Generic {
    pub name: Name,
    /// Lo que se le exige: `key`, `order` o `number`.
    pub bound: Option<Name>,
}

#[derive(Clone, Copy, Debug)]
pub struct Name {
    pub text: &'static str,
    pub span: Span,
}

pub struct Import {
    pub name: Name,
    /// Posición del archivo importado; la completa el cargador.
    pub module: usize,
}

pub struct Param {
    pub name: Name,
    pub ty: Type,
    pub default: Option<Expr>,
}

pub struct Struct {
    pub public: bool,
    pub name: Name,
    pub generics: Vec<Generic>,
    pub fields: Vec<Param>,
    pub methods: Vec<Func>,
}

pub struct Enum {
    pub public: bool,
    pub name: Name,
    pub generics: Vec<Generic>,
    pub cases: Vec<(Name, Vec<Param>)>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SelfKind {
    None,
    /// `self`: solo lee.
    Read,
    /// `var self`: puede cambiar el objeto.
    Change,
}

pub struct Func {
    pub public: bool,
    /// Declarada en un bloque `extern`: está escrita en C y no tiene cuerpo.
    pub external: bool,
    pub name: Name,
    pub generics: Vec<Generic>,
    pub this: SelfKind,
    pub params: Vec<Param>,
    pub ret: Ret,
    pub body: Block,
}

pub struct Ret {
    pub ty: Option<Type>,
    /// Termina en `or Error`.
    pub fails: bool,
}

pub struct Test {
    pub name: String,
    pub body: Block,
}

pub enum Type {
    /// Archivo, nombre y tipos entre corchetes: `grid.Grid[int]`.
    Name(Option<Name>, Name, Vec<Type>),
    Fn(Vec<Type>, Box<Ret>),
    List(Box<Type>),
    Dict(Box<Type>, Box<Type>, Span),
    Opt(Box<Type>),
}

pub type Block = Vec<Stmt>;

pub struct Stmt {
    pub kind: StmtKind,
    pub span: Span,
}

pub enum StmtKind {
    Let {
        name: Name,
        mutable: bool,
        ty: Option<Type>,
        value: Expr,
    },
    Assign {
        target: Expr,
        op: Option<BinOp>,
        value: Expr,
    },
    If {
        cond: Cond,
        then: Block,
        other: Option<Block>,
    },
    While {
        cond: Cond,
        body: Block,
    },
    /// `second` recibe el valor al recorrer un diccionario.
    For {
        name: Name,
        second: Option<Name>,
        iter: Iter,
        body: Block,
    },
    Unsafe(Block),
    Match {
        value: Expr,
        arms: Vec<Arm>,
        other: Option<(Span, Block)>,
    },
    Return(Option<Expr>),
    Break,
    Continue,
    Assert(Expr),
    Expr(Expr),
}

pub enum Cond {
    Expr(Expr),
    /// `let nombre = valor_opcional`
    Let(Name, Expr),
}

pub enum Iter {
    Range(Expr, Expr),
    Each(Expr),
}

pub struct Arm {
    pub pattern: Pattern,
    pub span: Span,
    pub body: Block,
}

pub enum Pattern {
    /// Un caso de `enum` y los nombres que reciben sus datos.
    Case(Name, Vec<Name>),
    Int(i64),
    Text(String),
    Bool(bool),
}

pub struct Expr {
    pub kind: ExprKind,
    pub span: Span,
}

pub struct Arg {
    pub name: Option<Name>,
    pub value: Expr,
}

pub enum ClosureBody {
    Expr(Box<Expr>),
    Block(Block),
}

pub enum StrPart {
    Lit(String),
    Code(Expr),
}

pub enum ExprKind {
    Int(i64),
    Float(f64),
    Bool(bool),
    None,
    Str(Vec<StrPart>),
    Var(&'static str),
    List(Vec<Expr>),
    Dict(Vec<(Expr, Expr)>),
    Call(Name, Vec<Arg>),
    /// Llamada a una función guardada en un valor.
    CallValue(Box<Expr>, Vec<Arg>),
    /// `(a, b) => a + b`
    Closure(Vec<(Name, Option<Type>)>, ClosureBody),
    Method(Box<Expr>, Name, Vec<Arg>),
    Field(Box<Expr>, Name),
    Index(Box<Expr>, Box<Expr>),
    Neg(Box<Expr>),
    Not(Box<Expr>),
    Try(Box<Expr>),
    Binary(BinOp, Box<Expr>, Box<Expr>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BinOp {
    Add,
    Sub,
    Mul,
    Div,
    Rem,
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
    And,
    Or,
    /// `opcional ?? alternativa`
    Default,
}

impl BinOp {
    pub fn symbol(self) -> &'static str {
        match self {
            BinOp::Add => "+",
            BinOp::Sub => "-",
            BinOp::Mul => "*",
            BinOp::Div => "/",
            BinOp::Rem => "%",
            BinOp::Eq => "==",
            BinOp::Ne => "!=",
            BinOp::Lt => "<",
            BinOp::Le => "<=",
            BinOp::Gt => ">",
            BinOp::Ge => ">=",
            BinOp::And => "and",
            BinOp::Or => "or",
            BinOp::Default => "??",
        }
    }
}
