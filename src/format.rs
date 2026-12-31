//! `vampire format`: ordena los espacios y las sangrías sin cambiar lo que hace
//! el código. Respeta los saltos de línea de quien lo escribió.

/// Una pieza de una línea, y los espacios que tenía antes.
struct Piece<'a> {
    text: &'a str,
    gap: usize,
    kind: Kind,
}

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Word,
    Number,
    Text,
    Sign,
    Comment,
}

const SIGNS: &[&str] = &[
    "..=", "<<=", ">>=", "??=", "->", "=>", "==", "!=", "<=", ">=", "+=", "-=", "*=", "/=", "%=", "|=", "&=",
    "^=", "??", "?.", "..", "<<", ">>",
];
/// Las que van siempre con un espacio a cada lado.
const BINARY: &[&str] = &[
    "<<=", ">>=", "??=", "->", "=>", "==", "!=", "<=", ">=", "+=", "-=", "*=", "/=", "%=", "|=", "&=", "^=",
    "??", "<<", ">>", "=", "+", "*", "/", "%", "<", ">", "|", "&", "^",
];
/// Después de estas palabras empieza un valor: un `-` es de un número negativo.
const BEFORE_VALUE: &[&str] = &[
    "return", "in", "and", "or", "not", "if", "elif", "else", "while", "match", "yield", "try", "for", "let",
    "var", "defer",
];

/// El código ordenado.
pub fn format(source: &str) -> String {
    let mut out = String::with_capacity(source.len());
    // De cada cosa abierta, cuántas sangrías tenía la línea donde se abrió.
    let mut open: Vec<usize> = vec![];
    let mut inside_text = false;
    let mut blank = false;
    let mut carry = false;
    for raw in source.replace("\r\n", "\n").split('\n') {
        if inside_text {
            // Lo que va dentro de un texto de varias líneas no se toca.
            let Some(end) = raw.find("\"\"\"") else {
                out.push_str(raw);
                out.push('\n');
                continue;
            };
            let rest = &raw[end + 3..];
            out.push_str(&raw[..end + 3]);
            let (pieces, more) = split(rest);
            inside_text = more;
            let level = open.last().map_or(0, |l| l + 1);
            pieces.iter().for_each(|p| count(p, &mut open, level));
            write(&mut out, &pieces, Some("\"\"\""));
            carry = false;
            out.push('\n');
            continue;
        }
        let line = raw.trim();
        if line.is_empty() {
            blank = !out.is_empty();
            continue;
        }
        let (pieces, more) = split(line);
        // Las que cierran al comienzo van a la altura de quien las abrió.
        let mut depth = open.last().map_or(0, |l| l + 1);
        let mut left = open.len();
        for p in &pieces {
            if p.kind != Kind::Sign || !matches!(p.text, "}" | ")" | "]") {
                break;
            }
            left = left.saturating_sub(1);
            depth = open.get(left).copied().unwrap_or(0);
        }
        let first = &pieces[0];
        let closes = first.kind == Kind::Sign && matches!(first.text, "}" | ")" | "]");
        let follows = carry
            || (first.kind == Kind::Sign && matches!(first.text, "." | "?." | "+" | "*" | "/" | "??" | "|"))
            || (first.kind == Kind::Word && matches!(first.text, "and" | "or"))
            // Un `else` que sigue un valor de la línea anterior.
            || (first.kind == Kind::Word
                && matches!(first.text, "elif" | "else")
                && raw.len() - raw.trim_start().len() > depth * 4);
        // Una línea vacía separa, pero no al abrir ni al cerrar.
        if blank && !closes && !out.trim_end().ends_with('{') {
            out.push('\n');
        }
        blank = false;
        let steps = depth + usize::from(follows && !closes);
        (0..steps * 4).for_each(|_| out.push(' '));
        write(&mut out, &pieces, None);
        out.push('\n');
        pieces.iter().for_each(|p| count(p, &mut open, steps));
        inside_text = more;
        // Una línea que termina en un signo sigue en la próxima.
        let last = pieces.iter().rfind(|p| p.kind != Kind::Comment);
        carry = last.is_some_and(|p| {
            (p.kind == Kind::Sign && BINARY.contains(&p.text) && p.text != ">")
                || matches!(p.text, "and" | "or")
        });
    }
    out
}

