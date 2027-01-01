//! `vampire doc`: páginas con lo que ofrece cada archivo, hechas con el código y
//! los comentarios que van encima de cada cosa.

use crate::check::Line;
use crate::diag::{quote, Source};
use crate::ide::comment_over;
use crate::{analyze_with, fail, names, LIBRARY, LIBRARY_DIR};
use std::ffi::OsString;
use std::path::{Path, PathBuf};

struct Entry {
    /// `fn`, `struct`, `enum`, `let`, `interface` o `type`.
    kind: String,
    name: String,
    text: String,
    about: String,
    inside: Vec<Entry>,
}

struct Page {
    name: String,
    group: String,
    /// La frase corta de la lista de bibliotecas.
    short: String,
    about: String,
    entries: Vec<Entry>,
}

pub fn doc(mut args: Vec<OsString>) {
    let mut out = PathBuf::from("documentacion");
    if let Some(i) = args.iter().position(|a| a == "-o") {
        if i + 1 >= args.len() {
            fail("falta el nombre de la carpeta después de `-o`");
        }
        out = PathBuf::from(args.remove(i + 1));
        args.remove(i);
    }
    let libs = args.iter().position(|a| a == "--libs").map(|i| args.remove(i)).is_some();
    let markdown = args.iter().position(|a| a == "--markdown").map(|i| args.remove(i)).is_some();
    let pages = if libs { libraries() } else { project(args) };
    if let Err(e) = std::fs::create_dir_all(&out) {
        fail(format!("no se pudo crear `{}`: {e}", out.display()));
    }
    let write = |name: String, text: String| {
        if let Err(e) = std::fs::write(out.join(&name), text) {
            fail(format!("no se pudo escribir `{name}`: {e}"));
        }
    };
    if markdown {
        pages.iter().for_each(|p| write(format!("{}.md", p.name), in_markdown(p)));
    } else {
        write("index.html".into(), in_html(&pages, if libs { "Vampire" } else { "Documentación" }));
    }
    println!("Listo: {} páginas en {}", pages.len(), out.display());
}

/// Las bibliotecas que vienen con Vampire.
fn libraries() -> Vec<Page> {
    let mut pages = vec![];
    // Un programa que las importa a todas: así se revisan una sola vez.
    let code: String = LIBRARY.iter().map(|l| format!("import {}\n", l.0)).collect();
    let uses: String = crate::check::permissions().iter().map(|p| format!("use {}\n", p.0)).collect();
    let code = format!("---\n{uses}{code}---\n");
    let (sources, checked) = analyze_with("todas.vamp".into(), Some(code.into_bytes()), true, false);
    for (group, all) in names::GROUPS {
        for (name, _, short) in *all {
            let path = Path::new(LIBRARY_DIR).join(format!("{name}.vamp")).display().to_string();
            let Some(i) = sources.iter().position(|s| s.name == path) else { continue };
            pages.push(page(name, group, short, &sources[i], &checked.outline[i]));
        }
    }
    pages
}

fn project(args: Vec<OsString>) -> Vec<Page> {
    let file = crate::only_file(args);
    let (sources, checked) = analyze_with(file, None, true, true);
    crate::report(&sources, &checked.diags, false);
    if checked.program.is_none() {
        std::process::exit(1);
    }
    let own = |s: &Source| !s.name.starts_with(LIBRARY_DIR);
    let name = |s: &Source| Path::new(&s.name).file_stem().unwrap_or_default().to_string_lossy().into_owned();
    let all = sources.iter().zip(&checked.outline).filter(|(s, _)| own(s));
    all.map(|(s, lines)| page(&name(s), "", "", s, lines)).collect()
}

fn page(name: &str, group: &str, short: &str, source: &Source, lines: &[Line]) -> Page {
    let mut entries: Vec<Entry> = vec![];
    let mut hidden = false;
    for l in lines {
        let inside = l.text.starts_with(' ');
        let Some(at) = l.at else { continue };
        if !inside {
            hidden = l.private;
        }
        // En un archivo que nadie importa, como el principal, todo es interno.
        if hidden || l.private {
            continue;
        }
        let place = at.as_ptr() as usize - source.text.as_ptr() as usize;
        let text = with_defaults(source.text, place, l.text.trim());
        let kind = text.trim_start_matches("pub ").split([' ', '(', ':']).next().unwrap_or("").to_string();
        let kind = if inside && kind != "fn" { "campo".into() } else { kind };
        let entry =
            Entry { kind, name: at.into(), text, about: comment_over(source.text, place), inside: vec![] };
        match entries.last_mut().filter(|_| inside) {
            Some(e) => e.inside.push(entry),
            None => entries.push(entry),
        }
    }
    Page { name: name.into(), group: group.into(), short: short.into(), about: heading(source.text), entries }
}

