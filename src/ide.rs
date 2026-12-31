//! Lo que usa el editor de código. `vampire lsp` conversa con cualquier editor
//! que entienda el protocolo LSP, y por cada pregunta abre un `vampire ask`: así
//! una pregunta difícil no lo detiene y la memoria se devuelve entera.

use crate::check::ask::{self, Hint};
use crate::diag::{quote, Source};
use std::collections::HashMap;
use std::ffi::OsString;
use std::io::{BufRead, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{exit, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};

static ASKING: AtomicBool = AtomicBool::new(false);

/// Si este proceso está contestando una pregunta del editor.
pub fn is_asking() -> bool {
    ASKING.load(Ordering::Relaxed)
}

// ---- Una pregunta ----

fn is_word(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// Donde empieza y termina la palabra que toca una posición.
fn word_at(text: &str, at: usize) -> (usize, usize) {
    let start =
        text[..at].char_indices().rev().take_while(|(_, c)| is_word(*c)).last().map_or(at, |(i, _)| i);
    let end = at + text[at..].chars().take_while(|c| is_word(*c)).map(char::len_utf8).sum::<usize>();
    (start, end)
}

/// `vampire ask complete|hover|outline <archivo> <posición>`, con el texto en la
/// entrada. Contesta con JSON; no está en la ayuda porque es para `lsp`.
pub fn ask(args: Vec<OsString>) {
    ASKING.store(true, Ordering::Relaxed);
    let word = |i: usize| args.get(i).map(|a| a.to_string_lossy().into_owned()).unwrap_or_default();
    let (what, file) = (word(0), PathBuf::from(word(1)));
    let mut text = String::new();
    if std::io::stdin().read_to_string(&mut text).is_err() {
        exit(1);
    }
    let mut at = word(2).parse().unwrap_or(0).min(text.len());
    while !text.is_char_boundary(at) {
        at -= 1;
    }
    match what.as_str() {
        "complete" => println!("{}", complete(&file, &text, at)),
        "hover" => println!("{}", hover(&file, &text, at)),
        "outline" => println!("{}", outline(&file, text)),
        _ => exit(1),
    }
}

/// Revisa el archivo con la marca puesta en esa posición.
///
/// Mientras se escribe, la línea casi nunca está completa. Si así como está no se
/// entiende, se prueba a terminarla: cerrando lo abierto, llamando a la función o
/// dándole un valor a la variable.
fn hints(file: &Path, text: &str, at: usize) -> (Vec<Source>, Vec<Hint>) {
    let line = &text[text[..at].rfind('\n').map_or(0, |n| n + 1)..at];
    let mut open = vec![];
    let mut quoted = false;
    for c in line.chars() {
        match c {
            '"' => quoted = !quoted,
            '(' if !quoted => open.push(')'),
            '[' if !quoted => open.push(']'),
            '{' if !quoted => open.push('}'),
            ')' | ']' | '}' if !quoted => drop(open.pop()),
            _ => {}
        }
    }
    let close: String = open.iter().rev().collect();
    let rest = &text[at..];
    let next = &rest[rest.find('\n').unwrap_or(rest.len())..];
    let endings = [
        (String::new(), rest),
        (close.clone(), next),
        (format!("(){close}"), next),
        (" = 0".into(), next),
        (format!("{close} {{ }}"), next),
        (format!(" == 0 {{ }}{close}"), next),
    ];
    let mut sources = vec![];
    for (end, rest) in endings {
        let marked = format!("{}{}{end}{rest}", &text[..at], ask::MARK);
        sources = crate::analyze_with(file.into(), Some(marked.into_bytes()), false, true).0;
        let mut seen = std::collections::HashSet::new();
        let found: Vec<Hint> = ask::take().into_iter().filter(|h| seen.insert(h.name.clone())).collect();
        if !found.is_empty() {
            return (sources, found);
        }
    }
    (sources, vec![])
}

fn complete(file: &Path, text: &str, at: usize) -> String {
    let (start, _) = word_at(text, at);
    let line = &text[text[..at].rfind('\n').map_or(0, |n| n + 1)..at];
    let first = line.trim_start();
    // En la cabecera van bibliotecas y permisos.
    if first.starts_with("import ") {
        let all = crate::names::GROUPS.iter().flat_map(|g| g.1);
        let mut items: Vec<String> = all.map(|(n, _, about)| item(n, "module", about, "")).collect();
        let dir = file.parent().unwrap_or(Path::new(""));
        for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
            let p = e.path();
            if p.extension().is_some_and(|x| x == "vamp") && p.file_name() != file.file_name() {
                let name = p.file_stem().unwrap_or_default().to_string_lossy();
                items.push(item(&name, "module", "archivo del proyecto", ""));
            }
        }
        return format!("[{}]", items.join(","));
    }
    if first.starts_with("use ") {
        let all = crate::check::permissions();
        return format!(
            "[{}]",
            all.iter().map(|(n, about)| item(n, "module", about, "")).collect::<Vec<_>>().join(",")
        );
    }
    let (sources, found) = hints(file, text, at);
    let typed = text[start..at].to_lowercase();
    let fits = |h: &&Hint| h.name.to_lowercase().contains(&typed);
    let items = found.iter().filter(fits).map(|h| item(&h.name, h.kind, &h.detail, &comment(&sources, h.at)));
    format!("[{}]", items.collect::<Vec<_>>().join(","))
}

fn item(name: &str, kind: &str, detail: &str, about: &str) -> String {
    format!(
        "{{\"name\":{},\"kind\":\"{kind}\",\"detail\":{},\"about\":{}}}",
        quote(name),
        quote(detail),
        quote(about)
    )
}

/// El archivo y la posición de un nombre, según a qué texto apunta.
fn place<'a>(sources: &'a [Source], at: Option<&'static str>) -> Option<(&'a Source, usize)> {
    let p = at?.as_ptr() as usize;
    let inside =
        |s: &&Source| (s.text.as_ptr() as usize..s.text.as_ptr() as usize + s.text.len()).contains(&p);
    let s = sources.iter().find(inside)?;
    Some((s, p - s.text.as_ptr() as usize))
}

