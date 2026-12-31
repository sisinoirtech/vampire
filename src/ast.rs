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
    pub interfaces: Vec<Interface>,
    pub aliases: Vec<Alias>,
    /// Los bloques `module nombre { ... }`, que funcionan como otro archivo.
    pub inner: Vec<(Name, Module)>,
    pub funcs: Vec<Func>,
    pub molly: Option<Func>,
    pub tests: Vec<Test>,
    /// Usa alguna función de listas o de textos escrita en Vampire; ver
    /// `lib/lists.vamp` y `lib/texts.vamp`.
    pub needs: [bool; 2],
    /// Usa alguna tupla.
    pub tuples: bool,
    /// Está dentro de un archivo, que ya avisa si sobra algún permiso.
    pub shared: bool,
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

/// `type Mapa = list[list[int]]`
pub struct Alias {
    pub public: bool,
    pub name: Name,
    pub generics: Vec<Generic>,
    pub ty: Type,
}

/// Lo que un valor tiene que saber hacer, sin importar de qué tipo es.
pub struct Interface {
    pub public: bool,
    pub name: Name,
    pub methods: Vec<Func>,
}

pub struct Import {
    /// Cómo se llama en este archivo.
    pub name: Name,
    /// Cómo se llama el archivo importado; solo cambia con `import a as b`.
    pub path: Name,
    /// Posición del archivo importado; la completa el cargador.
    pub module: usize,
}

#[derive(Clone)]
pub struct Param {
    pub name: Name,
    pub ty: Type,
    pub default: Option<Expr>,
    /// Un campo que solo se usa desde su propio archivo.
    pub private: bool,
}

pub struct Struct {
    pub public: bool,
    pub name: Name,
    pub generics: Vec<Generic>,
    pub fields: Vec<Param>,
    pub methods: Vec<Func>,
    pub consts: Vec<Const>,
    /// `struct Balas columns Bala`: guarda cada campo de `Bala` en su propia lista.
    pub columns: Option<Name>,
}

