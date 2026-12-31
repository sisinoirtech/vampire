//! `vampire.toml`: cómo se llama el juego, qué lleva y qué bibliotecas de otras
//! personas usa.

use crate::fail;
use std::path::{Path, PathBuf};

pub const FILE: &str = "vampire.toml";

/// Un archivo de proyecto. Se guarda línea por línea para no perder los
/// comentarios de quien lo escribió.
#[derive(Default)]
pub struct Project {
    lines: Vec<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    Text(String),
    List(Vec<String>),
}

impl Project {
    /// El de una carpeta; vacío si no tiene.
    pub fn read(dir: &Path) -> Project {
        let path = dir.join(FILE);
        match std::fs::read_to_string(&path) {
            Ok(t) => Project::parse(&t).unwrap_or_else(|e| fail(format!("{}: {e}", path.display()))),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Project::default(),
            Err(e) => fail(format!("no se pudo leer `{}`: {e}", path.display())),
        }
    }

    pub fn parse(text: &str) -> Result<Project, String> {
        let p = Project { lines: text.lines().map(String::from).collect() };
        for (i, l) in p.lines.iter().enumerate() {
            let l = clean(l);
            let ok = l.is_empty() || (l.starts_with('[') && l.ends_with(']')) || entry(l).is_some();
            if !ok {
                return Err(format!("línea {}: se esperaba algo como `name = \"Mi juego\"`", i + 1));
            }
        }
        Ok(p)
    }

    pub fn save(&self, dir: &Path) {
        let path = dir.join(FILE);
        if let Err(e) = std::fs::write(&path, self.lines.join("\n") + "\n") {
            fail(format!("no se pudo escribir `{}`: {e}", path.display()));
        }
    }

    /// Lo que hay en una sección; `""` es lo de arriba.
    pub fn section(&self, name: &str) -> Vec<(String, Value)> {
        let mut now = String::new();
        let mut out = vec![];
        for l in &self.lines {
            let l = clean(l);
            if l.starts_with('[') {
                now = l.trim_matches(['[', ']']).trim().into();
            } else if let Some(e) = entry(l).filter(|_| now == name) {
                out.push(e);
            }
        }
        out
    }

    pub fn text(&self, section: &str, name: &str) -> Option<String> {
        self.section(section).into_iter().find(|e| e.0 == name).map(|e| match e.1 {
            Value::Text(t) => t,
            Value::List(l) => l.join(", "),
        })
    }

    pub fn list(&self, section: &str, name: &str) -> Vec<String> {
        match self.section(section).into_iter().find(|e| e.0 == name).map(|e| e.1) {
            Some(Value::List(l)) => l,
            Some(Value::Text(t)) => vec![t],
            None => vec![],
        }
    }

    /// Cambia un valor o lo agrega. Con `None` lo quita.
    pub fn set(&mut self, section: &str, name: &str, value: Option<&str>) {
        let mut now = String::new();
        let mut end = None;
        for i in 0..self.lines.len() {
            let l = clean(&self.lines[i]).to_string();
            if l.starts_with('[') {
                now = l.trim_matches(['[', ']']).trim().into();
            }
            if now == section && !l.is_empty() {
                end = Some(i + 1);
                if entry(&l).is_some_and(|e| e.0 == name) {
                    match value {
                        Some(v) => self.lines[i] = format!("{name} = {}", crate::diag::quote(v)),
                        None => drop(self.lines.remove(i)),
                    }
                    return;
                }
            }
        }
        let Some(v) = value else { return };
        let line = format!("{name} = {}", crate::diag::quote(v));
        match end {
            Some(i) => self.lines.insert(i, line),
            None => {
                if !self.lines.is_empty() {
                    self.lines.push(String::new());
                }
                self.lines.extend([format!("[{section}]"), line]);
            }
        }
    }
}

/// Una línea sin espacios ni comentario.
fn clean(l: &str) -> &str {
    let mut quoted = false;
    for (i, c) in l.char_indices() {
        match c {
            '"' => quoted = !quoted,
            '#' if !quoted => return l[..i].trim(),
            _ => {}
        }
    }
    l.trim()
}

fn entry(l: &str) -> Option<(String, Value)> {
    let (name, v) = l.split_once('=')?;
    let name = name.trim().trim_matches('"');
    let ok = !name.is_empty() && name.chars().all(|c| c.is_alphanumeric() || "_-.".contains(c));
    let text = |t: &str| {
        let inner = t.trim().strip_prefix('"')?.strip_suffix('"')?;
        Some(inner.replace("\\\"", "\"").replace("\\\\", "\\"))
    };
    let v = v.trim();
    let value = match v.strip_prefix('[').and_then(|v| v.strip_suffix(']')) {
        Some(l) => {
            let parts = l.split(',').filter(|p| !p.trim().is_empty());
            Value::List(parts.map(text).collect::<Option<_>>()?)
        }
        // Los números y los sí o no se guardan como texto.
        None => Value::Text(text(v).or_else(|| {
            let plain = !v.is_empty() && v.chars().all(|c| c.is_alphanumeric() || "._-".contains(c));
            plain.then(|| v.into())
        })?),
    };
    ok.then(|| (name.into(), value))
}

/// La carpeta del proyecto: la más cercana hacia arriba que tenga un archivo
/// `vampire.toml`, o la misma si ninguna tiene.
pub fn root(dir: &Path) -> PathBuf {
    let start = if dir.as_os_str().is_empty() { PathBuf::from(".") } else { dir.to_path_buf() };
    let mut now = std::fs::canonicalize(&start).unwrap_or(start.clone());
    loop {
        if now.join(FILE).is_file() {
            return now;
        }
        if !now.pop() {
            return start;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Project, Value};

    #[test]
    fn keeps_what_is_there() {
        let text = "# mi juego\nname = \"La # cueva\" # nombre\nversion = 1.2\nfiles = [\"arte\", \"sonidos\"]\n\n[packages]\nuno = \"a/b\"\n";
        let mut p = Project::parse(text).unwrap();
        assert_eq!(p.text("", "name").unwrap(), "La # cueva");
        assert_eq!(p.text("", "version").unwrap(), "1.2");
        assert_eq!(p.list("", "files"), ["arte", "sonidos"]);
        p.set("packages", "dos", Some("c/d"));
        p.set("packages", "uno", Some("e\"f"));
        p.set("", "author", Some("Ana"));
        p.set("export", "id", Some("x"));
        assert_eq!(
            p.section("packages"),
            [("uno".into(), Value::Text("e\"f".into())), ("dos".into(), Value::Text("c/d".into()))]
        );
        assert_eq!(p.text("", "author").unwrap(), "Ana");
        assert_eq!(p.text("export", "id").unwrap(), "x");
        assert!(p.lines[0] == "# mi juego");
        p.set("packages", "uno", None);
        assert_eq!(p.section("packages").len(), 1);
        assert!(Project::parse("hola").is_err());
        assert!(Project::parse("a = [1, x y]").is_err());
    }
}