/// El comentario que va encima de donde se declaró algo.
pub fn comment(sources: &[Source], at: Option<&'static str>) -> String {
    place(sources, at).map_or(String::new(), |(s, at)| comment_over(s.text, at))
}

pub fn comment_over(text: &str, at: usize) -> String {
    let start = text[..at].rfind('\n').map_or(0, |n| n + 1);
    let mut lines: Vec<&str> = vec![];
    for l in text[..start].lines().rev() {
        let Some(rest) = l.trim_start().strip_prefix("//") else { break };
        lines.push(rest.strip_prefix(' ').unwrap_or(rest));
    }
    lines.reverse();
    // Un título de sección no describe lo que sigue.
    if lines.last().is_some_and(|l| l.starts_with("----")) {
        return String::new();
    }
    lines.join("\n")
}

fn hover(file: &Path, text: &str, at: usize) -> String {
    let (start, end) = word_at(text, at);
    if start == end {
        return "null".into();
    }
    let name = &text[start..end];
    // Una biblioteca importada.
    let line = &text[text[..start].rfind('\n').map_or(0, |n| n + 1)..start];
    if line.trim_start().starts_with("import ") {
        let known = crate::names::GROUPS.iter().flat_map(|g| g.1).find(|l| l.0 == name);
        let own = file.with_file_name(format!("{name}.vamp"));
        let path =
            if own.is_file() { own.display().to_string() } else { library_path(name).unwrap_or_default() };
        return answer(&format!("import {name}"), known.map_or("", |l| l.2), &path, 0, 0);
    }
    let (sources, found) = hints(file, text, end);
    if let Some(h) = found.iter().find(|h| h.name == name && h.kind != "keyword") {
        let about = comment(&sources, h.at);
        let (path, line, column) = match place(&sources, h.at) {
            Some((s, at)) => {
                // Lo de antes de la marca está en el mismo lugar; lo de después, corrido.
                let own = s.name == sources[0].name;
                let at = if own && at > end { at - ask::MARK.len() } else { at };
                let text = if own { text } else { s.text };
                let before = &text[..at.min(text.len())];
                let line_start = before.rfind('\n').map_or(0, |n| n + 1);
                let path = match Path::new(&s.name).strip_prefix(crate::LIBRARY_DIR) {
                    Ok(n) => library_path(&n.with_extension("").to_string_lossy()).unwrap_or_default(),
                    Err(_) => s.name.clone(),
                };
                (path, before.matches('\n').count(), before[line_start..].encode_utf16().count())
            }
            None => (String::new(), 0, 0),
        };
        return answer(&h.detail, &about, &path, line, column);
    }
    // El cursor puede estar justo donde se declara.
    let (sources, checked) = crate::analyze_with(file.into(), Some(text.as_bytes().to_vec()), true, true);
    let here = checked
        .outline
        .iter()
        .flatten()
        .find(|l| place(&sources, l.at).is_some_and(|(s, at)| s.name == sources[0].name && at == start));
    match here {
        Some(l) => {
            let line_start = text[..start].rfind('\n').map_or(0, |n| n + 1);
            let column = text[line_start..start].encode_utf16().count();
            answer(
                l.text.trim(),
                &comment_over(text, start),
                &sources[0].name,
                text[..start].matches('\n').count(),
                column,
            )
        }
        None => "null".into(),
    }
}

