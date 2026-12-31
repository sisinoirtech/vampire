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
    tuples: bool,
    /// Lo primero que hace el próximo bloque: separar lo que se guardó con
    /// `if let (a, b) = ...`.
    prefix: Option<Stmt>,
    /// La función que se está leyendo usa `yield`. `None` donde no se puede.
    yields: Option<bool>,
}

/// Para qué sistema y en qué modo se compila, para los bloques `when`.
pub static TARGET: std::sync::OnceLock<Target> = std::sync::OnceLock::new();

pub struct Target {
    pub os: &'static str,
    pub release: bool,
    pub test: bool,
}

/// Las condiciones que entiende `when`.
const WHEN: &[&str] = &["windows", "linux", "macos", "web", "android", "ios", "debug", "release", "test"];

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
    "trim_end",
    "trim_start",
    "without_accents",
    "words",
];

pub fn parse(toks: Vec<Token>) -> Res<Module> {
    Parser { toks, pos: 0, depth: 0, needs: [false; 2], tuples: false, prefix: None, yields: None }
        .module(false)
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
        "|" => (BinOp::BitOr, 6),
        "^" => (BinOp::BitXor, 7),
        "&" => (BinOp::BitAnd, 8),
        "<<" => (BinOp::Shl, 9),
        ">>" => (BinOp::Shr, 9),
        "+" => (BinOp::Add, 10),
        "-" => (BinOp::Sub, 10),
        "*" => (BinOp::Mul, 11),
        "/" => (BinOp::Div, 11),
        "%" => (BinOp::Rem, 11),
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
            let d = self.unexpected("el fin de la línea");
            Err(if self.at(";") { d.help("cada instrucción termina con el fin de la línea") } else { d })
        }
    }

    /// Si aquí está el nombre `word`, que solo tiene un significado especial en
    /// algunos lugares.
    fn at_word(&self, word: &str) -> bool {
        matches!(self.tok(), Tok::Ident(s) if *s == word)
    }

    fn eat_word(&mut self, word: &str) -> bool {
        let yes = self.at_word(word);
        if yes {
            self.next();
        }
        yes
    }

    /// Una palabra como `type` solo es especial si después viene un nombre.
    fn before_name(&self) -> bool {
        matches!(self.after(), Some(Tok::Ident(_)))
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

    /// Un archivo, o con `inside` lo que va entre las llaves de `module` o `when`.
    fn module(&mut self, inside: bool) -> Res<Module> {
        let mut m = Module::default();
        if !inside && self.eat_tok(Tok::Fence) {
            self.header(&mut m)?;
        }
        loop {
            self.skip_lines();
            if *self.tok() == Tok::Eof || (inside && self.at("}")) {
                break;
            }
            let span = self.span();
            if self.at("use") || self.at("import") {
                return Err(self.unexpected("`molly`, `fn`, `struct`, `enum` o `test`").help(
                    "`use` e `import` van en la cabecera, entre dos líneas `---` al comienzo del archivo",
                ));
            }
            if self.at("module") {
                self.next();
                let name = self.name("nombre de módulo")?;
                self.expect("{")?;
                let inner = self.module(true)?;
                self.expect("}")?;
                if inner.molly.is_some() || !inner.tests.is_empty() || !inner.inner.is_empty() {
                    return Err(Diag::error("un `module` solo lleva funciones, valores y tipos", name.span)
                        .help("`molly` y las pruebas van fuera de él"));
                }
                m.inner.push((name, inner));
                self.end_of_line()?;
                continue;
            }
            if self.at_when() {
                self.when_items(&mut m)?;
                self.end_of_line()?;
                continue;
            }
            let public = self.eat("pub");
            if self.at("let") {
                m.consts.push(self.constant(public)?);
            } else if self.eat("interface") {
                m.interfaces.push(self.interface(public)?);
            } else if self.at_word("type") && self.before_name() {
                self.next();
                let name = self.name("nombre de tipo")?;
                let generics = self.generics()?;
                self.expect("=")?;
                m.aliases.push(Alias { public, name, generics, ty: self.ty()? });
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
                    yields: false,
                    private: false,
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
        for i in 0..m.structs.len() {
            if let Some(of) = m.structs[i].columns {
                self.columns(&mut m, i, of)?;
            }
        }
        m.needs = self.needs;
        m.tuples = self.tuples;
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
                    let path = self.name("nombre de archivo")?;
                    let name = if self.eat_word("as") { self.name("nombre")? } else { path };
                    m.imports.push(Import { name, path, module: 0 });
                }
                if !self.eat(",") {
                    break;
                }
            }
            self.end_of_line()?;
        }
        self.end_of_line()
    }

    fn constant(&mut self, public: bool) -> Res<Const> {
        self.expect("let")?;
        let name = self.name("nombre de constante")?;
        let ty = if self.eat(":") { Some(self.ty()?) } else { None };
        self.expect("=")?;
        Ok(Const { public, name, ty, value: self.expr()? })
    }

    fn at_when(&self) -> bool {
        self.at_word("when") && matches!(self.after(), Some(Tok::Ident(_) | Tok::Sym("not" | "test")))
    }

    /// Si se cumple la condición de un `when`, que se sabe al compilar.
    fn when_cond(&mut self) -> Res<bool> {
        let target = TARGET.get_or_init(|| Target { os: std::env::consts::OS, release: false, test: false });
        let mut ok = false;
        loop {
            let negate = self.eat("not");
            let span = self.span();
            let name = match self.eat("test") {
                true => Name { text: "test", span },
                false => self.name("sistema o modo")?,
            };
            let is = match name.text {
                "debug" => !target.release,
                "release" => target.release,
                "test" => target.test,
                n if WHEN.contains(&n) => n == target.os,
                n => {
                    return Err(Diag::error(format!("`when` no conoce `{n}`"), name.span).help(format!(
                        "sirven {}",
                        WHEN.iter().map(|w| format!("`{w}`")).collect::<Vec<_>>().join(", ")
                    )))
                }
            };
            ok |= is != negate;
            if !self.eat("or") {
                return Ok(ok);
            }
        }
    }

    /// `when windows { ... } else { ... }` fuera de las funciones.
    fn when_items(&mut self, m: &mut Module) -> Res<()> {
        self.next();
        let mut ok = self.when_cond()?;
        loop {
            self.expect("{")?;
            let part = self.module(true)?;
            self.expect("}")?;
            if ok {
                if part.molly.is_some() && m.molly.is_some() {
                    return Err(Diag::error("un archivo tiene un solo bloque `molly`", self.prev_span()));
                }
                m.consts.extend(part.consts);
                m.links.extend(part.links);
                m.structs.extend(part.structs);
                m.enums.extend(part.enums);
                m.interfaces.extend(part.interfaces);
                m.aliases.extend(part.aliases);
                m.inner.extend(part.inner);
                m.funcs.extend(part.funcs);
                m.tests.extend(part.tests);
                m.molly = part.molly.or(m.molly.take());
            }
            let mark = self.pos;
            self.skip_lines();
            if !self.eat("else") {
                self.pos = mark;
                return Ok(());
            }
            ok = !ok;
        }
    }

    fn interface(&mut self, public: bool) -> Res<Interface> {
        let name = self.name("nombre de `interface`")?;
        let mut methods: Vec<Func> = vec![];
        self.lines(|p| {
            if !p.eat("fn") {
                return Err(p
                    .unexpected("`fn`")
                    .help("una `interface` dice qué funciones debe tener un tipo"));
            }
            let name = p.name("nombre de función")?;
            if methods.iter().any(|m| m.name.text == name.text) {
                return Err(Diag::error(format!("`{}` ya está definido", name.text), name.span));
            }
            p.expect("(")?;
            let this = p.this()?;
            if this == SelfKind::None {
                return Err(p
                    .unexpected("`self`")
                    .help("usa `self` para leer el objeto o `var self` para cambiarlo"));
            }
            let params = p.params()?;
            let ret = p.ret()?;
            if p.at("{") {
                return Err(p.unexpected("el fin de la línea").help("su contenido lo pone cada `struct`"));
            }
            methods.push(Func {
                public,
                external: false,
                yields: false,
                private: false,
                name,
                generics: vec![],
                this,
                params,
                ret,
                body: vec![],
            });
            Ok(())
        })?;
        Ok(Interface { public, name, methods })
    }

    /// El `self` o `var self` con que empiezan los parámetros, y su coma.
    fn this(&mut self) -> Res<SelfKind> {
        let mut this = SelfKind::None;
        if self.eat("var") {
            self.expect("self")?;
            this = SelfKind::Change;
        } else if self.eat("self") {
            this = SelfKind::Read;
        }
        if this != SelfKind::None && !self.at(")") {
            self.expect(",")?;
        }
        Ok(this)
    }

    fn func(&mut self, public: bool, method: bool) -> Res<Func> {
        let name = self.name("nombre de función")?;
        let generics = self.generics()?;
        self.expect("(")?;
        let start = self.span();
        let this = self.this()?;
        if this != SelfKind::None && !method {
            return Err(Diag::error("`self` solo existe en las funciones de un `struct`", start));
        }
        let params = self.params()?;
        let ret = self.ret()?;
        let outside = self.yields.replace(false);
        let body = self.block()?;
        let yields = std::mem::replace(&mut self.yields, outside) == Some(true);
        Ok(Func { public, external: false, yields, private: false, name, generics, this, params, ret, body })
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
                yields: false,
                private: false,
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
            let ty = self.ty()?;
            let default = if self.eat("=") { Some(self.expr()?) } else { None };
            params.push(Param { name, ty, default, private: false });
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
        let generics = self.generics()?;
        let mut s =
            Struct { public, name, generics, fields: vec![], methods: vec![], consts: vec![], columns: None };
        if self.eat_word("columns") {
            s.columns = Some(self.name("nombre de `struct`")?);
            if !self.at("{") {
                return Ok(s);
            }
        }
        self.lines(|p| {
            if p.member(public, &mut s.methods, &mut s.consts)? {
                return Ok(());
            }
            let private = p.at_word("private") && p.before_name() && p.eat_word("private");
            let name = p.name("nombre de campo")?;
            p.expect(":")?;
            let ty = p.ty()?;
            let default = if p.eat("=") { Some(p.expr()?) } else { None };
            s.fields.push(Param { name, ty, default, private });
            Ok(())
        })?;
        Ok(s)
    }

    /// Completa `struct Balas columns Bala`: una lista por cada campo, y las
    /// funciones para usarlas como si fuera una lista de `Bala`.
    fn columns(&mut self, m: &mut Module, i: usize, of: Name) -> Res<()> {
        let Some(from) = m.structs.iter().find(|s| s.name.text == of.text) else {
            return Err(Diag::error(format!("no existe el `struct` `{}` en este archivo", of.text), of.span));
        };
        if from.fields.is_empty() || !from.generics.is_empty() || !m.structs[i].generics.is_empty() {
            let msg = "`columns` necesita un `struct` con campos y sin tipos por elegir";
            return Err(Diag::error(msg, of.span));
        }
        let (item, one) = (of.text, from.fields[0].name.text);
        let each = |f: &dyn Fn(&str) -> String, sep: &str| {
            from.fields.iter().map(|p| f(p.name.text)).collect::<Vec<_>>().join(sep)
        };
        let code = format!(
            "{{ fn count(self) -> int {{ return len(self.{one}) }}
fn push(var self, item: {item}) {{\n{}\n}}
fn get(self, i: int) -> {item} {{ return {item}({}) }}
fn set(var self, i: int, item: {item}) {{\n{}\n}}
fn remove(var self, i: int) -> {item} {{ return {item}({}) }}
fn swap_remove(var self, i: int) {{\nlet last = self.count() - 1\n{}\n}}
fn clear(var self) {{\n{}\n}} }}",
            each(&|n| format!("self.{n}.push(item.{n})"), "\n"),
            each(&|n| format!("{n}: self.{n}[i]"), ", "),
            each(&|n| format!("self.{n}[i] = item.{n}"), "\n"),
            each(&|n| format!("{n}: self.{n}.remove(i)"), ", "),
            each(&|n| format!("self.{n}[i] = self.{n}[last]\nself.{n}.pop()"), "\n"),
            each(&|n| format!("self.{n} = []"), "\n"),
        );
        let mut toks = crate::lexer::lex(code.leak(), of.span.file as usize)?;
        toks.iter_mut().for_each(|t| t.span = of.span);
        let mut p =
            Parser { toks, pos: 0, depth: 0, needs: [false; 2], tuples: false, prefix: None, yields: None };
        let empty = |span| Expr { kind: ExprKind::List(vec![]), span };
        let fields: Vec<Param> = from
            .fields
            .iter()
            .map(|p| Param {
                name: p.name,
                ty: Type::List(Box::new(p.ty.clone())),
                default: Some(empty(p.name.span)),
                private: p.private,
            })
            .collect();
        let s = &mut m.structs[i];
        s.fields.splice(0..0, fields);
        p.lines(|p| p.member(s.public, &mut s.methods, &mut s.consts).map(|_| ()))
    }

    /// Una función o un valor fijo dentro de un `struct` o `enum`.
    fn member(&mut self, public: bool, methods: &mut Vec<Func>, consts: &mut Vec<Const>) -> Res<bool> {
        if self.at("pub") {
            let msg = "aquí no se usa `pub`: basta con ponerlo en el `struct`";
            return Err(Diag::error(msg, self.span()));
        }
        let private = self.at_word("private") && matches!(self.after(), Some(Tok::Sym("fn" | "let")));
        if private {
            self.next();
        }
        if self.at("let") {
            consts.push(self.constant(public && !private)?);
            return Ok(true);
        }
        if self.eat("fn") {
            let mut f = self.func(public, true)?;
            f.private = private;
            methods.push(f);
            return Ok(true);
        }
        Ok(false)
    }

    fn enumeration(&mut self, public: bool) -> Res<Enum> {
        let name = self.name("nombre de `enum`")?;
        let generics = self.generics()?;
        let mut cases = vec![];
        let (mut methods, mut consts) = (vec![], vec![]);
        self.lines(|p| {
            if p.member(public, &mut methods, &mut consts)? {
                return Ok(());
            }
            let name = p.name("nombre de caso")?;
            let mut data = vec![];
            if p.eat("(") {
                while !p.eat(")") {
                    let name = p.name("nombre de dato")?;
                    p.expect(":")?;
                    data.push(Param { name, ty: p.ty()?, default: None, private: false });
                    if !p.eat(",") && !p.at(")") {
                        return Err(p.unexpected("`,` o `)`"));
                    }
                }
            }
            cases.push((name, data));
            Ok(())
        })?;
        Ok(Enum { public, name, generics, cases, methods, consts })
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
                // Una tupla, o una función opcional: `(fn(int) -> int)?`.
                let start = p.prev_span();
                let mut t = p.ty()?;
                if p.at(",") {
                    let mut all = vec![t];
                    while p.eat(",") && !p.at(")") {
                        all.push(p.ty()?);
                    }
                    p.tuples = true;
                    t = Type::Tuple(all, start.to(p.span()));
                }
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
            } else if first.text == "array" && p.at("[") {
                p.next();
                let inner = p.ty()?;
                p.expect(",")?;
                let span = p.span();
                let size = match *p.tok() {
                    Tok::Int(n) if (1..=1 << 20).contains(&n) => n as usize,
                    _ => {
                        return Err(Diag::error("aquí va cuántos valores lleva, entre 1 y un millón", span)
                            .help("por ejemplo `array[float, 16]`"))
                    }
                };
                p.next();
                p.expect("]")?;
                Type::Array(Box::new(inner), size)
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
            let mut out: Block = p.prefix.take().into_iter().collect();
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
        // Lo más común es una línea que empieza con el nombre de algo.
        if matches!(self.tok(), Tok::Ident(_))
            && !matches!(self.after(), Some(Tok::Sym(":")))
            && !self.at_when()
        {
            let kind = self.simple()?;
            return Ok(Stmt { kind, span: start.to(self.prev_span()) });
        }
        self.reserved()?;
        // `afuera: for ...`
        let mut label = None;
        if matches!(self.tok(), Tok::Ident(_)) && self.after() == Some(&Tok::Sym(":")) {
            if let Some(Tok::Sym("for" | "while")) = self.toks.get(self.pos + 2).map(|t| &t.tok) {
                label = Some(self.name("nombre de ciclo")?);
                self.next();
            }
        }
        let kind = if self.eat("if") {
            self.if_rest()?
        } else if self.eat("while") {
            let cond = self.cond()?;
            StmtKind::While { cond, body: self.block()?, label }
        } else if self.eat("for") {
            self.for_rest(label)?
        } else if self.at("{") {
            StmtKind::Block(self.block()?)
        } else if self.eat("defer") {
            let body = if self.at("{") { self.block()? } else { vec![self.stmt()?] };
            StmtKind::Defer(body)
        } else if self.eat("yield") {
            match &mut self.yields {
                Some(y) => *y = true,
                None => {
                    return Err(Diag::error("`yield` solo se usa dentro de una función con nombre", start)
                        .help("por ejemplo `fn contar() -> fn() -> int? { yield 1 }`"))
                }
            }
            StmtKind::Yield(self.expr()?)
        } else if self.at_when() {
            StmtKind::Block(self.when_stmt()?)
        } else if self.eat("unsafe") {
            StmtKind::Unsafe(self.block()?)
        } else if self.eat("match") {
            self.match_rest()?
        } else {
            self.simple()?
        };
        Ok(Stmt { kind, span: start.to(self.prev_span()) })
    }

    fn for_rest(&mut self, label: Option<Name>) -> Res<StmtKind> {
        let mut unpack = [None, None];
        let start = self.span();
        let name = if self.eat("(") {
            unpack[0] = Some(self.name_list(")")?);
            Name { text: "_", span: start.to(self.prev_span()) }
        } else {
            self.name("nombre de variable")?
        };
        let mut second = None;
        if self.eat(",") {
            if self.eat("(") {
                unpack[1] = Some(self.name_list(")")?);
                second = Some(Name { text: "_", span: self.prev_span() });
            } else {
                second = Some(self.name("nombre de variable")?);
            }
        }
        self.expect("in")?;
        let from = self.expr()?;
        let inclusive = self.at("..=");
        let iter = if self.eat("..") || self.eat("..=") {
            let to = self.expr()?;
            let step = if self.eat_word("step") { Some(self.expr()?) } else { None };
            Iter::Range { from, to, step, inclusive }
        } else {
            Iter::Each(from)
        };
        Ok(StmtKind::For(Box::new(For { name, second, unpack, label, iter, body: self.block()? })))
    }

    /// Los nombres de `(a, b)` o `{x, y}`, después del signo que abre.
    fn name_list(&mut self, close: &str) -> Res<Vec<Name>> {
        let mut out = vec![];
        while !self.eat(close) {
            out.push(self.name("nombre de variable")?);
            if !self.eat(",") && !self.at(close) {
                return Err(self.unexpected(&format!("`,` o `{close}`")));
            }
        }
        if out.is_empty() {
            return Err(Diag::error("faltan los nombres", self.prev_span()));
        }
        Ok(out)
    }

    /// `when debug { ... } else { ... }` dentro de una función.
    fn when_stmt(&mut self) -> Res<Block> {
        self.next();
        let ok = self.when_cond()?;
        let first = self.block()?;
        let mark = self.pos;
        self.skip_lines();
        let mut other = vec![];
        if self.eat("else") {
            other = self.block()?;
        } else {
            self.pos = mark;
        }
        Ok(if ok { first } else { other })
    }

    fn simple(&mut self) -> Res<StmtKind> {
        if let Tok::Ident(_) = self.tok() {
            return self.assignment();
        }
        if self.at("let") || self.at("var") {
            let mutable = self.at("var");
            self.next();
            for (open, close) in [("(", ")"), ("{", "}")] {
                if self.eat(open) {
                    let names = self.name_list(close)?;
                    self.expect("=")?;
                    let by_field = open == "{";
                    return Ok(StmtKind::Unpack { names, by_field, mutable, value: self.expr()? });
                }
            }
            let name = self.name("nombre de variable")?;
            let ty = if self.eat(":") { Some(self.ty()?) } else { None };
            self.expect("=")?;
            return Ok(StmtKind::Let { name, mutable, ty, value: self.expr()? });
        }
        if self.eat("return") {
            let done = matches!(self.tok(), Tok::Newline | Tok::Eof | Tok::Sym("}"));
            return Ok(StmtKind::Return(if done { None } else { Some(self.expr()?) }));
        }
        if self.at("break") || self.at("continue") {
            let stops = self.at("break");
            self.next();
            let label =
                if let Tok::Ident(_) = self.tok() { Some(self.name("nombre de ciclo")?) } else { None };
            return Ok(if stops { StmtKind::Break(label) } else { StmtKind::Continue(label) });
        }
        if self.eat("assert") {
            return Ok(StmtKind::Assert(self.expr()?));
        }
        for word in ["elif", "else"] {
            if self.at(word) {
                return Err(Diag::error(format!("este `{word}` no sigue a ningún `if`"), self.span()));
            }
        }
        self.assignment()
    }

    fn assignment(&mut self) -> Res<StmtKind> {
        let target = self.expr()?;
        let op = match self.tok() {
            Tok::Sym("=") => None,
            Tok::Sym("+=") => Some(BinOp::Add),
            Tok::Sym("-=") => Some(BinOp::Sub),
            Tok::Sym("*=") => Some(BinOp::Mul),
            Tok::Sym("/=") => Some(BinOp::Div),
            Tok::Sym("%=") => Some(BinOp::Rem),
            Tok::Sym("&=") => Some(BinOp::BitAnd),
            Tok::Sym("|=") => Some(BinOp::BitOr),
            Tok::Sym("^=") => Some(BinOp::BitXor),
            Tok::Sym("<<=") => Some(BinOp::Shl),
            Tok::Sym(">>=") => Some(BinOp::Shr),
            Tok::Sym("??=") => Some(BinOp::Default),
            _ => return Ok(StmtKind::Expr(target)),
        };
        self.next();
        Ok(StmtKind::Assign { target, op, value: self.expr()? })
    }

    fn cond(&mut self) -> Res<Cond> {
        if self.eat("let") {
            for (open, close) in [("(", ")"), ("{", "}")] {
                let span = self.span();
                if !self.eat(open) {
                    continue;
                }
                let names = self.name_list(close)?;
                self.expect("=")?;
                let from = self.expr()?;
                let value = Expr { kind: ExprKind::Var("?parts"), span };
                let kind = StmtKind::Unpack { names, by_field: open == "{", mutable: false, value };
                self.prefix = Some(Stmt { kind, span });
                return Ok(Cond::Let(Name { text: "?parts", span }, from));
            }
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
            let mut patterns = vec![p.pattern()?];
            while p.eat(",") {
                p.skip_lines();
                patterns.push(p.pattern()?);
            }
            let guard = if p.eat("if") { Some(p.expr()?) } else { None };
            let span = start.to(p.prev_span());
            arms.push(Arm { patterns, guard, span, body: p.arm_body()? });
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
            ExprKind::Int(n) if self.at("..") || self.at("..=") => {
                let inclusive = self.at("..=");
                self.next();
                let last = self.unary(COMPARE_LEVEL)?;
                let ExprKind::Int(to) = last.kind else {
                    return Err(Diag::error("un rango de `match` lleva dos números", last.span));
                };
                let to = if inclusive { Some(to) } else { to.checked_sub(1) };
                match to.filter(|to| *to >= n) {
                    Some(to) => Ok(Pattern::Range(n, to)),
                    None => Err(Diag::error("este rango está vacío", e.span.to(last.span))),
                }
            }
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
                // `a ?? b ?? c` prueba uno por uno: `a ?? (b ?? c)`.
                let right = p.binary(level + u8::from(op != BinOp::Default))?;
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
        if self.eat("~") {
            let e = self.deeper(|p| p.unary(u8::MAX))?;
            let span = start.to(e.span);
            return Ok(Expr { kind: ExprKind::Flip(Box::new(e)), span });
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
            // Casi siempre no sigue nada.
            match self.tok() {
                Tok::Newline => {}
                Tok::Sym(s) if matches!(s.as_bytes()[0], b'.' | b'?' | b'[' | b'(') => {}
                _ => return Ok(e),
            }
            // Una línea que empieza con `.` continúa la anterior.
            if *self.tok() == Tok::Newline && matches!(self.after(), Some(Tok::Sym("." | "?."))) {
                self.next();
            }
            let start = e.span;
            let kind = if self.at("?.") {
                // Lo que sigue se aplica solo si hay valor.
                self.toks[self.pos].tok = Tok::Sym(".");
                let base = Expr { kind: ExprKind::Var("?"), span: start };
                let rest = self.deeper(|p| p.postfix(base))?;
                ExprKind::Chain(Box::new(e), Box::new(rest))
            } else if self.eat(".") {
                let span = self.span();
                let name = match *self.tok() {
                    // `par.0`
                    Tok::Int(n) if n < 8 => {
                        self.next();
                        Name { text: TUPLE_FIELDS[n as usize], span }
                    }
                    _ => self.name("nombre de campo o función")?,
                };
                if self.eat("(") {
                    self.needs[0] |= LIST_FUNCTIONS.contains(&name.text);
                    self.needs[1] |= TEXT_FUNCTIONS.contains(&name.text);
                    ExprKind::Method(Box::new(e), name, self.args()?)
                } else {
                    ExprKind::Field(Box::new(e), name)
                }
            } else if self.eat("[") {
                let mut index = vec![self.expr()?];
                while self.eat(",") {
                    index.push(self.expr()?);
                }
                self.expect("]")?;
                ExprKind::Index(Box::new(e), index)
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
    /// `0; 100]` es una lista con un valor repetido.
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
            } else if items.is_empty() && pairs.is_empty() && self.eat(";") {
                let count = self.expr()?;
                self.expect("]")?;
                return Ok(ExprKind::Repeat(Box::new(first), Box::new(count)));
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
                Tok::Int(_)
                | Tok::Ident(_)
                | Tok::Sym("," | ":" | "." | "?" | "fn" | "->" | "or" | "none") => {}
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
        let outside = self.yields.take();
        let body = if self.at("{") {
            ClosureBody::Block(self.block()?)
        } else {
            ClosureBody::Expr(Box::new(self.expr()?))
        };
        self.yields = outside;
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
                            let mut p = Parser {
                                toks,
                                pos: 0,
                                depth: self.depth + 1,
                                needs: [false; 2],
                                tuples: false,
                                prefix: None,
                                yields: None,
                            };
                            let e = p.expr()?;
                            (0..2).for_each(|i| self.needs[i] |= p.needs[i]);
                            self.tuples |= p.tuples;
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
            Tok::Sym("if") => {
                self.next();
                self.if_value()?
            }
            Tok::Sym("match") => {
                self.next();
                // Un caso de `match` usado como valor no puede entregar valores de a uno.
                let outside = self.yields.take();
                let kind = self.match_rest()?;
                self.yields = outside;
                ExprKind::Match(Box::new(Stmt { kind, span: start.to(self.prev_span()) }))
            }
            Tok::Sym("(") => {
                self.next();
                let e = self.expr()?;
                if self.at(",") {
                    let mut all = vec![e];
                    while self.eat(",") && !self.at(")") {
                        all.push(self.expr()?);
                    }
                    self.expect(")")?;
                    let span = start.to(self.prev_span());
                    if all.len() > TUPLE_FIELDS.len() {
                        return Err(Diag::error("una tupla lleva hasta 8 valores", span)
                            .help("con tantos conviene un `struct`, que les da nombre"));
                    }
                    return self.end_tuple(all, span);
                }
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
                let d = self.unexpected("un valor");
                return Err(match self.tok() {
                    Tok::Sym("&") => d.help("para unir condiciones usa `and`"),
                    Tok::Sym("|") => d.help("para unir condiciones usa `or`"),
                    _ => d,
                });
            }
        };
        Ok(Expr { kind, span: start.to(self.prev_span()) })
    }

    fn end_tuple(&mut self, all: Vec<Expr>, span: Span) -> Res<Expr> {
        Ok(match <[Expr; 1]>::try_from(all) {
            Ok([one]) => Expr { kind: one.kind, span },
            Err(all) => {
                self.tuples = true;
                Expr { kind: ExprKind::Tuple(all), span }
            }
        })
    }

    /// `if a { 1 } elif b { 2 } else { 3 }` usado como valor.
    fn if_value(&mut self) -> Res<ExprKind> {
        self.deeper(|p| {
            let outside = p.yields.take();
            let cond = p.cond()?;
            let then = p.block()?;
            // `else` puede empezar la línea siguiente.
            let mark = p.pos;
            p.skip_lines();
            let span = p.span();
            let other = if p.eat("elif") {
                let kind = p.if_value()?;
                vec![Stmt { kind: StmtKind::Expr(Expr { kind, span }), span }]
            } else if p.eat("else") {
                p.block()?
            } else {
                p.pos = mark;
                return Err(p
                    .unexpected("`else`")
                    .help("un `if` usado como valor necesita `else`, para tener siempre un valor"));
            };
            p.yields = outside;
            Ok(ExprKind::If(Box::new(cond), then, other))
        })
    }
}

/// Los nombres de los valores de una tupla.
pub static TUPLE_FIELDS: [&str; 8] = ["0", "1", "2", "3", "4", "5", "6", "7"];