fn count(p: &Piece, open: &mut Vec<usize>, level: usize) {
    if p.kind != Kind::Sign {
        return;
    }
    match p.text {
        "{" | "(" | "[" => open.push(level),
        "}" | ")" | "]" => drop(open.pop()),
        _ => {}
    }
}

/// Separa una línea en piezas. `true` si termina dentro de un texto de varias
/// líneas.
fn split(line: &str) -> (Vec<Piece<'_>>, bool) {
    let b = line.as_bytes();
    let (mut pieces, mut i) = (vec![], 0);
    while i < b.len() {
        let start = i;
        while i < b.len() && (b[i] == b' ' || b[i] == b'\t') {
            i += 1;
        }
        let gap = i - start;
        if i == b.len() {
            break;
        }
        let from = i;
        let rest = &line[i..];
        let kind;
        if rest.starts_with("//") {
            (i, kind) = (b.len(), Kind::Comment);
        } else if let Some(inner) = rest.strip_prefix("\"\"\"") {
            kind = Kind::Text;
            match inner.find("\"\"\"") {
                Some(n) => i += n + 6,
                None => {
                    pieces.push(Piece { text: rest, gap, kind });
                    return (pieces, true);
                }
            }
        } else if b[i] == b'"' {
            (i, kind) = (end_of_text(b, i), Kind::Text);
        } else if b[i].is_ascii_digit() {
            kind = Kind::Number;
            while i < b.len()
                && (b[i].is_ascii_alphanumeric() || b[i] == b'_' || is_point(b, i) || is_power(b, from, i))
            {
                i += 1;
            }
        } else if b[i].is_ascii_alphabetic() || b[i] == b'_' || b[i] >= 0x80 {
            kind = Kind::Word;
            while i < b.len() && (b[i].is_ascii_alphanumeric() || b[i] == b'_' || b[i] >= 0x80) {
                i += 1;
            }
        } else {
            kind = Kind::Sign;
            i += match rest {
                _ if rest.starts_with("---") => 3,
                _ => SIGNS.iter().find(|s| rest.starts_with(**s)).map_or(1, |s| s.len()),
            };
        }
        pieces.push(Piece { text: &line[from..i], gap, kind });
    }
    (pieces, false)
}

/// El punto de `1.5`, pero no los de `1..5` ni el de `1.max(2)`.
fn is_point(b: &[u8], i: usize) -> bool {
    b[i] == b'.' && b.get(i + 1).is_some_and(u8::is_ascii_digit) && b[i - 1] != b'.'
}

/// El signo de `1e-5`.
fn is_power(b: &[u8], from: usize, i: usize) -> bool {
    matches!(b[i], b'-' | b'+')
        && matches!(b[i - 1], b'e' | b'E')
        && !b[from..].starts_with(b"0x")
        && b.get(i + 1).is_some_and(u8::is_ascii_digit)
}

/// Dónde termina un texto, contando los textos dentro de sus `{ }`.
fn end_of_text(b: &[u8], start: usize) -> usize {
    let mut i = start + 1;
    let mut depth = 0;
    while i < b.len() {
        match b[i] {
            b'\\' if depth == 0 => i += 1,
            b'"' if depth == 0 => return i + 1,
            b'"' => {
                i = end_of_text(b, i);
                continue;
            }
            b'{' => depth += 1,
            b'}' if depth > 0 => depth -= 1,
            _ => {}
        }
        i += 1;
    }
    b.len()
}

fn write(out: &mut String, pieces: &[Piece], before: Option<&str>) {
    let mut last: Option<(&str, Kind)> = before.map(|t| (t, Kind::Text));
    // Si el signo anterior era de un número negativo.
    let mut unary = false;
    for (i, p) in pieces.iter().enumerate() {
        let next_unary = p.kind == Kind::Sign
            && matches!(p.text, "-" | "~" | "&" | "*")
            && last.map_or(true, |(t, k)| match k {
                Kind::Sign => !matches!(t, ")" | "]" | "}" | "?"),
                // `step -1` y `step - 1` son cosas distintas: manda cómo está escrito.
                Kind::Word if t == "step" => {
                    p.text == "-" && p.gap > 0 && pieces.get(i + 1).is_some_and(|n| n.gap == 0)
                }
                Kind::Word => BEFORE_VALUE.contains(&t),
                _ => false,
            });
        if let Some((t, k)) = last {
            let gap = match p.kind {
                // Los comentarios al lado del código conservan su columna.
                Kind::Comment => p.gap.max(1),
                _ => usize::from(space(t, k, unary, p, next_unary)),
            };
            if i > 0 || before.is_some() {
                (0..gap).for_each(|_| out.push(' '));
            }
        }
        out.push_str(p.text.trim_end());
        unary = next_unary;
        last = Some((p.text, p.kind));
    }
}

