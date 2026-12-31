//! Junta las bibliotecas de `lib/` para que vayan dentro del programa.

use std::fmt::Write;
use std::path::Path;

#[path = "src/signatures.rs"]
mod signatures;

/// Las funciones que no hace falta importar.
const AUTO: [&str; 2] = ["lists", "texts"];

fn names(dir: &Path, ends: &[&str]) -> Vec<String> {
    let files = std::fs::read_dir(dir).unwrap().map(|f| f.unwrap().file_name().into_string().unwrap());
    let mut names: Vec<String> = files.filter(|n| ends.iter().any(|e| n.ends_with(e))).collect();
    names.sort_unstable();
    names
}

fn main() {
    println!("cargo:rerun-if-changed=lib");
    println!("cargo:rerun-if-changed=src/signatures.rs");
    let root = std::env::var("CARGO_MANIFEST_DIR").unwrap();
    let lib = Path::new(&root).join("lib");
    let entry = |file: &str| {
        let code = std::fs::read_to_string(lib.join(file)).unwrap().replace("\r\n", "\n");
        let short = signatures::signatures(&code);
        format!("({:?}, {code:?}, {short:?}),\n", file.trim_end_matches(".vamp"))
    };
    let mut out = String::from("const LIBRARY: &[(&str, &str, &str)] = &[\n");
    for n in names(&lib, &[".vamp"]) {
        if !AUTO.contains(&n.trim_end_matches(".vamp")) {
            out += &entry(&n);
        }
    }
    out += "];\nconst AUTO: [(&str, &str, &str); 2] = [\n";
    for n in AUTO {
        out += &entry(&format!("{n}.vamp"));
    }
    out += "];\nconst LIBRARY_C: &[(&str, &str)] = &[\n";
    let others = names(&lib.join("third_party"), &[".h"]);
    for n in names(&lib, &[".c", ".h"]).into_iter().chain(others.iter().map(|n| format!("third_party/{n}"))) {
        let code = std::fs::read_to_string(lib.join(&n)).unwrap().replace("\r\n", "\n");
        writeln!(out, "({n:?}, {code:?}),").unwrap();
    }
    out += "];\n";
    std::fs::write(Path::new(&std::env::var("OUT_DIR").unwrap()).join("library.rs"), out).unwrap();
}
