//! Convierte las piezas en un programa.

use crate::ast::*;
use crate::diag::{Diag, Span};
use crate::lexer::{is_reserved, StrTok, Tok, Token};

type Res<T> = Result<T, Diag>;

const MAX_DEPTH: usize = 100;

struct Parser {
    toks: Vec<Token>,
    pos: usize,
    depth: usize,
    needs: [bool; 2],
}

/// Funciones de listas escritas en Vampire, en `lib/lists.vamp`. Ese archivo
/// solo se carga si el programa usa alguna.
pub const LIST_FUNCTIONS: &[&str] = &[
    "all",
    "any",
    "average",
    "chunks",
    "count",
    "distinct",
    "each",
    "filter",
    "find",
    "first",
    "flat_map",
    "group_by",
    "index_of",
    "last",
    "map",
    "max_by",
    "min_by",
    "partition",
    "reduce",
    "reversed",
    "skip",
    "skip_while",
    "sorted_by",
    "sum",
    "take",
    "take_while",
    "windows",
    "zip_with",
];

/// Las de textos, en `lib/texts.vamp`.
pub const TEXT_FUNCTIONS: &[&str] = &[
    "after",
    "before",
    "capitalized",
    "lines",
    "pad_left",
    "pad_right",
    "repeat",
    "without_accents",
    "words",
];

pub fn parse(toks: Vec<Token>) -> Res<Module> {
    Parser { toks, pos: 0, depth: 0, needs: [false; 2] }.module()
}

fn describe(t: &Tok) -> String {
    match t {
        Tok::Ident(s) => format!("`{s}`"),
        Tok::Int(_) | Tok::Float(_) => "un número".into(),
        Tok::Str(_) => "un texto".into(),
        Tok::Sym(s) => format!("`{s}`"),
        Tok::Newline => "el fin de la línea".into(),
        Tok::Fence => "`---`".into(),
        Tok::Eof => "el fin del código".into(),
    }
}

fn is_word(s: &str) -> bool {
    s.starts_with(char::is_alphabetic)
}

fn binary_op(s: &str) -> Option<(BinOp, u8)> {
    Some(match s {
        "or" => (BinOp::Or, 1),
        "and" => (BinOp::And, 2),
        "==" => (BinOp::Eq, 4),
        "!=" => (BinOp::Ne, 4),
        "<" => (BinOp::Lt, 4),
        "<=" => (BinOp::Le, 4),
        ">" => (BinOp::Gt, 4),
        ">=" => (BinOp::Ge, 4),
        "??" => (BinOp::Default, 5),
        "+" => (BinOp::Add, 6),
        "-" => (BinOp::Sub, 6),
        "*" => (BinOp::Mul, 7),
        "/" => (BinOp::Div, 7),
        "%" => (BinOp::Rem, 7),
        _ => return None,
    })
}

const NOT_LEVEL: u8 = 3;
const COMPARE_LEVEL: u8 = 4;

impl Parser {
    fn tok(&self) -> &Tok {
        &self.toks[self.pos].tok
    }

    fn after(&self) -> Option<&Tok> {
        self.toks.get(self.pos + 1).map(|t| &t.tok)
    }

    fn span(&self) -> Span {
        self.toks[self.pos].span
    }

    fn prev_span(&self) -> Span {
        self.toks[self.pos.saturating_sub(1)].span
    }

    fn next(&mut self) {
        if self.pos + 1 < self.toks.len() {
            self.pos += 1;
        }
    }

    fn at(&self, s: &str) -> bool {
        matches!(self.tok(), Tok::Sym(t) if *t == s)
    }

    fn eat(&mut self, s: &str) -> bool {
        let yes = self.at(s);
        if yes {
            self.next();
        }
        yes
    }

    fn eat_tok(&mut self, t: Tok) -> bool {
        let yes = *self.tok() == t;
        if yes {
            self.next();
        }
        yes
    }

    fn unexpected(&self, what: &str) -> Diag {
        Diag::error(format!("se esperaba {what}, pero hay {}", describe(self.tok())), self.span())
    }

    fn expect(&mut self, s: &str) -> Res<()> {
        if self.eat(s) {
            Ok(())
        } else {
            Err(self.unexpected(&format!("`{s}`")))
        }
    }

    fn skip_lines(&mut self) {
        while self.eat_tok(Tok::Newline) {}
    }