pub struct Enum {
    pub public: bool,
    pub name: Name,
    pub generics: Vec<Generic>,
    pub cases: Vec<(Name, Vec<Param>)>,
    pub methods: Vec<Func>,
    pub consts: Vec<Const>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SelfKind {
    None,
    /// `self`: solo lee.
    Read,
    /// `var self`: puede cambiar el objeto.
    Change,
}

#[derive(Clone)]
pub struct Func {
    pub public: bool,
    /// Declarada en un bloque `extern`: está escrita en C y no tiene cuerpo.
    pub external: bool,
    /// Usa `yield`: entrega sus valores de a uno.
    pub yields: bool,
    /// Solo se usa desde su propio archivo.
    pub private: bool,
    pub name: Name,
    pub generics: Vec<Generic>,
    pub this: SelfKind,
    pub params: Vec<Param>,
    pub ret: Ret,
    pub body: Block,
}

#[derive(Clone)]
pub struct Ret {
    pub ty: Option<Type>,
    /// Termina en `or Error`.
    pub fails: bool,
}

pub struct Test {
    pub name: String,
    pub body: Block,
}

#[derive(Clone)]
pub enum Type {
    /// Archivo, nombre y tipos entre corchetes: `grid.Grid[int]`.
    Name(Option<Name>, Name, Vec<Type>),
    Fn(Vec<Type>, Box<Ret>),
    List(Box<Type>),
    /// `array[float, 16]`
    Array(Box<Type>, usize),
    Dict(Box<Type>, Box<Type>, Span),
    Opt(Box<Type>),
    /// `(int, text)`
    Tuple(Vec<Type>, Span),
}

pub type Block = Vec<Stmt>;

#[derive(Clone)]
pub struct Stmt {
    pub kind: StmtKind,
    pub span: Span,
}

#[derive(Clone)]
pub enum StmtKind {
    Let {
        name: Name,
        mutable: bool,
        ty: Option<Type>,
        value: Expr,
    },
    /// `let (a, b) = valor` y `let {x, y} = punto`
    Unpack {
        names: Vec<Name>,
        /// Los nombres son los de los campos.
        by_field: bool,
        mutable: bool,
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
        label: Option<Name>,
    },
    For(Box<For>),
    Unsafe(Block),
    Match {
        value: Expr,
        arms: Vec<Arm>,
        other: Option<(Span, Block)>,
    },
    Return(Option<Expr>),
    /// El ciclo del que se sale, si no es el de más adentro.
    Break(Option<Name>),
    Continue(Option<Name>),
    /// Se ejecuta al salir del bloque, pase lo que pase.
    Defer(Block),
    Yield(Expr),
    /// Un bloque suelto.
    Block(Block),
    Assert(Expr),
    Expr(Expr),
}

/// Va aparte porque es mucho más grande que las demás instrucciones.
#[derive(Clone)]
pub struct For {
    pub name: Name,
    /// Recibe el valor al recorrer un diccionario, o el elemento al recorrer
    /// una lista con su posición.
    pub second: Option<Name>,
    /// `for (a, b) in pares`, y lo mismo para el segundo nombre
    pub unpack: [Option<Vec<Name>>; 2],
    pub label: Option<Name>,
    pub iter: Iter,
    pub body: Block,
}

#[derive(Clone)]
pub enum Cond {
    Expr(Expr),
    /// `let nombre = valor_opcional`
    Let(Name, Expr),
}

#[derive(Clone)]
pub enum Iter {
    Range {
        from: Expr,
        to: Expr,
        step: Option<Expr>,
        /// `..=`: también pasa por el último.
        inclusive: bool,
    },
    Each(Expr),
}

#[derive(Clone)]
pub struct Arm {
    pub patterns: Vec<Pattern>,
    /// `caso if condición:`
    pub guard: Option<Expr>,
    pub span: Span,
    pub body: Block,
}

#[derive(Clone)]
pub enum Pattern {
    /// Un caso de `enum` y los nombres que reciben sus datos.
    Case(Name, Vec<Name>),
    Int(i64),
    /// `1..5` y `1..=5`, con el último ya incluido.
    Range(i64, i64),
    Text(String),
    Bool(bool),
}

#[derive(Clone)]
pub struct Expr {
    pub kind: ExprKind,
    pub span: Span,
}

#[derive(Clone)]
pub struct Arg {
    pub name: Option<Name>,
    pub value: Expr,
}

#[derive(Clone)]
pub enum ClosureBody {
    Expr(Box<Expr>),
    Block(Block),
}

#[derive(Clone)]
pub enum StrPart {
    Lit(String),
    Code(Expr),
}

#[derive(Clone)]
pub enum ExprKind {
    Int(i64),
    Float(f64),
    Bool(bool),
    None,
    Str(Vec<StrPart>),
    Var(&'static str),
    List(Vec<Expr>),
    /// `[valor; cantidad]`
    Repeat(Box<Expr>, Box<Expr>),
    Dict(Vec<(Expr, Expr)>),
    Tuple(Vec<Expr>),
    /// `if` y `match` usados como valor.
    If(Box<Cond>, Block, Block),
    Match(Box<Stmt>),
    /// `valor?.campo`: el segundo usa el valor con el nombre `?`.
    Chain(Box<Expr>, Box<Expr>),
    Call(Name, Vec<Arg>),
    /// Llamada a una función guardada en un valor.
    CallValue(Box<Expr>, Vec<Arg>),
    /// `(a, b) => a + b`
    Closure(Vec<(Name, Option<Type>)>, ClosureBody),
    Method(Box<Expr>, Name, Vec<Arg>),
    Field(Box<Expr>, Name),
    /// Lleva varias posiciones si el `struct` define `get` con varias.
    Index(Box<Expr>, Vec<Expr>),
    Neg(Box<Expr>),
    Not(Box<Expr>),
    /// `~n`: da vuelta sus bits.
    Flip(Box<Expr>),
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
    BitAnd,
    BitOr,
    BitXor,
    Shl,
    Shr,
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
            BinOp::BitAnd => "&",
            BinOp::BitOr => "|",
            BinOp::BitXor => "^",
            BinOp::Shl => "<<",
            BinOp::Shr => ">>",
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