fn answer(detail: &str, about: &str, path: &str, line: usize, column: usize) -> String {
    format!(
        "{{\"detail\":{},\"about\":{},\"path\":{},\"line\":{line},\"column\":{column}}}",
        quote(detail),
        quote(about),
        quote(path)
    )
}

/// Una copia de una biblioteca, para que el editor la pueda mostrar.
fn library_path(name: &str) -> Option<String> {
    let (_, code, _) = crate::LIBRARY.iter().chain(&crate::AUTO).find(|l| l.0 == name)?;
    let dir = crate::cache::dir()?.join("bibliotecas");
    let path = dir.join(format!("{name}.vamp"));
    if std::fs::read(&path).ok().as_deref() != Some(code.as_bytes()) {
        std::fs::create_dir_all(&dir).ok()?;
        std::fs::write(&path, code).ok()?;
    }
    Some(path.display().to_string())
}

/// Lo que hay en el archivo: nombre, clase, línea y si va dentro de otro.
fn outline(file: &Path, text: String) -> String {
    let (sources, checked) = crate::analyze_with(file.into(), Some(text.into_bytes()), true, true);
    let mut out = vec![];
    for l in checked.outline.first().into_iter().flatten() {
        let Some((s, at)) = place(&sources, l.at) else { continue };
        let (line, column) = s.position(at as u32);
        let kind = l.text.trim().trim_start_matches("pub ").split([' ', '(']).next().unwrap_or("");
        out.push(format!(
            "{{\"name\":{},\"kind\":{},\"detail\":{},\"inside\":{},\"line\":{},\"column\":{}}}",
            quote(l.at.unwrap()),
            quote(kind),
            quote(l.text.trim()),
            l.text.starts_with(' '),
            line - 1,
            column - 1
        ));
    }
    format!("[{}]", out.join(","))
}

// ---- JSON ----

#[derive(Debug, PartialEq)]
pub enum Json {
    Null,
    Bool(bool),
    Number(f64),
    Text(String),
    List(Vec<Json>),
    Fields(Vec<(String, Json)>),
}

impl Json {
    pub fn parse(text: &str) -> Option<Json> {
        let mut p = Reader { b: text.as_bytes(), at: 0 };
        let v = p.value(0)?;
        p.space();
        (p.at == p.b.len()).then_some(v)
    }

    pub fn get(&self, name: &str) -> &Json {
        match self {
            Json::Fields(f) => f.iter().find(|f| f.0 == name).map_or(&Json::Null, |f| &f.1),
            _ => &Json::Null,
        }
    }