    /// Una instrucción termina con la línea o con la llave que cierra su bloque.
    fn end_of_line(&mut self) -> Res<()> {
        if self.eat_tok(Tok::Newline) || self.at("}") || *self.tok() == Tok::Eof {
            Ok(())
        } else {
            Err(self.unexpected("el fin de la línea"))
        }
    }

    fn name(&mut self, what: &str) -> Res<Name> {
        let span = self.span();
        match self.tok() {
            Tok::Ident(s) => {
                let text = *s;
                self.next();
                Ok(Name { text, span })
            }
            Tok::Sym(s) if is_word(s) => {
                let msg = format!("`{s}` es una palabra reservada de Vampire; no sirve como {what}");
                Err(Diag::error(msg, span).help("elige otro nombre"))
            }
            _ => Err(self.unexpected(&format!("un {what}"))),
        }
    }

    fn deeper<T>(&mut self, f: impl FnOnce(&mut Self) -> Res<T>) -> Res<T> {
        if self.depth >= MAX_DEPTH {
            return Err(Diag::error("aquí hay demasiado código anidado", self.span()));
        }
        self.depth += 1;
        let r = f(self);
        self.depth -= 1;
        r
    }

    // ---- Declaraciones ----

    fn module(&mut self) -> Res<Module> {
        let mut m = Module::default();
        if self.eat_tok(Tok::Fence) {
            self.header(&mut m)?;
        }
        while *self.tok() != Tok::Eof {
            let span = self.span();
            if self.at("use") || self.at("import") {
                return Err(self.unexpected("`molly`, `fn`, `struct`, `enum` o `test`").help(
                    "`use` e `import` van en la cabecera, entre dos líneas `---` al comienzo del archivo",
                ));
            }
            let public = self.eat("pub");
            if self.eat("let") {
                let name = self.name("nombre de constante")?;
                let ty = if self.eat(":") { Some(self.ty()?) } else { None };
                self.expect("=")?;
                m.consts.push(Const { public, name, ty, value: self.expr()? });
            } else if self.at("var") {
                return Err(Diag::error("fuera de las funciones solo hay valores fijos", self.span())
                    .help("usa `let`, o crea la variable en `molly` y pásala a las funciones"));
            } else if self.at("extern") {
                if public {
                    return Err(Diag::error("lo que está en C no puede ser `pub`", span)
                        .help("escribe una función de Vampire que lo use, y haz `pub` esa función"));
                }
                self.next();
                self.external(&mut m)?;
            } else if self.eat("fn") {
                let f = self.func(public, false)?;
                m.funcs.push(f);
            } else if self.eat("struct") {
                m.structs.push(self.structure(public)?);
            } else if self.eat("enum") {
                m.enums.push(self.enumeration(public)?);
            } else if public {
                return Err(self.unexpected("`fn`, `let`, `struct` o `enum` después de `pub`"));
            } else if self.eat("molly") {
                if self.at("(") {
                    return Err(self.unexpected("`{`").help("`molly` no es una función: `molly { ... }`"));
                }
                if m.molly.is_some() {
                    return Err(Diag::error("un archivo tiene un solo bloque `molly`", span));
                }
                let body = self.block()?;
                m.molly = Some(Func {
                    public,
                    external: false,
                    name: Name { text: "molly", span },
                    generics: vec![],
                    this: SelfKind::None,
                    params: vec![],
                    ret: Ret { ty: None, fails: false },
                    body,
                });
            } else if self.eat("test") {
                let name = match self.tok() {
                    Tok::Str(parts) => match parts.as_slice() {
                        [StrTok::Lit(s)] => s.clone(),
                        _ => {
                            let msg = "el nombre de una prueba es un texto fijo";
                            return Err(Diag::error(msg, self.span()));
                        }
                    },
                    _ => return Err(self.unexpected("el nombre de la prueba entre comillas")),
                };
                self.next();
                m.tests.push(Test { name, body: self.block()? });
            } else {
                self.reserved()?;
                return Err(self
                    .unexpected("`molly`, `fn`, `struct`, `enum` o `test`")
                    .help("las instrucciones del programa van dentro de `molly { ... }`"));
            }
            self.end_of_line()?;
        }
        m.needs = self.needs;
        Ok(m)
    }