/// El primer comentario del archivo, que cuenta para qué es.
fn heading(text: &str) -> String {
    let mut lines = text.lines().peekable();
    if lines.peek() == Some(&"---") {
        lines.next();
        lines.by_ref().find(|l| *l == "---");
    }
    let mut out = vec![];
    for l in lines.skip_while(|l| l.is_empty()) {
        let Some(rest) = l.strip_prefix("//") else { break };
        out.push(rest.strip_prefix(' ').unwrap_or(rest));
    }
    out.join("\n")
}

/// Cambia los `= ...` del resumen por lo que dice el código.
fn with_defaults(source: &str, at: usize, text: &str) -> String {
    let line = source[at..].lines().next().unwrap_or("");
    if !text.contains("= ...") {
        // Los campos también pueden traer un valor.
        let value = line.split_once(" = ").filter(|(l, _)| !l.contains('(') && !text.contains("fn "));
        return match value {
            Some((_, v)) if text.contains(':') && !text.starts_with("pub let") => {
                format!("{text} = {}", v.split(" //").next().unwrap_or(v).trim())
            }
            _ => text.into(),
        };
    }
    let mut out = String::new();
    let mut rest = text;
    let mut from = 0;
    while let Some(i) = rest.find("= ...") {
        out.push_str(&rest[..i]);
        rest = &rest[i + 5..];
        // El siguiente `=` de los parámetros, hasta la coma o el paréntesis.
        let Some(eq) = line[from..].find(" = ").map(|n| from + n + 3) else {
            out.push_str("= ...");
            continue;
        };
        let (mut deep, mut end) = (0, line.len());
        for (k, c) in line[eq..].char_indices() {
            match c {
                ',' | ')' if deep == 0 => {
                    end = eq + k;
                    break;
                }
                '(' | '[' | '{' => deep += 1,
                ')' | ']' | '}' => deep -= 1,
                _ => {}
            }
        }
        out.push_str(&format!("= {}", &line[eq..end]));
        from = end;
    }
    out + rest
}

// ---- Markdown ----

/// Separa la prosa de los ejemplos, que van corridos hacia adentro.
fn blocks(about: &str) -> Vec<(bool, String)> {
    let mut out: Vec<(bool, String)> = vec![];
    for l in about.lines() {
        let code = l.starts_with("  ") || (l.is_empty() && out.last().is_some_and(|b| b.0));
        let l = if code { l.strip_prefix("  ").unwrap_or(l) } else { l };
        match out.last_mut() {
            Some(b) if b.0 == code && (code || !l.is_empty()) => {
                b.1.push(if code { '\n' } else { ' ' });
                b.1.push_str(l);
            }
            _ if l.is_empty() => out.push((false, String::new())),
            _ => out.push((code, l.into())),
        }
    }
    out.into_iter().map(|(c, t)| (c, t.trim().to_string())).filter(|b| !b.1.is_empty()).collect()
}

fn in_markdown(p: &Page) -> String {
    let mut out = format!("# {}\n\n", p.name);
    let prose = |out: &mut String, about: &str| {
        for (code, t) in blocks(about) {
            out.push_str(&if code { format!("```vampire\n{t}\n```\n\n") } else { format!("{t}\n\n") });
        }
    };
    prose(&mut out, &p.about);
    for e in &p.entries {
        out.push_str(&format!("## {}\n\n```vampire\n{}\n```\n\n", e.name, e.text));
        prose(&mut out, &e.about);
        for i in &e.inside {
            let about = i.about.replace('\n', " ");
            out.push_str(&format!("- `{}`{}{about}\n", i.text, if about.is_empty() { "" } else { ": " }));
        }
        if !e.inside.is_empty() {
            out.push('\n');
        }
    }
    out
}

// ---- Una página para el navegador ----