    pub fn text(&self) -> &str {
        if let Json::Text(t) = self {
            t
        } else {
            ""
        }
    }

    pub fn number(&self) -> usize {
        if let Json::Number(n) = self {
            *n as usize
        } else {
            0
        }
    }

    pub fn list(&self) -> &[Json] {
        if let Json::List(l) = self {
            l
        } else {
            &[]
        }
    }

    fn write(&self) -> String {
        match self {
            Json::Null => "null".into(),
            Json::Bool(b) => b.to_string(),
            Json::Number(n) => n.to_string(),
            Json::Text(t) => quote(t),
            Json::List(l) => format!("[{}]", l.iter().map(Json::write).collect::<Vec<_>>().join(",")),
            Json::Fields(f) => {
                let all: Vec<_> = f.iter().map(|(k, v)| format!("{}:{}", quote(k), v.write())).collect();
                format!("{{{}}}", all.join(","))
            }
        }
    }
}

struct Reader<'a> {
    b: &'a [u8],
    at: usize,
}

impl Reader<'_> {
    fn space(&mut self) {
        while self.b.get(self.at).is_some_and(u8::is_ascii_whitespace) {
            self.at += 1;
        }
    }

    fn eat(&mut self, c: u8) -> bool {
        self.space();
        let ok = self.b.get(self.at) == Some(&c);
        self.at += usize::from(ok);
        ok
    }

    fn value(&mut self, deep: usize) -> Option<Json> {
        if deep > 200 {
            return None;
        }
        self.space();
        match self.b.get(self.at)? {
            b'"' => self.string().map(Json::Text),
            b'[' => {
                self.at += 1;
                let mut out = vec![];
                while !self.eat(b']') {
                    if !out.is_empty() && !self.eat(b',') {
                        return None;
                    }
                    out.push(self.value(deep + 1)?);
                }
                Some(Json::List(out))
            }
            b'{' => {
                self.at += 1;
                let mut out = vec![];
                while !self.eat(b'}') {
                    if !out.is_empty() && !self.eat(b',') {
                        return None;
                    }
                    self.space();
                    let name = self.string()?;
                    if !self.eat(b':') {
                        return None;
                    }
                    out.push((name, self.value(deep + 1)?));
                }
                Some(Json::Fields(out))
            }
            _ => {
                let start = self.at;
                while self.b.get(self.at).is_some_and(|c| c.is_ascii_alphanumeric() || b"+-.".contains(c)) {
                    self.at += 1;
                }
                match std::str::from_utf8(&self.b[start..self.at]).ok()? {
                    "null" => Some(Json::Null),
                    "true" => Some(Json::Bool(true)),
                    "false" => Some(Json::Bool(false)),
                    n => n.parse().ok().map(Json::Number),
                }
            }
        }
    }

    fn string(&mut self) -> Option<String> {
        if self.b.get(self.at) != Some(&b'"') {
            return None;
        }
        self.at += 1;
        let mut out = vec![];
        loop {
            let c = *self.b.get(self.at)?;
            self.at += 1;
            match c {
                b'"' => return String::from_utf8(out).ok(),
                b'\\' => {
                    let e = *self.b.get(self.at)?;
                    self.at += 1;
                    let c = match e {
                        b'n' => '\n',
                        b't' => '\t',
                        b'r' => '\r',
                        b'b' => '\u{8}',
                        b'f' => '\u{c}',
                        b'u' => {
                            let mut n = self.hex()?;
                            // Los que no caben en uno vienen en dos.
                            if (0xD800..0xDC00).contains(&n) && self.b[self.at..].starts_with(b"\\u") {
                                self.at += 2;
                                n = 0x10000 + ((n - 0xD800) << 10) + self.hex()?.wrapping_sub(0xDC00);
                            }
                            char::from_u32(n).unwrap_or('\u{fffd}')
                        }
                        c => c as char,
                    };
                    out.extend(c.encode_utf8(&mut [0; 4]).as_bytes());
                }
                c => out.push(c),
            }
        }
    }

    fn hex(&mut self) -> Option<u32> {
        let t = std::str::from_utf8(self.b.get(self.at..self.at + 4)?).ok()?;
        self.at += 4;
        u32::from_str_radix(t, 16).ok()
    }
}