    /// Lo que va entre las dos líneas `---`: permisos y archivos importados.
    fn header(&mut self, m: &mut Module) -> Res<()> {
        self.end_of_line()?;
        while !self.eat_tok(Tok::Fence) {
            let uses = self.at("use");
            if !uses && !self.at("import") {
                return Err(self
                    .unexpected("`use`, `import` o `---`")
                    .help("la cabecera solo lleva permisos y archivos importados"));
            }
            self.next();
            loop {
                if uses {
                    m.uses.push(self.name("permiso")?);
                } else {
                    m.imports.push(Import { name: self.name("nombre de archivo")?, module: 0 });
                }
                if !self.eat(",") {
                    break;
                }
            }
            self.end_of_line()?;
        }
        self.end_of_line()
    }

    fn func(&mut self, public: bool, method: bool) -> Res<Func> {
        let name = self.name("nombre de función")?;
        let generics = self.generics()?;
        self.expect("(")?;
        let mut this = SelfKind::None;
        let start = self.span();
        if self.eat("var") {
            self.expect("self")?;
            this = SelfKind::Change;
        } else if self.eat("self") {
            this = SelfKind::Read;
        }
        if this != SelfKind::None {
            if !method {
                return Err(Diag::error("`self` solo existe en las funciones de un `struct`", start));
            }
            if !self.at(")") {
                self.expect(",")?;
            }
        } else if method {
            return Err(Diag::error("la función de un `struct` empieza con `self`", start)
                .help("usa `self` para leer el objeto o `var self` para cambiarlo"));
        }
        let params = self.params()?;
        let ret = self.ret()?;
        Ok(Func { public, external: false, name, generics, this, params, ret, body: self.block()? })
    }

    /// `extern "biblioteca", "archivo.c" { fn ... }`
    fn external(&mut self, m: &mut Module) -> Res<()> {
        loop {
            let span = self.span();
            let name = match self.tok() {
                Tok::Str(parts) => match parts.as_slice() {
                    [StrTok::Lit(s)] => s.clone(),
                    _ => return Err(Diag::error("aquí va un texto fijo", span)),
                },
                _ => {
                    return Err(self
                        .unexpected("una biblioteca de C entre comillas")
                        .help("por ejemplo `extern \"m\" { ... }` o `extern \"mio.c\" { ... }`"))
                }
            };
            self.next();
            m.links.push((name, span));
            if !self.eat(",") {
                break;
            }
        }
        self.lines(|p| {
            if !p.eat("fn") {
                return Err(p.unexpected("`fn`").help("en `extern` solo se declaran funciones"));
            }
            let name = p.name("nombre de función")?;
            p.expect("(")?;
            let params = p.params()?;
            let ret = p.ret()?;
            if ret.fails {
                return Err(Diag::error("una función de C no entrega un `Error`", p.prev_span()));
            }
            if p.at("{") {
                return Err(p.unexpected("el fin de la línea").help("su contenido está en C"));
            }
            m.funcs.push(Func {
                public: false,
                external: true,
                name,
                generics: vec![],
                this: SelfKind::None,
                params,
                ret,
                body: vec![],
            });
            Ok(())
        })
    }

    /// Parámetros hasta el `)`.
    fn params(&mut self) -> Res<Vec<Param>> {
        let mut params = vec![];
        while !self.eat(")") {
            let name = self.name("nombre de parámetro")?;
            self.expect(":")?;
            params.push(Param { name, ty: self.ty()?, default: None });
            if !self.eat(",") && !self.at(")") {
                return Err(self.unexpected("`,` o `)`"));
            }
        }
        Ok(params)
    }

    /// `[T, K: key]` después de un nombre.
    fn generics(&mut self) -> Res<Vec<Generic>> {
        let mut out: Vec<Generic> = vec![];
        if !self.eat("[") {
            return Ok(out);
        }
        while !self.eat("]") {
            let name = self.name("nombre de tipo")?;
            if out.iter().any(|g| g.name.text == name.text) {
                return Err(Diag::error(format!("`{}` está repetido", name.text), name.span));
            }
            let bound = if self.eat(":") { Some(self.name("condición")?) } else { None };
            out.push(Generic { name, bound });
            if !self.eat(",") && !self.at("]") {
                return Err(self.unexpected("`,` o `]`"));
            }
        }
        if out.is_empty() {
            return Err(Diag::error("falta el nombre del tipo", self.prev_span()).help("por ejemplo `[T]`"));
        }
        Ok(out)
    }