fn escape(t: &str) -> String {
    t.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

/// Texto común, con lo que va entre acentos graves como código.
fn prose(t: &str) -> String {
    let mut out = String::new();
    for (i, part) in escape(t).split('`').enumerate() {
        out.push_str(&if i % 2 == 1 { format!("<code>{part}</code>") } else { part.into() });
    }
    out
}

/// Colores para el código.
fn colored(code: &str) -> String {
    const WORDS: &[&str] = &[
        "fn",
        "struct",
        "enum",
        "interface",
        "type",
        "let",
        "var",
        "pub",
        "self",
        "if",
        "elif",
        "else",
        "for",
        "in",
        "while",
        "match",
        "return",
        "try",
        "and",
        "or",
        "not",
        "true",
        "false",
        "none",
        "import",
        "use",
        "molly",
        "break",
        "continue",
        "defer",
        "test",
    ];
    let mut out = String::new();
    let mut chars = code.char_indices().peekable();
    while let Some((i, c)) = chars.next() {
        let rest = &code[i..];
        let (end, class) = if rest.starts_with("//") {
            (rest.find('\n').unwrap_or(rest.len()), "c")
        } else if c == '"' {
            (rest[1..].find('"').map_or(rest.len(), |n| n + 2), "s")
        } else if c.is_alphabetic() || c == '_' {
            let end = rest.find(|c: char| !c.is_alphanumeric() && c != '_').unwrap_or(rest.len());
            (end, if WORDS.contains(&&rest[..end]) { "k" } else { "" })
        } else if c.is_ascii_digit() {
            (rest.find(|c: char| !c.is_ascii_digit() && c != '.').unwrap_or(rest.len()), "n")
        } else {
            (c.len_utf8(), "")
        };
        let part = escape(&rest[..end]);
        out.push_str(&if class.is_empty() { part } else { format!("<i class={class}>{part}</i>") });
        while chars.peek().is_some_and(|(k, _)| *k < i + end) {
            chars.next();
        }
    }
    out
}

fn about_html(about: &str) -> String {
    let show = |(code, t): (bool, String)| match code {
        true => format!("<pre>{}</pre>", colored(&t)),
        false => format!("<p>{}</p>", prose(&t)),
    };
    blocks(about).into_iter().map(show).collect()
}

fn in_html(pages: &[Page], title: &str) -> String {
    let (mut menu, mut body, mut index) = (String::new(), String::new(), vec![]);
    let mut group = "";
    for p in pages {
        if p.group != group {
            group = &p.group;
            menu.push_str(&format!("<h2>{}</h2>", escape(group)));
        }
        menu.push_str(&format!("<a href=\"#{0}\">{0}</a>", p.name));
        body.push_str(&format!("<section id=\"{0}\"><h1>{0}</h1>", p.name));
        if !p.short.is_empty() {
            body.push_str(&format!("<p class=short>{}</p>", prose(p.short.as_str())));
        }
        body.push_str(&about_html(&p.about));
        index.push(format!("[{},{},{}]", quote(&p.name), quote(&p.name), quote(&p.short)));
        for e in &p.entries {
            let id = format!("{}.{}", p.name, e.name);
            index.push(format!(
                "[{},{},{}]",
                quote(&id),
                quote(&id),
                quote(e.about.lines().next().unwrap_or(""))
            ));
            body.push_str(&format!("<article id=\"{id}\"><pre class=sign>{}</pre>", colored(&e.text)));
            body.push_str(&about_html(&e.about));
            if !e.inside.is_empty() {
                body.push_str("<dl>");
                for i in &e.inside {
                    let inner = format!("{id}.{}", i.name);
                    if i.kind == "fn" {
                        index.push(format!(
                            "[{},{},{}]",
                            quote(&inner),
                            quote(&inner),
                            quote(i.about.lines().next().unwrap_or(""))
                        ));
                    }
                    body.push_str(&format!("<dt id=\"{inner}\"><code>{}</code></dt>", colored(&i.text)));
                    if !i.about.is_empty() {
                        body.push_str(&format!("<dd>{}</dd>", about_html(&i.about)));
                    }
                }
                body.push_str("</dl>");
            }
            body.push_str("</article>");
        }
        body.push_str("</section>");
    }
    // Un `</script>` dentro de un comentario cerraría la página.
    let index = index.join(",").replace("</", "<\\/");
    include_str!("../lib/extra/doc.html")
        .replace("{title}", title)
        .replace("{menu}", &menu)
        .replace("{index}", &index)
        .replace("{body}", &body)
}