// ---- El servidor ----

/// La posición en bytes de una línea y columna contadas en unidades UTF-16.
fn offset(text: &str, place: &Json) -> usize {
    let (line, column) = (place.get("line").number(), place.get("character").number());
    let mut start = 0;
    for _ in 0..line {
        match text[start..].find('\n') {
            Some(n) => start += n + 1,
            None => return text.len(),
        }
    }
    let mut left = column;
    for (i, c) in text[start..].char_indices() {
        if left == 0 || c == '\n' {
            return start + i;
        }
        left = left.saturating_sub(c.len_utf16());
    }
    text.len()
}

/// La ruta de una dirección `file://`.
pub fn path_of(uri: &str) -> PathBuf {
    let raw = uri.strip_prefix("file://").unwrap_or(uri).as_bytes();
    let (mut out, mut i) = (vec![], 0);
    while i < raw.len() {
        let hex =
            raw.get(i + 1..i + 3).and_then(|h| u8::from_str_radix(std::str::from_utf8(h).ok()?, 16).ok());
        match (raw[i], hex) {
            (b'%', Some(b)) => {
                out.push(b);
                i += 3;
            }
            (b, _) => {
                out.push(b);
                i += 1;
            }
        }
    }
    let path = String::from_utf8_lossy(&out).into_owned();
    // En Windows viene como `/C:/juegos`.
    match cfg!(windows) && path.len() > 2 && path.as_bytes()[2] == b':' {
        true => path[1..].into(),
        false => path.into(),
    }
}