    fn ret(&mut self) -> Res<Ret> {
        if !self.eat("->") {
            return Ok(Ret { ty: None, fails: false });
        }
        let none = self.at("none");
        let ty = if none {
            self.next();
            None
        } else {
            Some(self.ty()?)
        };
        let fails = self.eat("or");
        if fails && !self.eat_tok(Tok::Ident("Error")) {
            return Err(self.unexpected("`Error`"));
        }
        if none && !fails {
            return Err(Diag::error("una función que no entrega nada no lleva `->`", self.prev_span()));
        }
        Ok(Ret { ty, fails })
    }

    /// Las líneas entre llaves de un `struct`, `enum` o `match`.
    fn lines(&mut self, mut f: impl FnMut(&mut Self) -> Res<()>) -> Res<()> {
        self.expect("{")?;
        loop {
            self.skip_lines();
            if self.eat("}") {
                return Ok(());
            }
            f(self)?;
            if !self.eat(",") {
                self.end_of_line()?;
            }
        }
    }

    fn structure(&mut self, public: bool) -> Res<Struct> {
        let name = self.name("nombre de `struct`")?;
        let mut s = Struct { public, name, generics: self.generics()?, fields: vec![], methods: vec![] };
        self.lines(|p| {
            if p.at("pub") {
                let msg = "aquí no se usa `pub`: basta con ponerlo en el `struct`";
                return Err(Diag::error(msg, p.span()));
            }
            if p.eat("fn") {
                s.methods.push(p.func(public, true)?);
                return Ok(());
            }
            let name = p.name("nombre de campo")?;
            p.expect(":")?;
            let ty = p.ty()?;
            let default = if p.eat("=") { Some(p.expr()?) } else { None };
            s.fields.push(Param { name, ty, default });
            Ok(())
        })?;
        Ok(s)
    }

    fn enumeration(&mut self, public: bool) -> Res<Enum> {
        let name = self.name("nombre de `enum`")?;
        let generics = self.generics()?;
        let mut cases = vec![];
        self.lines(|p| {
            let name = p.name("nombre de caso")?;
            let mut data = vec![];
            if p.eat("(") {
                while !p.eat(")") {
                    let name = p.name("nombre de dato")?;
                    p.expect(":")?;
                    data.push(Param { name, ty: p.ty()?, default: None });
                    if !p.eat(",") && !p.at(")") {
                        return Err(p.unexpected("`,` o `)`"));
                    }
                }
            }
            cases.push((name, data));
            Ok(())
        })?;
        Ok(Enum { public, name, generics, cases })
    }

    fn ty(&mut self) -> Res<Type> {
        self.deeper(|p| {
            if p.at("[") {
                return Err(p.unexpected("un tipo").help("una lista de números es `list[int]`"));
            }
            if p.eat("fn") {
                p.expect("(")?;
                let mut params = vec![];
                while !p.eat(")") {
                    params.push(p.ty()?);
                    if !p.eat(",") && !p.at(")") {
                        return Err(p.unexpected("`,` o `)`"));
                    }
                }
                return Ok(Type::Fn(params, Box::new(p.ret()?)));
            }
            if p.eat("(") {
                // Para una función opcional: `(fn(int) -> int)?`.
                let t = p.ty()?;
                p.expect(")")?;
                return Ok(if p.eat("?") { Type::Opt(Box::new(t)) } else { t });
            }
            let first = p.name("tipo")?;
            let mut t = if first.text == "list" {
                if !p.at("[") {
                    return Err(p
                        .unexpected("`[`")
                        .help("di qué contiene la lista, por ejemplo `list[int]`"));
                }
                p.next();
                let inner = p.ty()?;
                p.expect("]")?;
                Type::List(Box::new(inner))
            } else if first.text == "dict" {
                if !p.at("[") {
                    return Err(p
                        .unexpected("`[`")
                        .help("di de qué son las claves y los valores, por ejemplo `dict[text, int]`"));
                }
                p.next();
                let key = p.span();
                let k = p.ty()?;
                let key = key.to(p.prev_span());
                if !p.at(",") {
                    return Err(p.unexpected("`,`").help(
                        "un `dict` lleva dos tipos, el de las claves y el de los valores: `dict[text, int]`",
                    ));
                }
                p.next();
                let v = p.ty()?;
                p.expect("]")?;
                Type::Dict(Box::new(k), Box::new(v), key)
            } else {
                let (module, name) = if p.eat(".") { (Some(first), p.name("tipo")?) } else { (None, first) };
                let mut args = vec![];
                if p.eat("[") {
                    while !p.eat("]") {
                        args.push(p.ty()?);
                        if !p.eat(",") && !p.at("]") {
                            return Err(p.unexpected("`,` o `]`"));
                        }
                    }
                }
                Type::Name(module, name, args)
            };
            if p.eat("?") {
                t = Type::Opt(Box::new(t));
            }
            if p.at("?") || p.at("??") {
                return Err(Diag::error("un tipo lleva un solo `?`", p.span()));
            }
            Ok(t)
        })
    }

