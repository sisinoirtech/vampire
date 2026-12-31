//! Bibliotecas de otras personas. Viven en repositorios de git: `vampire add
//! ana/cuevas` las baja a `packages/cuevas`, y desde ahí se importan por su nombre.
//! En `vampire.toml` queda anotado de dónde salió cada una y su versión exacta.

use crate::fail;
use crate::project::{root, Project};
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::Command;

const FOLDER: &str = "packages";

/// El archivo de una biblioteca de otra persona, si está instalada.
pub fn find(dir: &Path, name: &str) -> Option<PathBuf> {
    let mut now = Some(dir);
    // Desde cualquier carpeta del proyecto, y también desde otra biblioteca.
    for _ in 0..8 {
        let d = now?;
        let path = d.join(FOLDER).join(name).join(format!("{name}.vamp"));
        if path.is_file() {
            return Some(path);
        }
        now = d.parent();
    }
    None
}

/// Un nombre que se puede importar. También evita que el archivo de proyecto de
/// otra persona escriba fuera de `packages`.
fn is_word(t: &str) -> bool {
    t.chars().all(|c| c.is_alphanumeric() || c == '_')
        && t.starts_with(|c: char| c.is_alphabetic() || c == '_')
}

/// Las que están anotadas en el proyecto: su nombre y de dónde salen.
fn listed(project: &Project) -> Vec<(String, String)> {
    let all = project.section(FOLDER).into_iter();
    all.filter_map(|(name, v)| match v {
        crate::project::Value::Text(from) if is_word(&name) => Some((name, from)),
        _ => fail(format!("`{name}` no sirve como nombre de biblioteca")),
    })
    .collect()
}

/// Si está anotada pero todavía no se ha bajado.
pub fn is_missing(dir: &Path, name: &str) -> bool {
    listed(&Project::read(&root(dir))).iter().any(|p| p.0 == name)
}

struct Origin {
    /// `https://github.com/ana/cuevas`
    url: String,
    name: String,
    /// Una versión o una rama.
    version: Option<String>,
}

fn origin(t: &str) -> Origin {
    let (place, version) = match t.rsplit_once('@').filter(|(p, _)| !p.is_empty() && !p.ends_with("//git")) {
        Some((p, v)) => (p, Some(v.to_string())),
        None => (t, None),
    };
    let place = place.trim_end_matches('/').trim_end_matches(".git");
    let name = place.rsplit(['/', ':']).next().unwrap_or("").to_string();
    // Los nombres de repositorios pueden llevar cosas que un `import` no.
    let name = name.trim_start_matches("vampire-").trim_end_matches(".vamp").replace(['-', '.'], "_");
    let local = place.starts_with('.') || place.starts_with('/') || Path::new(place).is_absolute();
    let url = match place.matches('/').count() {
        _ if place.contains("://") || local => place.to_string(),
        1 => format!("https://github.com/{place}"),
        2 => format!("https://{place}"),
        _ => fail(format!("`{t}` no dice de dónde bajarla; escribe por ejemplo `vampire add ana/cuevas`")),
    };
    // Lo que empieza con un guion lo tomaría git como una opción.
    if url.starts_with('-') || version.as_ref().is_some_and(|v| v.starts_with('-') || v.is_empty()) {
        fail(format!("`{t}` no es un nombre válido"));
    }
    if !is_word(&name) {
        fail(format!(
            "`{name}` no sirve como nombre para importar; el repositorio tiene que llevar letras y números"
        ));
    }
    Origin { url, name, version }
}

fn git(dir: &Path, args: &[&str]) -> Result<String, String> {
    let mut c = Command::new("git");
    // Sin preguntar claves: si es privado y no hay permiso, falla y listo.
    c.current_dir(dir).args(args).env("GIT_TERMINAL_PROMPT", "0");
    match c.output() {
        Ok(o) if o.status.success() => Ok(String::from_utf8_lossy(&o.stdout).trim().into()),
        Ok(o) => Err(String::from_utf8_lossy(&o.stderr).trim().into()),
        Err(e) => Err(format!("hace falta git: {e}")),
    }
}

