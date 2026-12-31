//! Convierte el texto del programa en piezas (tokens).

use crate::diag::{Diag, Span};

#[derive(Clone, Debug, PartialEq)]
pub enum Tok {
    /// Un nombre; apunta directo al texto del archivo.
    Ident(&'static str),
    Int(u64),
    Float(f64),
    Str(Vec<StrTok>),
    /// Una palabra clave o un signo.
    Sym(&'static str),
    /// `---`, el borde de la cabecera.
    Fence,
    Newline,
    Eof,
}

#[derive(Clone, Debug, PartialEq)]
pub enum StrTok {
    Lit(String),
    /// Las piezas entre `{` y `}`, terminadas en `Eof`.
    Code(Vec<Token>),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Token {
    pub tok: Tok,
    pub span: Span,
}

/// Crea una función que reconoce palabras fijas. Rust la convierte en
/// comparaciones directas, mucho más rápidas que buscar en una lista.
macro_rules! words {
    ($name:ident: $($word:literal)*) => {
        fn $name(word: &str) -> Option<&'static str> {
            match word {
                $($word => Some($word),)*
                _ => None,
            }
        }
    };
}

// Todas las palabras del lenguaje. Para cambiar una, cámbiala aquí y en el
// analizador, que las busca por su texto.
words!(keyword:
    "molly" "let" "var" "fn" "return" "true" "false" "none" "import" "pub" "use" "test" "assert"
    "if" "elif" "else" "match" "for" "in" "while" "break" "continue" "struct" "enum" "self" "and"
    "or" "not" "try" "extern" "unsafe"
);

// Palabras que nadie puede usar como nombre y que aún no tienen función.
words!(reserved: "sisi" "noir" "rex" "vampire" "module");

pub fn is_reserved(word: &str) -> bool {
    reserved(word).is_some()
}

fn mark(a: u8, b: u8) -> Option<&'static str> {
    Some(match (a, b) {
        (b'-', b'>') => "->",
        (b'=', b'=') => "==",
        (b'=', b'>') => "=>",
        (b'!', b'=') => "!=",
        (b'<', b'=') => "<=",
        (b'>', b'=') => ">=",
        (b'+', b'=') => "+=",
        (b'-', b'=') => "-=",
        (b'*', b'=') => "*=",
        (b'/', b'=') => "/=",
        (b'?', b'?') => "??",
        (b'.', b'.') => "..",
        (b'(', _) => "(",
        (b')', _) => ")",
        (b'[', _) => "[",
        (b']', _) => "]",
        (b'{', _) => "{",
        (b'}', _) => "}",
        (b',', _) => ",",
        (b':', _) => ":",
        (b'.', _) => ".",
        (b'?', _) => "?",
        (b'=', _) => "=",
        (b'<', _) => "<",
        (b'>', _) => ">",
        (b'+', _) => "+",
        (b'-', _) => "-",
        (b'*', _) => "*",
        (b'/', _) => "/",
        (b'%', _) => "%",
        _ => return None,
    })
}

const MAX_NESTING: usize = 32;

struct Lexer {
    src: &'static str,
    file: usize,
    pos: usize,
}

pub fn lex(src: &'static str, file: usize) -> Result<Vec<Token>, Diag> {
    let mut l = Lexer { src, file, pos: 0 };
    if src.starts_with('\u{feff}') {
        l.pos = 3;
    }
    l.file()
}

fn is_name(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

impl Lexer {
    fn byte(&self, ahead: usize) -> u8 {
        *self.src.as_bytes().get(self.pos + ahead).unwrap_or(&0)
    }

    fn peek(&self) -> Option<char> {
        match self.src.as_bytes().get(self.pos) {
            Some(b) if b.is_ascii() => Some(*b as char),
            Some(_) => self.src[self.pos..].chars().next(),
            None => None,
        }
    }

    fn skip_spaces(&mut self) {
        while matches!(self.byte(0), b' ' | b'\t' | b'\r') {
            self.pos += 1;
        }
    }

    fn skip_line(&mut self) {
        let rest = &self.src[self.pos..];
        self.pos += rest.find('\n').unwrap_or(rest.len());
    }

    /// Avanza por un nombre completo, letra por letra solo si no es ASCII.
    fn name(&mut self) -> &'static str {
        let start = self.pos;
        loop {
            while self.byte(0).is_ascii_alphanumeric() || self.byte(0) == b'_' {
                self.pos += 1;
            }
            match self.peek() {
                Some(c) if !c.is_ascii() && c.is_alphanumeric() => self.pos += c.len_utf8(),
                _ => return &self.src[start..self.pos],
            }
        }
    }

    fn span(&self, start: usize) -> Span {
        Span { file: self.file as u32, start: start as u32, end: self.pos as u32 }
    }

    fn take_while(&mut self, f: impl Fn(char) -> bool) -> &'static str {
        let start = self.pos;
        while let Some(c) = self.peek().filter(|c| f(*c)) {
            self.pos += c.len_utf8();
        }
        &self.src[start..self.pos]
    }