    // ---- Instrucciones ----

    fn block(&mut self) -> Res<Block> {
        self.deeper(|p| {
            if p.at("=") {
                return Err(
                    Diag::error("`=` guarda un valor; no compara", p.span()).help("para comparar usa `==`")
                );
            }
            if p.at(":") {
                return Err(p.unexpected("`{`").help("los bloques van entre llaves `{ }`"));
            }
            p.expect("{")?;
            let mut out = vec![];
            loop {
                p.skip_lines();
                if p.eat("}") {
                    return Ok(out);
                }
                if *p.tok() == Tok::Eof {
                    return Err(p.unexpected("`}`"));
                }
                out.push(p.stmt()?);
                p.end_of_line()?;
            }
        })
    }

    /// Lo que hace un caso de `match`: una instrucción o un bloque.
    fn arm_body(&mut self) -> Res<Block> {
        self.expect(":")?;
        if self.at("{") {
            self.block()
        } else {
            Ok(vec![self.stmt()?])
        }
    }

    fn stmt(&mut self) -> Res<Stmt> {
        let start = self.span();
        self.reserved()?;
        let kind = if self.eat("if") {
            self.if_rest()?
        } else if self.eat("while") {
            let cond = self.cond()?;
            StmtKind::While { cond, body: self.block()? }
        } else if self.eat("for") {
            let name = self.name("nombre de variable")?;
            let second = if self.eat(",") { Some(self.name("nombre de variable")?) } else { None };
            self.expect("in")?;
            let from = self.expr()?;
            let iter = if self.eat("..") { Iter::Range(from, self.expr()?) } else { Iter::Each(from) };
            StmtKind::For { name, second, iter, body: self.block()? }
        } else if self.eat("unsafe") {
            StmtKind::Unsafe(self.block()?)
        } else if self.eat("match") {
            self.match_rest()?
        } else {
            self.simple()?
        };
        Ok(Stmt { kind, span: start.to(self.prev_span()) })
    }

    fn simple(&mut self) -> Res<StmtKind> {
        if self.at("let") || self.at("var") {
            let mutable = self.at("var");
            self.next();
            let name = self.name("nombre de variable")?;
            let ty = if self.eat(":") { Some(self.ty()?) } else { None };
            self.expect("=")?;
            return Ok(StmtKind::Let { name, mutable, ty, value: self.expr()? });
        }
        if self.eat("return") {
            let done = matches!(self.tok(), Tok::Newline | Tok::Eof | Tok::Sym("}"));
            return Ok(StmtKind::Return(if done { None } else { Some(self.expr()?) }));
        }
        if self.eat("break") {
            return Ok(StmtKind::Break);
        }
        if self.eat("continue") {
            return Ok(StmtKind::Continue);
        }
        if self.eat("assert") {
            return Ok(StmtKind::Assert(self.expr()?));
        }
        for word in ["elif", "else"] {
            if self.at(word) {
                return Err(Diag::error(format!("este `{word}` no sigue a ningún `if`"), self.span()));
            }
        }
        let target = self.expr()?;
        let op = match self.tok() {
            Tok::Sym("=") => None,
            Tok::Sym("+=") => Some(BinOp::Add),
            Tok::Sym("-=") => Some(BinOp::Sub),
            Tok::Sym("*=") => Some(BinOp::Mul),
            Tok::Sym("/=") => Some(BinOp::Div),
            _ => return Ok(StmtKind::Expr(target)),
        };
        self.next();
        Ok(StmtKind::Assign { target, op, value: self.expr()? })
    }