fn uri_of(path: &str) -> String {
    let path = path.replace('\\', "/");
    let mut out = String::from(if path.starts_with('/') { "file://" } else { "file:///" });
    for b in path.bytes() {
        match b {
            b if b.is_ascii_alphanumeric() || b"/-_.~:".contains(&b) => out.push(b as char),
            b => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

fn send(body: &str) {
    let mut out = std::io::stdout().lock();
    let _ = write!(out, "Content-Length: {}\r\n\r\n{body}", body.len());
    let _ = out.flush();
}

/// Abre un `vampire` con el texto en la entrada, y entrega lo que contesta.
fn child(args: &[&str], text: &str) -> String {
    let Ok(me) = std::env::current_exe() else { return String::new() };
    let made = Command::new(me)
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn();
    let Ok(mut c) = made else { return String::new() };
    let mut input = c.stdin.take().unwrap();
    // Se escribe desde otro hilo: los dos pueden estar llenos a la vez.
    let text = text.to_string();
    let writer = std::thread::spawn(move || drop(input.write_all(text.as_bytes())));
    let mut out = String::new();
    let _ = c.stdout.take().unwrap().read_to_string(&mut out);
    let _ = (writer.join(), c.wait());
    out
}

struct Server {
    docs: HashMap<String, String>,
    /// A qué archivos les mandó errores cada documento.
    marked: HashMap<String, Vec<String>>,
    /// La extensión de VS Code busca los errores por su cuenta.
    quiet: bool,
}

/// El siguiente mensaje: su largo, una línea vacía y el JSON. `None` al terminar.
pub fn read_message(input: &mut impl BufRead) -> Option<Json> {
    loop {
        let mut size = 0;
        loop {
            let mut line = String::new();
            if input.read_line(&mut line).unwrap_or(0) == 0 {
                return None;
            }
            if line.trim().is_empty() {
                break;
            }
            if let Some(n) = line.to_ascii_lowercase().strip_prefix("content-length:") {
                size = n.trim().parse().unwrap_or(0);
            }
        }
        let mut body = vec![0; size];
        input.read_exact(&mut body).ok()?;
        // Uno mal hecho se salta.
        if let Some(m) = std::str::from_utf8(&body).ok().and_then(Json::parse) {
            return Some(m);
        }
    }
}

pub fn serve() {
    let mut input = std::io::stdin().lock();
    let mut s = Server { docs: HashMap::new(), marked: HashMap::new(), quiet: false };
    while let Some(m) = read_message(&mut input) {
        if m.get("method").text() == "exit" {
            return;
        }
        let result = s.handle(m.get("method").text(), m.get("params"));
        // Los avisos no llevan número ni esperan respuesta.
        if *m.get("id") != Json::Null && *m.get("method") != Json::Null {
            let id = m.get("id").write();
            send(&match result {
                Some(r) => format!("{{\"jsonrpc\":\"2.0\",\"id\":{id},\"result\":{r}}}"),
                None => format!(
                    "{{\"jsonrpc\":\"2.0\",\"id\":{id},\"error\":{{\"code\":-32601,\"message\":\"no existe\"}}}}"
                ),
            });
        }
    }
}

impl Server {
    fn handle(&mut self, method: &str, p: &Json) -> Option<String> {
        let uri = p.get("textDocument").get("uri").text().to_string();
        match method {
            "initialize" => {
                self.quiet = *p.get("initializationOptions").get("diagnostics") == Json::Bool(false);
                Some(format!(
                "{{\"capabilities\":{{\"textDocumentSync\":{{\"openClose\":true,\"change\":2,\"save\":true}},\
                 \"completionProvider\":{{\"triggerCharacters\":[\".\"]}},\"hoverProvider\":true,\
                 \"definitionProvider\":true,\"signatureHelpProvider\":{{\"triggerCharacters\":[\"(\",\",\"]}},\
                 \"documentSymbolProvider\":true,\"documentFormattingProvider\":true}},\
                 \"serverInfo\":{{\"name\":\"vampire\",\"version\":\"{}\"}}}}",
                env!("CARGO_PKG_VERSION")
            ))
            }
            "shutdown" => Some("null".into()),
            "textDocument/didOpen" => {
                self.docs.insert(uri.clone(), p.get("textDocument").get("text").text().into());
                self.check(&uri);
                None
            }
            "textDocument/didChange" => {
                let text = self.docs.entry(uri.clone()).or_default();
                for c in p.get("contentChanges").list() {
                    match c.get("range") {
                        Json::Null => *text = c.get("text").text().into(),
                        r => {
                            let (a, b) = (offset(text, r.get("start")), offset(text, r.get("end")));
                            text.replace_range(a..b.max(a), c.get("text").text());
                        }
                    }
                }
                self.check(&uri);
                None
            }
            "textDocument/didSave" => {
                // Pudo cambiar algo que usan los demás.
                let all: Vec<String> = self.docs.keys().cloned().collect();
                all.iter().for_each(|u| self.check(u));
                None
            }
            "textDocument/didClose" => {
                self.docs.remove(&uri);
                for u in self.marked.remove(&uri).unwrap_or_default() {
                    publish(&u, "");
                }
                None
            }
            "textDocument/completion" => Some(self.complete(&uri, p)),
            "textDocument/hover" => Some(self.hover(&uri, p)),
            "textDocument/definition" => Some(self.definition(&uri, p)),
            "textDocument/signatureHelp" => Some(self.call_help(&uri, p)),
            "textDocument/documentSymbol" => Some(self.symbols(&uri)),
            "textDocument/formatting" => {
                let text = self.docs.get(&uri)?;
                let new = crate::format::format(text);
                if new == *text || crate::lexer::lex(text.clone().leak(), 0).is_err() {
                    return Some("[]".into());
                }
                let lines = text.matches('\n').count() + 1;
                Some(format!(
                    "[{{\"range\":{{\"start\":{{\"line\":0,\"character\":0}},\"end\":{{\"line\":{lines},\"character\":0}}}},\"newText\":{}}}]",
                    quote(&new)
                ))
            }
            _ => None,
        }
    }

    fn ask(&self, what: &str, uri: &str, at: usize) -> Json {
        let Some(text) = self.docs.get(uri) else { return Json::Null };
        let path = path_of(uri).display().to_string();
        Json::parse(child(&["ask", what, &path, &at.to_string()], text).trim()).unwrap_or(Json::Null)
    }

    fn at(&self, uri: &str, p: &Json) -> usize {
        self.docs.get(uri).map_or(0, |t| offset(t, p.get("position")))
    }

    fn check(&mut self, uri: &str) {
        if self.quiet {
            return;
        }
        let Some(text) = self.docs.get(uri) else { return };
        let path = path_of(uri).display().to_string();
        let out = child(&["check", "--json", "--stdin", &path], text);
        let mut files: Vec<(String, Vec<String>)> = vec![(uri.into(), vec![])];
        for m in out.lines().filter_map(Json::parse) {
            let file = m.get("file").text();
            let to = if file == path { uri.to_string() } else { uri_of(file) };
            // El JSON cuenta letras desde 1; el protocolo, unidades UTF-16 desde 0.
            let lines = (file == path).then(|| text.split('\n').collect::<Vec<_>>());
            let spot = |line: &str, column: &str| {
                let (l, c) = (m.get(line).number() - 1, m.get(column).number() - 1);
                let own = lines.as_ref().and_then(|t| t.get(l)).copied();
                let c = own.map_or(c, |t| t.chars().take(c).map(char::len_utf16).sum());
                format!("{{\"line\":{l},\"character\":{c}}}")
            };
            let mut say = m.get("message").text().to_string();
            if *m.get("help") != Json::Null {
                say += &format!("\nAyuda: {}", m.get("help").text());
            }
            let one = format!(
                "{{\"range\":{{\"start\":{},\"end\":{}}},\"severity\":{},\"source\":\"vampire\",\"message\":{}}}",
                spot("line", "column"),
                spot("end_line", "end_column"),
                if m.get("kind").text() == "error" { 1 } else { 2 },
                quote(&say)
            );
            match files.iter_mut().find(|f| f.0 == to) {
                Some(f) => f.1.push(one),
                None => files.push((to, vec![one])),
            }
        }
        let now: Vec<String> = files.iter().map(|f| f.0.clone()).collect();
        let before = self.marked.insert(uri.into(), now.clone()).unwrap_or_default();
        before.iter().filter(|u| !now.contains(u)).for_each(|u| publish(u, ""));
        files.iter().for_each(|(u, all)| publish(u, &all.join(",")));
    }

    fn complete(&self, uri: &str, p: &Json) -> String {
        let mut out = vec![];
        for h in self.ask("complete", uri, self.at(uri, p)).list() {
            let kind = match h.get("kind").text() {
                "function" => 3,
                "field" => 5,
                "variable" => 6,
                "module" => 9,
                "struct" => 22,
                "enum" => 13,
                "case" => 20,
                "const" => 21,
                "keyword" => 14,
                _ => 25,
            };
            // Primero lo de aquí, y al final las palabras del lenguaje.
            let order = match kind {
                5 | 6 | 20 => 0,
                14 => 2,
                _ => 1,
            };
            let name = h.get("name");
            out.push(format!(
                "{{\"label\":{},\"kind\":{kind},\"detail\":{},\"sortText\":{},\"documentation\":{}}}",
                name.write(),
                h.get("detail").write(),
                quote(&format!("{order}{}", name.text())),
                h.get("about").write()
            ));
        }
        format!("[{}]", out.join(","))
    }

    fn hover(&self, uri: &str, p: &Json) -> String {
        let h = self.ask("hover", uri, self.at(uri, p));
        if h == Json::Null {
            return "null".into();
        }
        let value = format!("```vampire\n{}\n```\n{}", h.get("detail").text(), h.get("about").text());
        format!("{{\"contents\":{{\"kind\":\"markdown\",\"value\":{}}}}}", quote(&value))
    }

    fn definition(&self, uri: &str, p: &Json) -> String {
        let h = self.ask("hover", uri, self.at(uri, p));
        let path = h.get("path").text();
        if path.is_empty() {
            return "null".into();
        }
        let spot =
            format!("{{\"line\":{},\"character\":{}}}", h.get("line").number(), h.get("column").number());
        let own = Path::new(path) == path_of(uri);
        let to = if own { uri.to_string() } else { uri_of(path) };
        format!("{{\"uri\":{},\"range\":{{\"start\":{spot},\"end\":{spot}}}}}", quote(&to))
    }

    /// Los parámetros de la función que se está llamando.
    fn call_help(&self, uri: &str, p: &Json) -> String {
        let at = self.at(uri, p);
        let Some(text) = self.docs.get(uri) else { return "null".into() };
        // El paréntesis abierto más cercano, y cuántas comas van desde él.
        let (mut depth, mut commas, mut open) = (0, 0, None);
        for (i, c) in text[..at].char_indices().rev() {
            match c {
                ')' | ']' | '}' => depth += 1,
                '(' if depth == 0 => {
                    open = Some(i);
                    break;
                }
                '{' | '[' if depth == 0 => return "null".into(),
                '(' | '[' | '{' => depth -= 1,
                ',' if depth == 0 => commas += 1,
                _ => {}
            }
        }
        let Some(open) = open.filter(|o| word_at(text, *o).0 < *o) else { return "null".into() };
        let h = self.ask("hover", uri, open);
        let label = h.get("detail").text();
        let Some(from) = label.find('(') else { return "null".into() };
        // Las partes entre comas, sin las que van dentro de otro tipo.
        let (mut parts, mut deep, mut start) = (vec![], 0, from + 1);
        for (i, c) in label[from + 1..].char_indices().map(|(i, c)| (i + from + 1, c)) {
            match c {
                ')' | ',' if deep == 0 => {
                    if i > start {
                        parts.push(quote(label[start..i].trim()));
                    }
                    start = i + 1;
                    if c == ')' {
                        break;
                    }
                }
                '(' | '[' => deep += 1,
                ')' | ']' => deep -= 1,
                _ => {}
            }
        }
        if parts.first().is_some_and(|p| p == "\"self\"" || p == "\"var self\"") {
            commas += 1;
        }
        let parts: Vec<_> = parts.iter().map(|p| format!("{{\"label\":{p}}}")).collect();
        format!(
            "{{\"signatures\":[{{\"label\":{},\"documentation\":{},\"parameters\":[{}]}}],\"activeSignature\":0,\"activeParameter\":{commas}}}",
            quote(label),
            h.get("about").write(),
            parts.join(",")
        )
    }

    fn symbols(&self, uri: &str) -> String {
        let mut out: Vec<(String, Vec<String>)> = vec![];
        for s in self.ask("outline", uri, 0).list() {
            let inside = *s.get("inside") == Json::Bool(true);
            let kind = match (s.get("kind").text(), inside) {
                ("fn", true) => 6,
                ("fn", _) => 12,
                ("struct", _) => 23,
                ("enum", _) => 10,
                ("interface", _) => 11,
                ("let", _) => 14,
                (_, true) => 8,
                _ => 13,
            };
            let (line, column) = (s.get("line").number(), s.get("column").number());
            let end = column + s.get("name").text().encode_utf16().count();
            let range = format!(
                "{{\"start\":{{\"line\":{line},\"character\":{column}}},\"end\":{{\"line\":{line},\"character\":{end}}}}}"
            );
            let one = format!(
                "\"name\":{},\"detail\":{},\"kind\":{kind},\"range\":{range},\"selectionRange\":{range}",
                s.get("name").write(),
                s.get("detail").write()
            );
            match out.last_mut().filter(|_| inside) {
                Some(o) => o.1.push(format!("{{{one}}}")),
                None => out.push((one, vec![])),
            }
        }
        let all: Vec<_> =
            out.iter().map(|(o, c)| format!("{{{o},\"children\":[{}]}}", c.join(","))).collect();
        format!("[{}]", all.join(","))
    }
}

fn publish(uri: &str, all: &str) {
    send(&format!(
        "{{\"jsonrpc\":\"2.0\",\"method\":\"textDocument/publishDiagnostics\",\"params\":{{\"uri\":{},\"diagnostics\":[{all}]}}}}",
        quote(uri)
    ));
}
