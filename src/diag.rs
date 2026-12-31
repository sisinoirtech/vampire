//! Mensajes de error y avisos que señalan el código fuente.

use std::sync::OnceLock;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Span {
    // En 32 bits, porque hay una posición en cada pieza del programa.
    pub file: u32,
    pub start: u32,
    pub end: u32,
}

impl Span {
    pub fn to(self, other: Span) -> Span {
        Span { end: other.end.max(self.end), ..self }
    }
}

#[derive(Clone, Debug)]
pub struct Diag {
    pub warning: bool,
    pub msg: String,
    pub span: Span,
    pub help: Option<String>,
}

impl Diag {
    pub fn error(msg: impl Into<String>, span: Span) -> Diag {
        Diag { warning: false, msg: msg.into(), span, help: None }
    }

    pub fn warning(msg: impl Into<String>, span: Span) -> Diag {
        Diag { warning: true, msg: msg.into(), span, help: None }
    }

    pub fn help(mut self, help: impl Into<String>) -> Diag {
        self.help = Some(help.into());
        self
    }
}

pub struct Source {
    pub name: String,
    pub text: &'static str,
    /// Comienzo de cada línea; se calcula solo si hay que mostrar una posición.
    line_starts: OnceLock<Vec<usize>>,
}

impl Source {
    pub fn new(name: String, text: &'static str) -> Source {
        Source { name, text, line_starts: OnceLock::new() }
    }

    fn line_starts(&self) -> &[usize] {
        self.line_starts.get_or_init(|| {
            let breaks = self.text.match_indices('\n').map(|(i, _)| i + 1);
            std::iter::once(0).chain(breaks).collect()
        })
    }

    /// Línea y columna, contadas desde 1.
    pub fn position(&self, offset: u32) -> (usize, usize) {
        let offset = offset as usize;
        let line = self.line_starts().partition_point(|&s| s <= offset);
        let start = self.line_starts()[line - 1];
        (line, self.text[start..offset].chars().count() + 1)
    }

    pub fn render(&self, d: &Diag) -> String {
        let (line, col) = self.position(d.span.start);
        let start = self.line_starts()[line - 1];
        let text = self.text[start..].lines().next().unwrap_or("");
        let from = (d.span.start as usize - start).min(text.len());
        let to = (d.span.end as usize - start).clamp(from, text.len());
        let width = text[from..to].chars().count().max(1);
        // Se conservan los tabuladores para que la marca quede alineada.
        let pad: String = text[..from].chars().map(|c| if c == '\t' { '\t' } else { ' ' }).collect();
        let num = line.to_string();
        let gutter = " ".repeat(num.len());
        let kind = if d.warning { "aviso" } else { "error" };
        let mut out = format!(
            "{kind}: {}\n{gutter}--> {}:{line}:{col}\n{gutter} |\n{num} | {text}\n{gutter} | {pad}{}\n",
            d.msg,
            self.name,
            "^".repeat(width)
        );
        if let Some(h) = &d.help {
            out.push_str(&format!("{gutter} = ayuda: {h}\n"));
        }
        out
    }

    /// El mismo mensaje como un objeto JSON, para editores y otras herramientas.
    pub fn json(&self, d: &Diag) -> String {
        let (line, column) = self.position(d.span.start);
        let (end_line, end_column) = self.position(d.span.end);
        let kind = if d.warning { "aviso" } else { "error" };
        let help = d.help.as_ref().map_or("null".into(), |h| quote(h));
        format!(
            "{{\"kind\":\"{kind}\",\"file\":{},\"line\":{line},\"column\":{column},\
             \"end_line\":{end_line},\"end_column\":{end_column},\"message\":{},\"help\":{help}}}",
            quote(&self.name),
            quote(&d.msg)
        )
    }
}

pub fn quote(s: &str) -> String {
    let mut out = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            c if c < ' ' => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}