    fn cond(&mut self) -> Res<Cond> {
        if self.eat("let") {
            let name = self.name("nombre de variable")?;
            self.expect("=")?;
            return Ok(Cond::Let(name, self.expr()?));
        }
        Ok(Cond::Expr(self.expr()?))
    }

    fn if_rest(&mut self) -> Res<StmtKind> {
        let mut branches = vec![(self.prev_span(), self.cond()?, self.block()?)];
        let mut other = None;
        loop {
            // `elif` y `else` también pueden empezar la línea siguiente.
            let mark = self.pos;
            self.skip_lines();
            let span = self.span();
            if self.eat("elif") {
                branches.push((span, self.cond()?, self.block()?));
            } else if self.at("else") && self.after() != Some(&Tok::Sym(":")) {
                self.next();
                if self.at("if") {
                    return Err(Diag::error("se esperaba `{`, pero hay `if`", self.span())
                        .help("`else if` se escribe `elif`"));
                }
                other = Some(self.block()?);
                break;
            } else {
                self.pos = mark;
                break;
            }
        }
        // Cada `elif` es un `if` dentro del `else` anterior.
        loop {
            let (span, cond, then) = branches.pop().unwrap();
            let kind = StmtKind::If { cond, then, other };
            if branches.is_empty() {
                return Ok(kind);
            }
            other = Some(vec![Stmt { kind, span }]);
        }
    }

    fn match_rest(&mut self) -> Res<StmtKind> {
        let value = self.expr()?;
        let mut arms = vec![];
        let mut other = None;
        self.lines(|p| {
            let start = p.span();
            if other.is_some() {
                return Err(Diag::error("`else` es el último caso de `match`", start));
            }
            if p.eat("else") {
                other = Some((start, p.arm_body()?));
                return Ok(());
            }
            let pattern = p.pattern()?;
            let span = start.to(p.prev_span());
            arms.push(Arm { pattern, span, body: p.arm_body()? });
            Ok(())
        })?;
        Ok(StmtKind::Match { value, arms, other })
    }

    fn pattern(&mut self) -> Res<Pattern> {
        if matches!(self.tok(), Tok::Ident(_)) {
            let name = self.name("caso")?;
            let mut data = vec![];
            if self.eat("(") {
                while !self.eat(")") {
                    data.push(self.name("nombre de variable")?);
                    if !self.eat(",") && !self.at(")") {
                        return Err(self.unexpected("`,` o `)`"));
                    }
                }
            }
            return Ok(Pattern::Case(name, data));
        }
        let e = self.unary(COMPARE_LEVEL)?;
        match e.kind {
            ExprKind::Int(n) => Ok(Pattern::Int(n)),
            ExprKind::Bool(b) => Ok(Pattern::Bool(b)),
            ExprKind::Str(parts) => match parts.as_slice() {
                [] => Ok(Pattern::Text(String::new())),
                [StrPart::Lit(s)] => Ok(Pattern::Text(s.clone())),
                _ => Err(Diag::error("un caso de `match` es un texto fijo", e.span)),
            },
            _ => Err(Diag::error("esto no sirve como caso de `match`", e.span)
                .help("usa un caso de `enum`, un `int`, un `text`, `true` o `false`")),
        }
    }

    // ---- Expresiones ----

    /// Avisa si hay una palabra guardada para el futuro.
    fn reserved(&self) -> Res<()> {
        match self.tok() {
            Tok::Sym(s) if is_reserved(s) => {
                let msg = format!("`{s}` está reservada para una versión futura de Vampire");
                Err(Diag::error(msg, self.span()))
            }
            _ => Ok(()),
        }
    }

    fn expr(&mut self) -> Res<Expr> {
        self.binary(1)
    }

    fn binary(&mut self, min: u8) -> Res<Expr> {
        self.deeper(|p| {
            let mut left = p.unary(min)?;
            let mut compared = false;
            while let Tok::Sym(s) = p.tok() {
                let Some((op, level)) = binary_op(s) else { break };
                if level < min {
                    break;
                }
                if level == COMPARE_LEVEL {
                    if compared {
                        return Err(Diag::error("las comparaciones no se encadenan", p.span())
                            .help("escribe `a < b and b < c`"));
                    }
                    compared = true;
                }
                p.next();
                p.skip_lines();
                let right = p.binary(level + 1)?;
                let span = left.span.to(right.span);
                left = Expr { kind: ExprKind::Binary(op, Box::new(left), Box::new(right)), span };
            }
            Ok(left)
        })
    }