/// Si va un espacio entre dos piezas.
fn space(a: &str, kind: Kind, unary: bool, p: &Piece, p_unary: bool) -> bool {
    let b = p.text;
    let sign = kind == Kind::Sign;
    let b_sign = p.kind == Kind::Sign;
    if unary {
        return false;
    }
    if sign && matches!(a, "(" | "[" | "." | "?." | ".." | "..=") {
        return false;
    }
    if b_sign && matches!(b, ")" | "]" | "," | "." | "?." | ".." | "..=" | ":" | "?") {
        return false;
    }
    if sign && a == "{" && b_sign && b == "}" {
        return false;
    }
    if (sign && matches!(a, "," | ":" | "{")) || (b_sign && matches!(b, "{" | "}")) {
        return true;
    }
    if (sign && (BINARY.contains(&a) || a == "-"))
        || (b_sign && !p_unary && (BINARY.contains(&b) || b == "-"))
    {
        return true;
    }
    p.gap > 0
}

#[cfg(test)]
mod tests {
    use super::format;
    use crate::lexer::{lex, StrTok, Tok, Token};

    /// Lo que dice el código, sin sus posiciones ni sus líneas.
    fn meaning(tokens: Vec<Token>) -> Vec<String> {
        let mut out = vec![];
        for t in tokens.into_iter().filter(|t| t.tok != Tok::Newline) {
            let Tok::Str(parts) = t.tok else {
                out.push(format!("{:?}", t.tok));
                continue;
            };
            for p in parts {
                match p {
                    StrTok::Lit(s) => out.push(s),
                    StrTok::Code(c) => out.extend(meaning(c)),
                }
            }
        }
        out
    }

    /// Ordenar no cambia lo que dice el código, y ordenar dos veces da lo mismo.
    #[test]
    fn keeps_the_meaning() {
        let mut todo = vec!["lib", "examples", "tests", "benches"]
            .into_iter()
            .map(Into::into)
            .collect::<Vec<std::path::PathBuf>>();
        let mut seen = 0;
        while let Some(p) = todo.pop() {
            if p.is_dir() {
                todo.extend(std::fs::read_dir(&p).unwrap().map(|e| e.unwrap().path()));
            } else if p.extension().is_some_and(|e| e == "vamp") {
                let Ok(text) = std::fs::read_to_string(&p) else { continue };
                let Ok(before) = lex(text.clone().leak(), 0) else { continue };
                let new = format(&text);
                let after =
                    lex(new.clone().leak(), 0).unwrap_or_else(|e| panic!("{}: {}", p.display(), e.msg));
                let (a, b) = (meaning(before), meaning(after));
                if let Some(i) = (0..a.len()).find(|i| b.get(*i) != Some(&a[*i])) {
                    panic!("cambia {}: {:?} por {:?}", p.display(), a[i], b.get(i));
                }
                assert_eq!(a.len(), b.len());
                assert!(new == format(&new), "no queda igual {}", p.display());
                seen += 1;
            }
        }
        assert!(seen > 100);
    }

    #[test]
    fn puts_order() {
        let ugly = "molly{\n  let a=[1,2 ,3]\n\n\n\n     if a[0]>-1 and not b{ print( \"{a[0]+1}\"  ) }\n   foo( (x)=>{\n x*2\n } )\n\n}\n\n";
        let good = "molly {\n    let a = [1, 2, 3]\n\n    if a[0] > -1 and not b { print(\"{a[0]+1}\") }\n    foo((x) => {\n        x * 2\n    })\n}\n";
        assert_eq!(format(ugly), good);
        assert_eq!(
            format("let t = \"\"\"\n   a  b\n  \"\"\"\nlet n = 1..5"),
            "let t = \"\"\"\n   a  b\n  \"\"\"\nlet n = 1..5\n"
        );
        assert_eq!(format("let x = a - -b * 2.5e-3 // hola"), "let x = a - -b * 2.5e-3 // hola\n");
    }
}