    /// Lee el archivo completo.
    fn file(&mut self) -> Result<Vec<Token>, Diag> {
        // En código normal hay una pieza cada tres o cuatro letras.
        let mut out: Vec<Token> = Vec::with_capacity(self.src.len() / 3 + 8);
        // Signos abiertos: dentro de ( ) y [ ] la línea continúa.
        let mut open: Vec<char> = Vec::new();
        let mut line_start = true;
        loop {
            self.skip_spaces();
            let start = self.pos;
            if self.byte(0) == b'/' && self.byte(1) == b'/' {
                self.skip_line();
                continue;
            }
            match self.peek() {
                Some('\n') => {
                    self.pos += 1;
                    if !line_start && !matches!(open.last(), Some('(' | '[')) {
                        out.push(Token { tok: Tok::Newline, span: self.span(start) });
                        line_start = true;
                    }
                    continue;
                }
                None => {
                    if !line_start {
                        out.push(Token { tok: Tok::Newline, span: self.span(start) });
                    }
                    out.push(Token { tok: Tok::Eof, span: self.span(start) });
                    return Ok(out);
                }
                Some(_) => {}
            }
            if line_start && self.is_fence() {
                self.pos += 3;
                line_start = false;
                out.push(Token { tok: Tok::Fence, span: self.span(start) });
                continue;
            }
            line_start = false;
            let t = self.token(0)?;
            match t.tok {
                Tok::Sym("(") => open.push('('),
                Tok::Sym("[") => open.push('['),
                Tok::Sym("{") => open.push('{'),
                Tok::Sym(")" | "]" | "}") => {
                    open.pop();
                }
                _ => {}
            }
            out.push(t);
        }
    }

    fn is_fence(&self) -> bool {
        let rest = &self.src[self.pos..];
        rest.starts_with("---") && rest.lines().next().is_some_and(|l| l.trim_end() == "---")
    }

    /// Lee una pieza. `nesting` es mayor que 0 dentro de `"{...}"`.
    fn token(&mut self, nesting: usize) -> Result<Token, Diag> {
        let start = self.pos;
        let c = self.peek().unwrap();
        let tok = if c.is_ascii_alphabetic() || c.is_alphabetic() || c == '_' {
            let word = self.name();
            match keyword(word).or_else(|| reserved(word)) {
                Some(k) => Tok::Sym(k),
                None => Tok::Ident(word),
            }
        } else if c.is_ascii_digit() {
            self.number()?
        } else if c == '"' {
            self.pos += 1;
            self.string(start, nesting)?
        } else if let Some(m) = mark(self.byte(0), self.byte(1)) {
            self.pos += m.len();
            Tok::Sym(m)
        } else {
            self.pos += c.len_utf8();
            let d = Diag::error(format!("no se esperaba el signo `{c}`"), self.span(start));
            return Err(match c {
                '&' => d.help("para unir condiciones usa `and`"),
                '|' => d.help("para unir condiciones usa `or`"),
                '!' => d.help("para negar una condición usa `not`"),
                ';' => d.help("cada instrucción termina con el fin de la línea"),
                '\'' => d.help("los textos van entre comillas dobles"),
                '#' => d.help("los comentarios empiezan con `//`"),
                _ => d,
            });
        };
        Ok(Token { tok, span: self.span(start) })
    }