    fn unary(&mut self, min: u8) -> Res<Expr> {
        let start = self.span();
        if self.at("not") {
            if min > NOT_LEVEL {
                return Err(Diag::error("aquí `not` y su condición van entre paréntesis", start));
            }
            self.next();
            let e = self.binary(NOT_LEVEL)?;
            let span = start.to(e.span);
            return Ok(Expr { kind: ExprKind::Not(Box::new(e)), span });
        }
        if self.eat("try") {
            let e = self.deeper(|p| p.unary(u8::MAX))?;
            let span = start.to(e.span);
            return Ok(Expr { kind: ExprKind::Try(Box::new(e)), span });
        }
        if self.eat("-") {
            // Se lee aquí para poder escribir el menor `int`.
            if let Tok::Int(n) = *self.tok() {
                if n <= 1 << 63 {
                    let span = start.to(self.span());
                    self.next();
                    let kind = ExprKind::Int((n as i64).wrapping_neg());
                    return self.postfix(Expr { kind, span });
                }
            }
            let e = self.deeper(|p| p.unary(u8::MAX))?;
            let span = start.to(e.span);
            return Ok(Expr { kind: ExprKind::Neg(Box::new(e)), span });
        }
        let e = self.primary()?;
        self.postfix(e)
    }

    fn postfix(&mut self, mut e: Expr) -> Res<Expr> {
        loop {
            // Una línea que empieza con `.` continúa la anterior.
            if *self.tok() == Tok::Newline && self.after() == Some(&Tok::Sym(".")) {
                self.next();
            }
            let start = e.span;
            let kind = if self.eat(".") {
                let name = self.name("nombre de campo o función")?;
                if self.eat("(") {
                    self.needs[0] |= LIST_FUNCTIONS.contains(&name.text);
                    self.needs[1] |= TEXT_FUNCTIONS.contains(&name.text);
                    ExprKind::Method(Box::new(e), name, self.args()?)
                } else {
                    ExprKind::Field(Box::new(e), name)
                }
            } else if self.eat("[") {
                let index = self.expr()?;
                self.expect("]")?;
                ExprKind::Index(Box::new(e), Box::new(index))
            } else if self.eat("(") {
                ExprKind::CallValue(Box::new(e), self.args()?)
            } else {
                return Ok(e);
            };
            e = Expr { kind, span: start.to(self.prev_span()) };
        }
    }

    fn args(&mut self) -> Res<Vec<Arg>> {
        let mut out = vec![];
        while !self.eat(")") {
            let named = matches!(self.tok(), Tok::Ident(_)) && self.after() == Some(&Tok::Sym(":"));
            if matches!(self.tok(), Tok::Ident(_)) && self.after() == Some(&Tok::Sym("=")) {
                self.next();
                return Err(self.unexpected("`:`").help("los nombres llevan dos puntos: `vida: 100`"));
            }
            let name = if named {
                let n = self.name("nombre")?;
                self.next();
                Some(n)
            } else {
                None
            };
            out.push(Arg { name, value: self.expr()? });
            if !self.eat(",") && !self.at(")") {
                return Err(self.unexpected("`,` o `)`"));
            }
        }
        Ok(out)
    }

    /// Lo que sigue a un `[`: `1, 2]` es una lista y `"a": 1]` un diccionario.
    fn list_or_dict(&mut self) -> Res<ExprKind> {
        if self.at(":") {
            return Err(self.unexpected("un valor").help("un diccionario vacío se escribe `[]`"));
        }
        let mut items = vec![];
        let mut pairs = vec![];
        while !self.eat("]") {
            let first = self.expr()?;
            if self.at(":") && items.is_empty() {
                self.next();
                pairs.push((first, self.expr()?));
            } else if pairs.is_empty() {
                items.push(first);
            } else {
                return Err(self.unexpected("`:` y el valor de esta clave"));
            }
            if !self.eat(",") && !self.at("]") {
                return Err(self.unexpected("`,` o `]`"));
            }
        }
        Ok(if pairs.is_empty() { ExprKind::List(items) } else { ExprKind::Dict(pairs) })
    }

