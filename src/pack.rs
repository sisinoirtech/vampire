//! Lo que acompaña a un juego terminado: sus archivos dentro del ejecutable.

use crate::fail;
use std::io::Write;
use std::path::{Path, PathBuf};

/// Los archivos de unas carpetas, con el nombre que usa el juego para pedirlos.
/// Las rutas parten de la carpeta del programa.
pub fn collect(dir: &Path, with: &[PathBuf]) -> Vec<(String, PathBuf)> {
    let mut out = vec![];
    let mut todo: Vec<PathBuf> = with.to_vec();
    while let Some(name) = todo.pop() {
        let path = dir.join(&name);
        if path.is_dir() {
            let all = std::fs::read_dir(&path)
                .unwrap_or_else(|e| fail(format!("no se pudo leer `{}`: {e}", path.display())));
            for e in all.flatten() {
                // Los ocultos son del sistema o del editor.
                if !e.file_name().to_string_lossy().starts_with('.') {
                    todo.push(name.join(e.file_name()));
                }
            }
        } else if path.is_file() {
            let clean: Vec<_> =
                name.components().map(|c| c.as_os_str().to_string_lossy()).filter(|c| c != ".").collect();
            if name.is_absolute() || clean.iter().any(|c| c == "..") {
                fail(format!("`{}` tiene que estar en la carpeta del programa", name.display()));
            }
            out.push((clean.join("/"), path));
        } else {
            fail(format!("no existe `{}`", path.display()));
        }
    }
    out.sort();
    out.dedup();
    out
}

/// Agrega los archivos al final de un ejecutable; los lee `lib/asset.h`.
pub fn append(exe: &Path, files: &[(String, PathBuf)]) -> Result<(), String> {
    let say = |e: std::io::Error| format!("no se pudo escribir `{}`: {e}", exe.display());
    let mut at = std::fs::metadata(exe).map_err(say)?.len();
    let mut out = std::fs::OpenOptions::new().append(true).open(exe).map_err(say)?;
    let mut index: Vec<u8> = vec![];
    for (name, path) in files {
        let data = std::fs::read(path).map_err(|e| format!("no se pudo leer `{}`: {e}", path.display()))?;
        out.write_all(&data).map_err(say)?;
        for n in [at, data.len() as u64, name.len() as u64] {
            index.extend(n.to_le_bytes());
        }
        index.extend(name.as_bytes());
        at += data.len() as u64;
    }
    out.write_all(&index).map_err(say)?;
    out.write_all(&at.to_le_bytes()).map_err(say)?;
    out.write_all(&(index.len() as u64).to_le_bytes()).map_err(say)?;
    out.write_all(b"VAMPPACK").map_err(say)
}