    fn number(&mut self) -> Result<Tok, Diag> {
        let start = self.pos;
        let digits = |c: char| c.is_ascii_digit() || c == '_';
        self.take_while(digits);
        let mut float = false;
        let after = |s: &Self, n: usize| s.src[s.pos..].chars().nth(n);
        if self.peek() == Some('.') && after(self, 1).is_some_and(|c| c.is_ascii_digit()) {
            float = true;
            self.pos += 1;
            self.take_while(digits);
        }
        if matches!(self.peek(), Some('e' | 'E')) {
            let sign = matches!(after(self, 1), Some('+' | '-')) as usize;
            if after(self, 1 + sign).is_some_and(|c| c.is_ascii_digit()) {
                float = true;
                self.pos += 1 + sign;
                self.take_while(digits);
            }
        }
        if self.peek().is_some_and(is_name) {
            self.take_while(is_name);
            return Err(Diag::error("este número no es válido", self.span(start)));
        }
        let text = self.src[start..self.pos].replace('_', "");
        let big = |s: &Self| Diag::error("este número es demasiado grande", s.span(start));
        if float {
            text.parse::<f64>().ok().filter(|v| v.is_finite()).map(Tok::Float).ok_or_else(|| big(self))
        } else {
            text.parse().map(Tok::Int).map_err(|_| big(self))
        }
    }

    fn string(&mut self, start: usize, nesting: usize) -> Result<Tok, Diag> {
        let mut parts = Vec::new();
        let mut lit = String::new();
        loop {
            // Lo común es un tramo largo sin nada especial.
            let plain = self.src.as_bytes()[self.pos..]
                .iter()
                .position(|b| matches!(b, b'"' | b'{' | b'\\' | b'\n'))
                .unwrap_or(self.src.len() - self.pos);
            lit.push_str(&self.src[self.pos..self.pos + plain]);
            self.pos += plain;
            let at = self.pos;
            let Some(c) = self.peek().filter(|c| *c != '\n') else {
                return Err(Diag::error("a este texto le falta la comilla de cierre", self.span(start)));
            };
            self.pos += c.len_utf8();
            match c {
                '"' => {
                    if !lit.is_empty() {
                        parts.push(StrTok::Lit(lit));
                    }
                    return Ok(Tok::Str(parts));
                }
                '{' => {
                    if !lit.is_empty() {
                        parts.push(StrTok::Lit(std::mem::take(&mut lit)));
                    }
                    parts.push(StrTok::Code(self.interpolation(at, nesting + 1)?));
                }
                _ => lit.push(self.escape(at)?),
            }
        }
    }

    fn interpolation(&mut self, at: usize, nesting: usize) -> Result<Vec<Token>, Diag> {
        if nesting > MAX_NESTING {
            return Err(Diag::error("hay demasiados textos dentro de otros", self.span(at)));
        }
        let mut code = Vec::new();
        loop {
            self.take_while(|c| c == ' ');
            let comment = self.src[self.pos..].starts_with("//");
            match self.peek().filter(|_| !comment) {
                None | Some('\n') => {
                    return Err(Diag::error("falta cerrar esta llave con `}`", self.span(at)));
                }
                Some('}') if code.is_empty() => {
                    self.pos += 1;
                    return Err(Diag::error("no hay nada entre `{` y `}`", self.span(at))
                        .help("para escribir una llave usa `\\{`"));
                }
                Some('}') => {
                    code.push(Token { tok: Tok::Eof, span: self.span(self.pos) });
                    self.pos += 1;
                    return Ok(code);
                }
                Some(_) => code.push(self.token(nesting)?),
            }
        }
    }

    fn escape(&mut self, at: usize) -> Result<char, Diag> {
        let c = self.peek().filter(|c| *c != '\n').unwrap_or(' ');
        if self.peek() == Some(c) {
            self.pos += c.len_utf8();
        }
        Ok(match c {
            'n' => '\n',
            't' => '\t',
            'r' => '\r',
            '"' | '\\' | '{' | '}' => c,
            'u' if self.peek() == Some('{') => {
                self.pos += 1;
                let hex = self.take_while(|c| c.is_ascii_hexdigit()).to_string();
                let closed = self.peek() == Some('}');
                if closed {
                    self.pos += 1;
                }
                match u32::from_str_radix(&hex, 16).ok().and_then(char::from_u32) {
                    Some(c) if closed => c,
                    _ => return Err(Diag::error("este código de carácter no es válido", self.span(at))),
                }
            }
            _ => {
                return Err(Diag::error("esta combinación con `\\` no existe", self.span(at))
                    .help("las válidas son \\n \\t \\r \\\" \\\\ \\{ \\} y \\u{1F987}"))
            }
        })
    }
}