/// Baja una versión a una carpeta y entrega cuál quedó exactamente.
fn fetch(url: &str, version: Option<&str>, to: &Path) -> Result<String, String> {
    let parent = to.parent().unwrap();
    std::fs::create_dir_all(parent).map_err(|e| format!("no se pudo crear `{}`: {e}", parent.display()))?;
    let temp = parent.join(format!(".bajando-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&temp);
    let t = temp.display().to_string();
    let result = (|| {
        git(parent, &["init", "-q", &t])?;
        git(&temp, &["fetch", "-q", "--depth", "1", url, version.unwrap_or("HEAD")])?;
        git(&temp, &["checkout", "-q", "FETCH_HEAD"])?;
        let commit = git(&temp, &["rev-parse", "HEAD"])?;
        // La historia no hace falta, y así tu propio git no la ve como otro repositorio.
        std::fs::remove_dir_all(temp.join(".git")).map_err(|e| e.to_string())?;
        if to.exists() {
            std::fs::remove_dir_all(to).map_err(|e| e.to_string())?;
        }
        std::fs::rename(&temp, to).map_err(|e| e.to_string())?;
        Ok(commit)
    })();
    let _ = std::fs::remove_dir_all(&temp);
    result
}

/// Los permisos que piden sus archivos.
fn permissions(dir: &Path) -> Vec<&'static str> {
    let mut out: Vec<&'static str> = vec![];
    let mut todo = vec![dir.to_path_buf()];
    while let Some(d) = todo.pop() {
        for e in std::fs::read_dir(d).into_iter().flatten().flatten() {
            let p = e.path();
            if p.is_dir() {
                todo.push(p);
            } else if p.extension().is_some_and(|x| x == "vamp") {
                let Ok(text) = std::fs::read_to_string(&p) else { continue };
                let parsed = crate::lexer::lex(text.leak(), 0).and_then(crate::parser::parse);
                out.extend(parsed.iter().flat_map(|m| m.uses.iter().map(|u| u.text)));
            }
        }
    }
    out.sort();
    out.dedup();
    out
}

pub fn add(args: Vec<OsString>) {
    if args.is_empty() {
        fail("falta decir cuál; por ejemplo `vampire add ana/cuevas` o `vampire add ana/cuevas@1.2`");
    }
    let dir = root(Path::new(""));
    let mut project = Project::read(&dir);
    for a in args {
        let o = origin(&a.to_string_lossy());
        if crate::is_library(&o.name) {
            fail(format!("`{}` ya es una biblioteca de Vampire; ese nombre no se puede usar", o.name));
        }
        let to = dir.join(FOLDER).join(&o.name);
        // Una carpeta que alguien hizo a mano no se pisa.
        if to.exists() && !listed(&project).iter().any(|p| p.0 == o.name) {
            fail(format!("ya existe `{}`, y no la puso `vampire add`; cámbiale el nombre", to.display()));
        }
        let commit = fetch(&o.url, o.version.as_deref(), &to)
            .unwrap_or_else(|e| fail(format!("no se pudo bajar `{}`: {e}", o.url)));
        if !to.join(format!("{}.vamp", o.name)).is_file() {
            let _ = std::fs::remove_dir_all(&to);
            fail(format!(
                "`{}` no es una biblioteca de Vampire: le falta el archivo `{}.vamp`",
                o.url, o.name
            ));
        }
        let version = o.version.map_or(String::new(), |v| format!("@{v}"));
        project.set(FOLDER, &o.name, Some(&format!("{}{version}#{commit}", o.url)));
        project.save(&dir);
        println!("Listo: `import {}`", o.name);
        let uses = permissions(&to);
        if !uses.is_empty() {
            let about = |u: &&str| {
                let all = crate::check::permissions();
                all.iter().find(|p| p.0 == *u).map_or(u.to_string(), |p| format!("{u} ({})", p.1))
            };
            println!("Pide permiso para: {}", uses.iter().map(about).collect::<Vec<_>>().join(", "));
        }
        // Lo que ella misma necesita.
        for (name, from) in listed(&Project::read(&to)) {
            if !dir.join(FOLDER).join(&name).is_dir() {
                restore(&dir, &name, &from);
                project.set(FOLDER, &name, Some(&from));
                project.save(&dir);
                println!("También trajo `{name}`");
            }
        }
    }
}

/// Baja la versión exacta que está anotada.
fn restore(dir: &Path, name: &str, from: &str) {
    let (place, commit) = from.rsplit_once('#').unwrap_or((from, ""));
    let o = origin(place);
    let to = dir.join(FOLDER).join(name);
    let exact = (!commit.is_empty()).then_some(commit);
    let got = fetch(&o.url, exact.or(o.version.as_deref()), &to)
        .unwrap_or_else(|e| fail(format!("no se pudo bajar `{name}` de `{}`: {e}", o.url)));
    if exact.is_some_and(|c| c != got) {
        fail(format!("`{name}` cambió: se esperaba la versión {commit} y llegó {got}"));
    }
}

/// Baja todo lo que está en `vampire.toml` y no está en el equipo.
pub fn install() {
    let dir = root(Path::new(""));
    let mut count = 0;
    for (name, from) in listed(&Project::read(&dir)) {
        if !dir.join(FOLDER).join(&name).join(format!("{name}.vamp")).is_file() {
            restore(&dir, &name, &from);
            println!("Listo: {name}");
            count += 1;
        }
    }
    if count == 0 {
        println!("No falta nada.");
    }
}

pub fn remove(args: Vec<OsString>) {
    let dir = root(Path::new(""));
    let mut project = Project::read(&dir);
    for a in args {
        let name = a.to_string_lossy().into_owned();
        let known = listed(&project).iter().any(|p| p.0 == name);
        if !known {
            fail(format!("`{name}` no está entre las bibliotecas de este proyecto"));
        }
        project.set(FOLDER, &name, None);
        project.save(&dir);
        if let Err(e) = std::fs::remove_dir_all(dir.join(FOLDER).join(&name)) {
            if e.kind() != std::io::ErrorKind::NotFound {
                fail(format!("no se pudo borrar `{name}`: {e}"));
            }
        }
        println!("Listo: se quitó `{name}`");
    }
}

/// Vuelve a bajar todas, en su última versión.
pub fn update() {
    let dir = root(Path::new(""));
    let mut project = Project::read(&dir);
    for (name, from) in listed(&project) {
        let (place, before) = from.rsplit_once('#').unwrap_or((&from, ""));
        let o = origin(place);
        let to = dir.join(FOLDER).join(&name);
        let now = fetch(&o.url, o.version.as_deref(), &to)
            .unwrap_or_else(|e| fail(format!("no se pudo bajar `{name}`: {e}")));
        if now == before {
            println!("{name}: ya estaba al día");
        } else {
            project.set(FOLDER, &name, Some(&format!("{place}#{now}")));
            project.save(&dir);
            println!("{name}: actualizada");
        }
    }
}