    /// Si el `(` actual abre los parámetros de `(a, b) => ...`.
    fn at_closure(&self) -> bool {
        let mut depth = 0;
        for (i, t) in self.toks[self.pos..].iter().enumerate() {
            match t.tok {
                Tok::Sym("(" | "[") => depth += 1,
                Tok::Sym(")" | "]") => depth -= 1,
                Tok::Eof | Tok::Newline => return false,
                // Ahí solo puede haber nombres y tipos.
                Tok::Ident(_) | Tok::Sym("," | ":" | "." | "?" | "fn" | "->" | "or" | "none") => {}
                _ => return false,
            }
            if depth == 0 {
                return self.toks.get(self.pos + i + 1).is_some_and(|t| t.tok == Tok::Sym("=>"));
            }
        }
        false
    }

    fn closure(&mut self) -> Res<ExprKind> {
        self.expect("(")?;
        let mut params = vec![];
        while !self.eat(")") {
            let name = self.name("nombre de parámetro")?;
            let ty = if self.eat(":") { Some(self.ty()?) } else { None };
            params.push((name, ty));
            if !self.eat(",") && !self.at(")") {
                return Err(self.unexpected("`,` o `)`"));
            }
        }
        self.expect("=>")?;
        let body = if self.at("{") {
            ClosureBody::Block(self.block()?)
        } else {
            ClosureBody::Expr(Box::new(self.expr()?))
        };
        Ok(ExprKind::Closure(params, body))
    }

    fn primary(&mut self) -> Res<Expr> {
        let start = self.span();
        if self.at("(") && self.at_closure() {
            let kind = self.closure()?;
            return Ok(Expr { kind, span: start.to(self.prev_span()) });
        }
        if matches!(self.tok(), Tok::Ident(_)) && self.after() == Some(&Tok::Sym("=>")) {
            let d = Diag::error("los parámetros de una función van entre paréntesis", start);
            return Err(d.help("por ejemplo `(x) => x * 2`"));
        }
        // La pieza no se vuelve a leer, así que se saca de la lista en vez de copiarla.
        let kind = match std::mem::replace(&mut self.toks[self.pos].tok, Tok::Eof) {
            Tok::Int(n) => {
                let n = i64::try_from(n)
                    .map_err(|_| Diag::error("este número es demasiado grande para `int`", start))?;
                self.next();
                ExprKind::Int(n)
            }
            Tok::Float(n) => {
                self.next();
                ExprKind::Float(n)
            }
            Tok::Str(parts) => {
                self.next();
                let mut out = vec![];
                for part in parts {
                    out.push(match part {
                        StrTok::Lit(s) => StrPart::Lit(s),
                        StrTok::Code(toks) => {
                            let mut p = Parser { toks, pos: 0, depth: self.depth + 1, needs: [false; 2] };
                            let e = p.expr()?;
                            (0..2).for_each(|i| self.needs[i] |= p.needs[i]);
                            if *p.tok() != Tok::Eof {
                                return Err(p.unexpected("`}`"));
                            }
                            StrPart::Code(e)
                        }
                    });
                }
                ExprKind::Str(out)
            }
            Tok::Ident(text) => {
                self.next();
                if self.eat("(") {
                    ExprKind::Call(Name { text, span: start }, self.args()?)
                } else {
                    ExprKind::Var(text)
                }
            }
            Tok::Sym("self") => {
                self.next();
                ExprKind::Var("self")
            }
            Tok::Sym(b @ ("true" | "false")) => {
                self.next();
                ExprKind::Bool(b == "true")
            }
            Tok::Sym("none") => {
                self.next();
                ExprKind::None
            }
            Tok::Sym("(") => {
                self.next();
                let e = self.expr()?;
                self.expect(")")?;
                return Ok(Expr { kind: e.kind, span: start.to(self.prev_span()) });
            }
            Tok::Sym("[") => {
                self.next();
                self.list_or_dict()?
            }
            other => {
                self.toks[self.pos].tok = other;
                self.reserved()?;
                return Err(self.unexpected("un valor"));
            }
        };
        Ok(Expr { kind, span: start.to(self.prev_span()) })
    }
}
