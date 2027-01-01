//! La herramienta `vampire`.

mod arena;
mod ast;
mod cache;
mod check;
mod codegen;
mod debug;
mod diag;
mod doc;
mod export;
mod format;
mod icon;
mod ide;
mod lexer;
mod live;
mod measure;
mod names;
mod pack;
mod packages;
mod parser;
mod parts;
mod phones;
mod project;
mod target;
mod typed;
mod zip;

use diag::{Diag, Source};
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::{exit, Command};

#[global_allocator]
static MEMORY: arena::Arena = arena::Arena;

/// Pila de los hilos que revisan código: alcanza para código muy anidado.
pub const STACK: usize = 256 << 20;

const HELP: &str = "\
Vampire, un lenguaje de programación.

Uso:
  vampire new <nombre>            crea un proyecto
  vampire run [archivo] [...]     ejecuta un programa; el resto son sus argumentos
  vampire live [archivo] [...]    lo ejecuta y aplica tus cambios sin cerrarlo
  vampire build [archivo] [-o x]  crea un ejecutable optimizado; con --with carpeta lleva
                                  adentro los dibujos y sonidos, y con --target windows
                                  lo crea para otro sistema
  vampire export [--target x]     deja el juego listo para repartir, con su ícono
  vampire check [archivo]         revisa el código sin ejecutarlo
  vampire check --json [archivo]  lo mismo, con un mensaje JSON por línea
  vampire check --stdin <archivo> revisa el texto de la entrada como si fuera ese archivo
  vampire test [archivo]          corre las pruebas del archivo
  vampire format [archivos]       ordena espacios y sangrías; con --check solo avisa
  vampire debug [archivo] [...]   lo ejecuta de a una línea, mostrando las variables
  vampire profile [archivo] [...] ejecuta y muestra qué función tarda más
  vampire memory [archivo] [...]  ejecuta y muestra quién usa la memoria
  vampire map [archivo]           resume permisos, tipos y funciones; `vampire map audio`
                                  muestra lo que trae una biblioteca
  vampire add <autor/nombre>      trae una biblioteca de otra persona, desde GitHub
  vampire install                 baja las que faltan; también hay update y remove
  vampire doc [archivo] [-o x]    crea páginas con la documentación del código
  vampire lsp                     conversa con tu editor: sugerencias, tipos y errores
  vampire setup [web|android|ios] trae el compilador de C, si tu equipo no tiene, o
                                  lo que hace falta para navegadores y teléfonos
  vampire serve [carpeta]         muestra una página exportada en tu navegador
  vampire guide [en]              muestra la guía del lenguaje, en español o en inglés
  vampire libs                    muestra las bibliotecas incluidas
  vampire emit-c [archivo]        muestra el código C generado
  vampire clean                   borra los programas guardados para no recompilar

Sin archivo se usa `main.vamp`.";

fn fail(msg: impl std::fmt::Display) -> ! {
    eprintln!("error: {msg}");
    exit(1)
}

pub fn cores() -> usize {
    std::thread::available_parallelism().map_or(1, |n| n.get())
}

fn main() {
    let job = std::thread::Builder::new().stack_size(STACK).spawn(run).expect("no se pudo iniciar");
    if job.join().is_err() {
        exit(70);
    }
}

fn run() {
    let mut args: Vec<OsString> = std::env::args_os().skip(1).collect();
    if args.is_empty() {
        println!("{HELP}");
        return;
    }
    let command = args.remove(0).to_string_lossy().into_owned();
    if ["build", "check", "emit-c"].contains(&command.as_str()) {
        if let Some(i) = args.iter().position(|a| a == "--target") {
            if i + 1 >= args.len() {
                fail("falta el sistema después de `--target`");
            }
            target::choose(&args.remove(i + 1).to_string_lossy());
            args.remove(i);
        }
    }
    // Los programas que se ejecutan desde aquí usan la SDL que vino con Vampire.
    if std::env::var_os("VAMPIRE_SDL").is_none() {
        if let Some(p) = target::sdl_brought(target::host()) {
            std::env::set_var("VAMPIRE_SDL", p);
        }
    }
    // Este elige su destino después, cuando sabe cuál es.
    if command == "export" {
        return export::export(args);
    }
    let _ = parser::TARGET.set(parser::Target {
        os: target::aim().os,
        release: command == "build" || command == "emit-c",
        test: command == "test",
    });
    match command.as_str() {
        "new" => new(&args),
        "run" => {
            let is_file = args.first().is_some_and(|a| Path::new(a).extension().is_some_and(|e| e == "vamp"));
            let file = if is_file { args.remove(0).into() } else { "main.vamp".into() };
            let (sources, p) = load(file);
            need_molly(&sources, &p);
            let (links, parts) = split_quick(&to_c(&p, &sources, false, true), &sources);
            let exe = compile_parts(&parts, &links, &sources);
            let lines = Lines::new(&parts, &sources);
            let mut c = Command::new(&exe.path);
            let status = lines.set(&mut c).args(&args).env("VAMPIRE_DIR", program_dir(&sources)).status();
            drop((exe, lines));
            exit(code(status.unwrap_or_else(|e| fail(format!("no se pudo ejecutar: {e}")))))
        }
        "live" => {
            let is_file = args.first().is_some_and(|a| Path::new(a).extension().is_some_and(|e| e == "vamp"));
            let file = if is_file { args.remove(0).into() } else { "main.vamp".into() };
            live::live(file, args);
        }
        "build" => {
            let mut out = None;
            if let Some(i) = args.iter().position(|a| a == "-o") {
                if i + 1 >= args.len() {
                    fail("falta el nombre del ejecutable después de `-o`");
                }
                out = Some(PathBuf::from(args.remove(i + 1)));
                args.remove(i);
            }
            let mut with = vec![];
            while let Some(i) = args.iter().position(|a| a == "--with") {
                if i + 1 >= args.len() {
                    fail("falta el archivo o la carpeta después de `--with`");
                }
                with.push(PathBuf::from(args.remove(i + 1)));
                args.remove(i);
            }
            let file = only_file(args);
            let out = out.unwrap_or_else(|| default_output(&file));
            let inside = pack::collect(file.parent().unwrap_or(Path::new("")), &with);
            let (sources, p) = load(file);
            need_molly(&sources, &p);
            let exe = compile(&to_c(&p, &sources, false, false), &sources);
            // Se borra antes el anterior: así se puede reemplazar aunque esté abierto.
            let _ = std::fs::remove_file(&out);
            if let Err(e) = std::fs::copy(&exe.path, &out) {
                fail(format!("no se pudo crear `{}`: {e}", out.display()));
            }
            if !inside.is_empty() {
                pack::append(&out, &inside).unwrap_or_else(|e| fail(e));
            }
            println!("Listo: {}", out.display());
        }
        "check" => {
            let json = args.iter().position(|a| a == "--json").map(|i| args.remove(i)).is_some();
            let stdin = args.iter().position(|a| a == "--stdin").map(|i| args.remove(i)).is_some();
            let file = only_file(args);
            let text = stdin.then(|| {
                let mut bytes = vec![];
                if let Err(e) = std::io::Read::read_to_end(&mut std::io::stdin(), &mut bytes) {
                    fail(format!("no se pudo leer la entrada: {e}"));
                }
                bytes
            });
            let start = std::time::Instant::now();
            let (sources, checked) =
                analyze_with(file, text, false, std::env::var_os("VAMPIRE_CHECK_ALL").is_none());
            let time = start.elapsed();
            report(&sources, &checked.diags, json);
            if checked.program.is_none() {
                exit(1);
            }
            if !json {
                let own = sources.iter().filter(|s| !s.name.starts_with(LIBRARY_DIR));
                let lines: usize = own.map(|s| s.text.lines().count()).sum();
                println!("Sin errores: {lines} líneas revisadas en {}.", human(time));
            }
        }
        "test" => test(only_file(args)),
        "map" => {
            let mut file = only_file(args);
            // El nombre solo es el de una biblioteca incluida: `vampire map physics2d`.
            let name = file.display().to_string();
            let library = !file.exists() && is_library(&name);
            let mut text = None;
            if library {
                file = "biblioteca.vamp".into();
                let uses: String = check::permissions().iter().map(|p| format!("use {}\n", p.0)).collect();
                text = Some(format!("---\n{uses}import {name}\n---\n").into_bytes());
            }
            let (sources, checked) = analyze_with(file, text, true, true);
            if !library {
                report(&sources, &checked.diags, false);
            }
            let wanted = Path::new(LIBRARY_DIR).join(format!("{name}.vamp")).display().to_string();
            for (s, lines) in sources.iter().zip(&checked.outline) {
                if if library { s.name != wanted } else { s.name.starts_with(LIBRARY_DIR) } {
                    continue;
                }
                if library {
                    // Solo lo que se puede usar desde afuera.
                    let mut shown = false;
                    for l in lines {
                        let inside = l.text.starts_with(' ');
                        shown = if inside { shown } else { l.text.starts_with("pub ") };
                        if shown && !(inside && l.private) {
                            println!("{}", l.text.trim_start_matches("pub "));
                        }
                    }
                    continue;
                }
                println!("// {}", s.name);
                lines.iter().for_each(|l| println!("{}", l.text));
                println!();
            }
            if checked.program.is_none() {
                exit(1);
            }
        }
        "emit-c" => {
            let (sources, p) = load(only_file(args));
            print!("{}", to_c(&p, &sources, false, false).code);
        }
        "format" => format_files(args),
        "serve" => export::serve(args),
        "setup" => target::setup(args),
        "debug" => debug::debug(args),
        "profile" => measure::measure(false, args),
        "memory" => measure::measure(true, args),
        "add" => packages::add(args),
        "install" => packages::install(),
        "remove" => packages::remove(args),
        "update" => packages::update(),
        "doc" => doc::doc(args),
        "lsp" => ide::serve(),
        "ask" => ide::ask(args),
        "libs" => print!("{}", names::list()),
        "guide" => {
            let english = args.first().is_some_and(|a| a == "en");
            let (en, es) = (include_str!("../docs/en/language.md"), include_str!("../docs/es/lenguaje.md"));
            print!("{}", if english { en } else { es });
        }
        "clean" => {
            if let Some(dir) = cache::dir().filter(|d| d.exists()) {
                if let Err(e) = std::fs::remove_dir_all(&dir) {
                    fail(format!("no se pudo borrar `{}`: {e}", dir.display()));
                }
            }
            println!("Listo: se borraron los programas guardados.");
        }
        "help" | "-h" | "--help" => println!("{HELP}"),
        "version" | "-V" | "--version" => println!("vampire {}", env!("CARGO_PKG_VERSION")),
        c => fail(format!("no existe el comando `{c}`; mira la lista con `vampire help`")),
    }
}

// Lo que viene dentro de la herramienta. LIBRARY: nombre, código y resumen de
// cada biblioteca. AUTO: lo mismo de las funciones de listas y de textos.
// LIBRARY_C: los archivos en C que usan.
include!(concat!(env!("OUT_DIR"), "/library.rs"));
/// Carpeta que aparece en los mensajes sobre esos archivos.
const LIBRARY_DIR: &str = "<vampire>";

fn to_c(p: &typed::Program, sources: &[Source], tests: bool, parts: bool) -> codegen::Output {
    codegen::generate(p, sources, tests, parts).unwrap_or_else(|e| fail(e))
}

/// La carpeta del archivo principal, donde el programa busca sus dibujos y
/// sonidos mientras no tiene un ejecutable propio.
fn program_dir(sources: &[Source]) -> PathBuf {
    let dir = Path::new(&sources[0].name).parent().unwrap_or(Path::new(""));
    std::env::current_dir().unwrap_or_default().join(dir)
}

fn human(t: std::time::Duration) -> String {
    match t.as_micros() {
        us if us < 10_000 => format!("{us} µs"),
        us => format!("{} ms", us / 1000),
    }
}

fn only_file(args: Vec<OsString>) -> PathBuf {
    if args.len() > 1 {
        fail("este comando recibe un solo archivo");
    }
    let path = args.into_iter().next().map_or("main.vamp".into(), PathBuf::from);
    // La carpeta de un juego vale por su archivo principal.
    Some(path.join("main.vamp")).filter(|p| p.is_file()).unwrap_or(path)
}

/// Ordena archivos o carpetas enteras. Con `-` pasa la entrada a la salida.
fn format_files(mut args: Vec<OsString>) {
    let only_look = args.iter().position(|a| a == "--check").map(|i| args.remove(i)).is_some();
    if args.iter().any(|a| a == "-") {
        let mut text = String::new();
        if let Err(e) = std::io::Read::read_to_string(&mut std::io::stdin(), &mut text) {
            fail(format!("no se pudo leer la entrada: {e}"));
        }
        print!("{}", format::format(&text));
        return;
    }
    let mut todo: Vec<PathBuf> = args.into_iter().map(PathBuf::from).collect();
    if todo.is_empty() {
        todo.push(".".into());
    }
    let (mut seen, mut changed) = (0, vec![]);
    while let Some(path) = todo.pop() {
        if path.is_dir() {
            let inner = std::fs::read_dir(&path).into_iter().flatten().filter_map(|e| Some(e.ok()?.path()));
            todo.extend(inner.filter(|p| {
                let name = p.file_name().unwrap_or_default().to_string_lossy();
                !name.starts_with('.') && name != "packages" && (p.is_dir() || name.ends_with(".vamp"))
            }));
            continue;
        }
        let text = std::fs::read_to_string(&path)
            .unwrap_or_else(|e| fail(format!("no se pudo leer `{}`: {e}", path.display())));
        let text: &'static str = text.leak();
        // Uno con errores se deja como está: no se sabe qué quiso decir.
        if let Err(e) = lexer::lex(text, 0).and_then(parser::parse) {
            let sources = [Source::new(path.display().to_string(), text)];
            report(&sources, &[e], false);
            exit(1);
        }
        seen += 1;
        let new = format::format(text);
        if new == text {
            continue;
        }
        if !only_look {
            if let Err(e) = std::fs::write(&path, new) {
                fail(format!("no se pudo escribir `{}`: {e}", path.display()));
            }
        }
        changed.push(path);
    }
    changed.sort();
    changed.iter().for_each(|p| println!("{}", p.display()));
    match (changed.len(), only_look) {
        (0, _) => println!("Todo en orden: {seen} archivos."),
        (n, true) => {
            println!("{n} de {seen} archivos por ordenar; arréglalos con `vampire format`.");
            exit(1)
        }
        (n, false) => println!("Listo: {n} de {seen} archivos ordenados."),
    }
}

fn need_molly(sources: &[Source], p: &typed::Program) {
    if p.molly.is_none() {
        fail(format!("`{}` no tiene un bloque `molly`, que es donde empieza un programa", sources[0].name));
    }
}

fn default_output(file: &Path) -> PathBuf {
    let mut name = file.file_stem().unwrap_or_default().to_os_string();
    if name == "main" {
        // Un proyecto lleva el nombre de su carpeta.
        let full = std::fs::canonicalize(file).ok();
        if let Some(dir) = full.as_ref().and_then(|f| f.parent()?.file_name()) {
            name = dir.to_os_string();
        }
    }
    name.push(target::suffix());
    PathBuf::from(name)
}

// ---- Carga y revisión ----

/// Un archivo por leer: su ruta y quién lo importa.
type Pending = (PathBuf, Option<diag::Span>);

type Parsed = (Source, Result<ast::Module, Diag>);

/// Con `VAMPIRE_LIB`, las bibliotecas se leen de esa carpeta. Sirve para trabajar
/// en ellas sin volver a compilar Vampire.
fn on_disk(name: &Path) -> Option<Vec<u8>> {
    std::fs::read(PathBuf::from(std::env::var_os("VAMPIRE_LIB")?).join(name)).ok()
}

fn is_library(name: &str) -> bool {
    LIBRARY.iter().any(|l| l.0 == name)
        || std::env::var_os("VAMPIRE_LIB")
            .is_some_and(|d| PathBuf::from(d).join(format!("{name}.vamp")).is_file())
}

/// Lee un archivo y lo convierte en un módulo. Con `trust`, de lo que viene con
/// Vampire solo interesan los nombres y los tipos.
fn read(id: usize, file: &Pending, trust: bool) -> Parsed {
    if let Ok(name) = file.0.strip_prefix(LIBRARY_DIR) {
        let name = name.with_extension("");
        let text = match on_disk(&name.with_extension("vamp")) {
            Some(code) => code,
            None => {
                let found = LIBRARY.iter().chain(&AUTO).find(|l| name.as_os_str() == l.0);
                let (_, code, short) = found.unwrap();
                // Al editor le sirven también los comentarios.
                if trust && !ide::is_asking() { *short } else { *code }.into()
            }
        };
        let (source, module) = parse(id, file, Ok(text));
        return (source, module.map(|m| ast::Module { bundled: true, ..m }));
    }
    let text = std::fs::read(&file.0).map_err(|e| match e.kind() {
        std::io::ErrorKind::NotFound => "no existe".to_string(),
        _ => e.to_string(),
    });
    parse(id, file, text)
}

fn parse(id: usize, (path, from): &Pending, text: Result<Vec<u8>, String>) -> Parsed {
    let name = path.display().to_string();
    let text = text.and_then(|t| match t.len() < u32::MAX as usize {
        true => Ok(t),
        false => Err("pesa más de 4 GB".into()),
    });
    let text = text.and_then(|t| String::from_utf8(t).map_err(|_| "no es texto UTF-8".into()));
    match (text, from) {
        (Ok(text), _) => {
            // Se usa hasta que el programa termina, así que no hace falta liberarlo.
            let text: &'static str = text.leak();
            (Source::new(name, text), lexer::lex(text, id).and_then(parser::parse))
        }
        (Err(e), None) => fail(format!("no se pudo leer `{name}`: {e}")),
        (Err(e), Some(span)) => {
            let mut d = Diag::error(format!("no se pudo leer `{name}`: {e}"), *span);
            let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or_default();
            if packages::is_missing(path.parent().unwrap_or(Path::new("")), stem) {
                d = d.help("está en `vampire.toml` pero falta bajarla: corre `vampire install`");
            } else if let Some(library) = names::find(stem) {
                d = d.help(format!(
                    "la biblioteca de Vampire para eso se llama `{library}`; mira todas con `vampire libs`"
                ));
            }
            (Source::new(name, ""), Err(d))
        }
    }
}

/// Lee varios archivos a la vez, repartidos entre los núcleos.
fn read_all(first: usize, files: &[Pending], trust: bool) -> Vec<Parsed> {
    // Las bibliotecas sin su contenido son tan chicas que repartirlas cuesta más.
    let big = files.iter().filter(|f| !(trust && f.0.starts_with(LIBRARY_DIR))).count();
    let cores = if big < 8 { 1 } else { cores() };
    if cores == 1 {
        return files.iter().enumerate().map(|(i, f)| read(first + i, f, trust)).collect();
    }
    let size = files.len().div_ceil(cores);
    std::thread::scope(|s| {
        let jobs: Vec<_> = files
            .chunks(size)
            .enumerate()
            .map(|(n, part)| {
                let job = move || {
                    let ids = first + n * size..;
                    ids.zip(part).map(|(id, f)| read(id, f, trust)).collect::<Vec<_>>()
                };
                let thread = std::thread::Builder::new().stack_size(STACK);
                thread.spawn_scoped(s, job).expect("no se pudo crear un hilo")
            })
            .collect();
        jobs.into_iter().flat_map(|j| j.join().unwrap()).collect()
    })
}

fn analyze(file: PathBuf) -> (Vec<Source>, check::Checked) {
    analyze_with(file, None, false, false)
}

/// `text` reemplaza el contenido del archivo principal, para revisar cambios que
/// aún no se guardan. `outline` pide además el resumen de cada archivo, y `trust`
/// confía en las bibliotecas incluidas.
fn analyze_with(
    file: PathBuf,
    mut text: Option<Vec<u8>>,
    outline: bool,
    trust: bool,
) -> (Vec<Source>, check::Checked) {
    let mut sources = vec![];
    let mut modules: Vec<ast::Module> = vec![];
    let mut diags = vec![];
    let mut queue: Vec<Pending> = vec![(file, None)];
    // Archivos ya vistos, por su ruta real, para no leer ninguno dos veces.
    let mut known: arena::HashMap<PathBuf, usize> = Default::default();

    let mut auto = [None; 2];

    // El archivo principal, luego todo lo que importa, y así sucesivamente.
    while modules.len() < queue.len() {
        let first = modules.len();
        let read = match text.take() {
            Some(text) => vec![parse(0, &queue[0], Ok(text))],
            None => read_all(first, &queue[first..], trust),
        };
        for (i, (source, parsed)) in read.into_iter().enumerate() {
            sources.push(source);
            let mut module = parsed.unwrap_or_else(|d| {
                diags.push(d);
                ast::Module::default()
            });
            if first + i == 0 && ide::is_asking() {
                module.needs = [true; 2];
            }
            if !module.imports.is_empty() {
                let real = |p: &Path| std::fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf());
                if known.is_empty() {
                    known.insert(real(&queue[0].0), 0);
                }
                let dir = queue[first + i].0.parent().unwrap_or(Path::new("")).to_path_buf();
                for import in &mut module.imports {
                    let mut path = dir.join(format!("{}.vamp", import.path.text));
                    // Un archivo del proyecto tiene prioridad sobre la biblioteca.
                    if is_library(import.path.text) && !path.is_file() {
                        path = Path::new(LIBRARY_DIR).join(format!("{}.vamp", import.path.text));
                    }
                    if !path.is_file() && !path.starts_with(LIBRARY_DIR) {
                        path = packages::find(&dir, import.path.text).unwrap_or(path);
                    }
                    import.module = *known.entry(real(&path)).or_insert_with(|| {
                        queue.push((path, Some(import.path.span)));
                        queue.len() - 1
                    });
                }
            }
            modules.push(module);
        }
        for i in 0..2 {
            if modules.len() == queue.len() && auto[i].is_none() && modules.iter().any(|m| m.needs[i]) {
                auto[i] = Some(queue.len());
                queue.push((Path::new(LIBRARY_DIR).join(format!("{}.vamp", AUTO[i].0)), None));
            }
        }
    }
    if !diags.is_empty() {
        let outline = modules.iter().map(|_| vec![]).collect();
        return (sources, check::Checked { program: None, diags, outline });
    }
    // Un `module` dentro de un archivo es como otro archivo, con sus permisos y
    // lo que importa.
    let mut files: Vec<usize> = (0..modules.len()).collect();
    for m in 0..files.len() {
        for (name, mut inner) in std::mem::take(&mut modules[m].inner) {
            inner.bundled = modules[m].bundled;
            inner.uses = modules[m].uses.clone();
            inner.shared = true;
            inner.imports = modules[m]
                .imports
                .iter()
                .map(|i| ast::Import { name: i.name, path: i.path, module: i.module })
                .collect();
            files.push(m);
            let module = modules.len();
            modules[m].imports.push(ast::Import { name, path: name, module });
            modules.push(inner);
        }
    }
    let checked = check::check(&modules, files, auto, outline, trust);
    std::mem::forget(modules);
    (sources, checked)
}

fn report(sources: &[Source], diags: &[Diag], json: bool) {
    const LIMIT: usize = 30;
    for d in diags.iter().take(if json { usize::MAX } else { LIMIT }) {
        let s = &sources[d.span.file as usize];
        if json {
            println!("{}", s.json(d));
        } else {
            eprintln!("{}", s.render(d));
        }
    }
    if !json && diags.len() > LIMIT {
        eprintln!("... y {} mensajes más\n", diags.len() - LIMIT);
    }
}

fn load(file: PathBuf) -> (Vec<Source>, typed::Program) {
    let (sources, checked) = analyze(file);
    report(&sources, &checked.diags, false);
    match checked.program {
        Some(p) => (sources, p),
        None => exit(1),
    }
}

// ---- Compilación ----

struct TempDir(PathBuf);

impl TempDir {
    fn new() -> TempDir {
        let base = std::env::temp_dir();
        for n in 0..1000 {
            let dir = base.join(format!("vampire-{}-{n}", std::process::id()));
            #[cfg_attr(not(unix), allow(unused_mut))]
            let mut b = std::fs::DirBuilder::new();
            #[cfg(unix)]
            std::os::unix::fs::DirBuilderExt::mode(&mut b, 0o700);
            // Falla si ya existe, así que nadie más pudo prepararla.
            match b.create(&dir) {
                Ok(()) => return TempDir(dir),
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
                Err(e) => fail(format!("no se pudo crear una carpeta temporal: {e}")),
            }
        }
        fail("no se pudo crear una carpeta temporal")
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Un archivo con las líneas del programa, para decir dónde falló.
struct Lines(PathBuf, #[allow(dead_code)] Option<TempDir>);

impl Lines {
    /// Queda con los programas guardados, para no crear carpetas cada vez.
    fn new(parts: &parts::Parts, sources: &[Source]) -> Lines {
        let text = Lines::text(parts, sources);
        let name = format!("{}.lineas", cache::hash(text.as_bytes()));
        if let Some(path) = cache::dir().map(|d| d.join(&name)) {
            if path.is_file() || std::fs::write(&path, &text).is_ok() {
                cache::touch(&path);
                return Lines(path, None);
            }
        }
        let dir = TempDir::new();
        let lines = Lines(dir.0.join(&name), Some(dir));
        lines.write(&text);
        lines
    }

    fn text(parts: &parts::Parts, sources: &[Source]) -> String {
        let mut text = String::new();
        for (place, file, line) in parts.lines() {
            text += &format!("{place} {}:{line}\n", sources[file as usize].name);
        }
        text
    }

    fn write(&self, text: &str) {
        if let Err(e) = std::fs::write(&self.0, text) {
            fail(format!("no se pudo preparar el programa: {e}"));
        }
    }

    fn set<'a>(&self, c: &'a mut Command) -> &'a mut Command {
        c.env("VAMPIRE_LINES", &self.0)
    }
}

/// Un programa compilado. Vive en la carpeta de guardados o, si no se puede
/// usar, en una temporal que se borra con él.
struct Exe {
    path: PathBuf,
    /// Ya estaba compilado.
    reused: bool,
    /// Quedó guardado para la próxima vez.
    saved: bool,
    _dir: Option<TempDir>,
}

/// `release` elige entre compilar rápido y crear un programa rápido.
/// Compila el programa como un solo código, lo más rápido y chico posible.
fn compile(program: &codegen::Output, sources: &[Source]) -> Exe {
    compile_with(program, sources, &["-O2", "-finline-limit=400"])
}

fn compile_with(program: &codegen::Output, sources: &[Source], how: &[&str]) -> Exe {
    compile_linked(program, sources, how, &[])
}

/// `extra` son archivos ya compilados que se unen también.
fn compile_linked(program: &codegen::Output, sources: &[Source], how: &[&str], extra: &[PathBuf]) -> Exe {
    // Las funciones chicas se insertan donde se usan: pesa algo más y corre
    // bastante más rápido.
    let mut build = Build::new(&[how, &["-ffunction-sections", "-fdata-sections"]].concat());
    let mut link: Vec<OsString> = vec![];
    if target::aim().os == "linux" {
        link.extend(["-s".into(), "-Wl,--gc-sections".into()]);
    }
    link.extend(build.libraries(&program.links, &program.bridge, sources));
    let mut key = build.key(program.code.as_bytes());
    link.iter().for_each(|f| key.add(f));
    extra.iter().for_each(|f| key.add_file(f));
    link.extend(extra.iter().map(|f| f.as_os_str().to_os_string()));
    let name = format!("{}{}", key.finish(), target::suffix());
    build.once(&name, |b, out| {
        let source = b.temp().join("program.c");
        b.write(&source, program.code.as_bytes());
        let mut c = b.cc.command();
        c.args(&b.flags).arg("-o").arg(out).arg(&source).args(&link);
        if let Err(e) = run_cc(&mut c) {
            b.link_failed(&e, program.links.is_empty());
        }
    })
}

/// Une todo en `out`, sin guardarlo para la próxima vez. Para páginas y teléfonos.
fn compile_to(program: &codegen::Output, sources: &[Source], out: &Path, extra: &[OsString]) {
    let mut build = Build::new(&["-O2", "-ffunction-sections", "-fdata-sections"]);
    let link = build.libraries(&program.links, &program.bridge, sources);
    let source = build.temp().join("program.c");
    build.write(&source, program.code.as_bytes());
    let mut c = build.cc.command();
    c.args(&build.flags).arg("-o").arg(out).arg(&source).args(&link).args(extra);
    if let Err(e) = run_cc(&mut c) {
        build.link_failed(&e, program.links.is_empty());
    }
}

/// Divide un programa para probarlo. Entrega también el código en C que usa.
fn split_quick(program: &codegen::Output, sources: &[Source]) -> (Vec<(String, u32)>, parts::Parts) {
    let library = |m: usize| sources[m].name.starts_with(LIBRARY_DIR);
    (program.links.clone(), parts::split(program, library))
}

fn compile_parts(parts: &parts::Parts, links: &[(String, u32)], sources: &[Source]) -> Exe {
    compile_units(&parts.units(), &parts.bridge, links, sources, &[])
}

/// `more` son opciones para medir el programa.
fn compile_units(
    units: &[parts::Unit],
    bridge: &str,
    links: &[(String, u32)],
    sources: &[Source],
    more: &[&str],
) -> Exe {
    let mut build = Build::quick();
    build.flags.extend(more.iter().map(|f| f.to_string()));
    let mut link: Vec<OsString> = vec![];
    // Lo que está en el programa queda a la vista de los cambios que se le
    // agreguen mientras está abierto.
    if cfg!(target_os = "macos") {
        link.push("-Wl,-export_dynamic".into());
    } else if cfg!(windows) {
        link.push("-Wl,--export-all-symbols".into());
    } else {
        link.push("-rdynamic".into());
    }
    let codes: Vec<&str> = units.iter().map(|u| u.code.as_str()).collect();
    let names: Vec<String> = codes.iter().map(|c| build.key(c.as_bytes()).finish()).collect();
    link.extend(build.libraries(links, bridge, sources));
    let mut key = build.key(b"");
    names.iter().for_each(|n| key.add(n));
    link.iter().for_each(|f| key.add(f));
    let name = format!("{}{}", key.finish(), target::suffix());
    build.once(&name, |b, out| {
        let objects = b.objects(&names, &codes);
        let mut c = b.cc.command();
        c.arg("-o").arg(out).args(objects).args(&link).args(&b.extra);
        if cfg!(windows) {
            let place = b.store.clone().unwrap_or_else(|| b.temp()).join(&name);
            c.arg(imports(&place));
        }
        if let Err(e) = run_cc(&mut c) {
            b.link_failed(&e, links.is_empty());
        }
    })
}

/// En Windows, una biblioteca que usa cosas de un programa necesita una lista
/// de lo que ofrece. Va junto a él.
fn imports(exe: &Path) -> String {
    format!("-Wl,--out-implib,{}", exe.with_extension("lib").display())
}

/// Compila funciones nuevas para un programa abierto. `before` son las
/// bibliotecas que ya abrió.
fn compile_library(code: &str, exe: &Path, before: &[PathBuf], out: &Path) {
    let mut build = Build::quick();
    let source = out.with_extension("c");
    build.write(&source, code.as_bytes());
    let mut c = build.cc.command();
    // Aquí manda el tiempo de compilar.
    c.args(&build.flags).args(["-O0", "-shared", "-o"]).arg(out).arg(&source);
    if cfg!(target_os = "macos") {
        c.args(["-undefined", "dynamic_lookup"]);
    } else if cfg!(windows) {
        c.arg(imports(out)).args(["-Wl,--export-all-symbols", "-static-libgcc"]);
        c.args([exe].into_iter().chain(before.iter().map(|b| b.as_path())).map(|p| p.with_extension("lib")));
    } else {
        c.args(["-nostdlib", "-Wl,-Bsymbolic"]);
    }
    if let Err(e) = run_cc(&mut c) {
        build.link_failed(&e, true);
    }
}

/// Las opciones de una compilación y dónde quedan sus resultados.
struct Build {
    cc: target::Compiler,
    flags: Vec<String>,
    /// Las que pide quien usa Vampire; también sirven para unir.
    extra: Vec<String>,
    /// Carpeta de guardados, si se puede usar.
    store: Option<PathBuf>,
    /// Carpeta temporal; se crea solo si hay algo que compilar.
    dir: Option<TempDir>,
}

impl Build {
    fn new(flags: &[&str]) -> Build {
        let extra = std::env::var("VAMPIRE_CFLAGS").unwrap_or_default();
        let extra: Vec<String> = extra.split_whitespace().map(String::from).collect();
        // Sin juntar cuentas: cada procesador las redondearía distinto.
        let basic = ["-std=gnu11", "-w", "-fno-strict-aliasing", "-ffp-contract=off"];
        let flags = basic.iter().chain(flags).map(|f| f.to_string()).chain(extra.iter().cloned()).collect();
        Build {
            cc: target::compiler(),
            flags,
            extra,
            store: cache::dir().filter(|d| cache::prepare(d)),
            dir: None,
        }
    }

    /// Para probar: compilar y correr rápido a la vez. El programa tiene que
    /// poder saber qué funciones están a medio ejecutar.
    fn quick() -> Build {
        let mut flags = vec!["-O1", "-fno-omit-frame-pointer", "-pipe"];
        if !cfg!(windows) {
            flags.push("-fPIC");
        }
        // Las funciones, en el orden en que se escriben; clang siempre lo hace.
        if !target::compiler().is_clang() {
            flags.push("-fno-toplevel-reorder");
        }
        Build::new(&flags)
    }

    /// Lo que se une al programa: las bibliotecas y el código en C que usa.
    fn libraries(&mut self, links: &[(String, u32)], bridge: &str, sources: &[Source]) -> Vec<OsString> {
        let mut link: Vec<OsString> = vec![];
        if target::aim().os == "windows" {
            // Sin bibliotecas aparte que copiar, y con la misma pila que en Linux.
            link.push("-static".into());
            if !self.cc.is_clang() {
                link.push("-Wl,--stack,8388608".into());
            }
        }
        if !bridge.is_empty() {
            let code = format!("{}{bridge}", include_str!("../runtime/bridge.c"));
            link.push(self.object(code.as_bytes(), None).into());
        }
        let mut libraries: Vec<OsString> = vec![];
        let mut objects: Vec<PathBuf> = vec![];
        for (name, file) in links {
            let from = &sources[*file as usize].name;
            if !name.ends_with(".c") {
                if target::aim().os == "windows" {
                    // Las bibliotecas de otros sí pueden venir como `.dll`.
                    libraries.extend([
                        "-Wl,-Bdynamic".into(),
                        format!("-l{name}").into(),
                        "-Wl,-Bstatic".into(),
                    ]);
                } else {
                    libraries.push(format!("-l{name}").into());
                }
            } else if from.starts_with(LIBRARY_DIR) {
                let code = on_disk(Path::new(name));
                let code = code.unwrap_or_else(|| LIBRARY_C.iter().find(|l| l.0 == name).unwrap().1.into());
                objects.push(self.object(&code, None));
            } else {
                let path = Path::new(from).parent().unwrap_or(Path::new("")).join(name);
                // Si no hay uno propio, puede ser de los que vienen con Vampire.
                match (std::fs::read(&path), LIBRARY_C.iter().find(|l| l.0 == name)) {
                    (Ok(code), _) => objects.push(self.object(&code, Some(&path))),
                    (Err(_), Some(own)) => objects.push(self.object(own.1.as_bytes(), None)),
                    (Err(e), None) => self.fail(format!("no se pudo leer `{}`: {e}", path.display())),
                }
            }
        }
        // Varios archivos pueden usar el mismo `.c`.
        objects.sort();
        objects.dedup();
        link.extend(objects.into_iter().map(OsString::from));
        link.extend(libraries);
        if ["linux", "android"].contains(&target::aim().os) {
            link.push("-ldl".into());
        }
        link.push("-lm".into());
        if !["windows", "web"].contains(&target::aim().os) {
            link.push("-pthread".into());
        }
        link
    }

    fn link_failed(&mut self, e: &str, own: bool) -> ! {
        // Sin código ajeno, el C que no compila es el que escribió Vampire.
        self.fail(match own {
            true => format!("{e}\nel compilador de C falló; esto es una falla de Vampire, no de tu programa"),
            false => format!(
                "{e}\nno se pudo unir el programa con el código en C; revisa los nombres en `extern` \
                 y que las bibliotecas estén instaladas"
            ),
        })
    }

    /// Compila varias partes a la vez. Las que ya están guardadas se reutilizan.
    fn objects(&mut self, names: &[String], codes: &[&str]) -> Vec<PathBuf> {
        let temp = self.temp();
        let saved = |n: &String| self.store.as_ref().map(|s| s.join(format!("{n}.o")));
        let next = std::sync::atomic::AtomicUsize::new(0);
        let failed = std::sync::Mutex::new(None);
        let out: Vec<PathBuf> =
            names.iter().map(|n| saved(n).unwrap_or_else(|| temp.join(format!("{n}.o")))).collect();
        let missing: Vec<usize> = (0..names.len()).filter(|i| !out[*i].is_file()).collect();
        (0..names.len()).filter(|i| !missing.contains(i)).for_each(|i| cache::touch(&out[i]));
        let work = || {
            while let Some(&i) = missing.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed)) {
                let source = temp.join(format!("{}.c", names[i]));
                let built = out[i].with_extension(format!("{}.tmp", std::process::id()));
                let mut c = self.cc.command();
                c.args(&self.flags).arg("-c").arg(&source).arg("-o").arg(&built);
                let result = std::fs::write(&source, codes[i])
                    .map_err(|e| e.to_string())
                    .and_then(|_| run_cc(&mut c))
                    .and_then(|_| std::fs::rename(&built, &out[i]).map_err(|e| e.to_string()));
                if let Err(e) = result {
                    let _ = std::fs::remove_file(&built);
                    *failed.lock().unwrap() = Some(e);
                    return;
                }
            }
        };
        let threads = std::thread::available_parallelism().map_or(1, |n| n.get()).min(missing.len());
        std::thread::scope(|s| {
            for _ in 1..threads {
                s.spawn(work);
            }
            work();
        });
        if let Some(e) = failed.into_inner().unwrap() {
            self.link_failed(&e, true);
        }
        out
    }

    /// Todo lo que influye en el resultado de compilar `code`.
    fn key(&self, code: &[u8]) -> cache::Key {
        let mut key = cache::Key::default();
        key.add_bytes(code);
        key.add_file(&find_program(&self.cc.program));
        self.cc.lead.iter().for_each(|f| key.add(f));
        self.flags.iter().for_each(|f| key.add(f));
        for name in ["CPATH", "C_INCLUDE_PATH", "LIBRARY_PATH", "COMPILER_PATH", "GCC_EXEC_PREFIX"] {
            key.add(std::env::var_os(name).unwrap_or_default());
        }
        key
    }

    fn temp(&mut self) -> PathBuf {
        self.dir.get_or_insert_with(TempDir::new).0.clone()
    }

    fn write(&mut self, path: &Path, code: &[u8]) {
        if let Err(e) = std::fs::write(path, code) {
            self.fail(format!("no se pudo escribir el código C: {e}"));
        }
    }

    /// Entrega el resultado guardado con ese nombre, o lo crea con `make`.
    fn once(&mut self, name: &str, make: impl FnOnce(&mut Build, &Path)) -> Exe {
        let saved = self.store.as_ref().map(|s| s.join(name));
        if let Some(path) = saved.as_ref().filter(|p| p.is_file()) {
            cache::touch(path);
            return Exe { path: path.clone(), reused: true, saved: true, _dir: self.dir.take() };
        }
        let built = self.temp().join(name);
        make(self, &built);
        let Some(path) = saved else {
            return Exe { path: built, reused: false, saved: false, _dir: self.dir.take() };
        };
        // Se copia con otro nombre y luego se renombra: así nadie ve un archivo a medias.
        let store = path.parent().unwrap();
        let partial = store.join(format!("tmp-{}", std::process::id()));
        if std::fs::copy(&built, &partial).and_then(|_| std::fs::rename(&partial, &path)).is_err() {
            let _ = std::fs::remove_file(&partial);
            return Exe { path: built, reused: false, saved: false, _dir: self.dir.take() };
        }
        cache::prune(store);
        Exe { path, reused: false, saved: true, _dir: self.dir.take() }
    }

    /// Compila un archivo `.c` por separado. `path` falta en los que vienen con
    /// Vampire.
    fn object(&mut self, code: &[u8], path: Option<&Path>) -> PathBuf {
        let mut key = self.key(code);
        // La carpeta va tal como se escribió: gcc en Windows no entiende la forma
        // que entrega `canonicalize`, que aquí solo sirve para distinguirlas.
        let dir = path.map(|p| match p.parent() {
            Some(d) if !d.as_os_str().is_empty() => d.to_path_buf(),
            _ => PathBuf::from("."),
        });
        if let Some(dir) = &dir {
            // Puede incluir cualquier otro archivo de C de su carpeta.
            key.add(std::fs::canonicalize(dir).unwrap_or_else(|_| dir.clone()));
            let mut others: Vec<PathBuf> =
                std::fs::read_dir(dir).into_iter().flatten().filter_map(|e| Some(e.ok()?.path())).collect();
            others.retain(|p| p.extension().is_some_and(|e| ["h", "c", "inc"].iter().any(|x| e == *x)));
            others.sort();
            for p in others {
                key.add(&p);
                key.add_bytes(&std::fs::read(&p).unwrap_or_default());
            }
        }
        // Los que vienen con Vampire pueden incluir sus encabezados.
        let headers = if path.is_none() { bundled_headers(code) } else { vec![] };
        headers.iter().for_each(|h| key.add(h.1));
        let name = format!("{}.o", key.finish());
        let mut o = self.once(&name, |b, out| {
            let source = b.temp().join(format!("{name}.c"));
            b.write(&source, code);
            for (name, code) in headers {
                let path = b.temp().join(name);
                let _ = std::fs::create_dir_all(path.parent().unwrap());
                b.write(&path, code.as_bytes());
            }
            let mut c = b.cc.command();
            c.args(&b.flags).arg("-c").arg("-o").arg(out);
            if let (Some(p), Some(dir)) = (path, &dir) {
                c.arg("-I").arg(dir).arg(dir.join(p.file_name().unwrap()));
            } else {
                c.arg(&source);
            }
            if let Err(e) = run_cc(&mut c) {
                let name = path.map_or(name.clone(), |p| p.display().to_string());
                b.fail(format!("{e}\n`{name}` no compila"));
            }
        });
        // Si quedó en la carpeta temporal, tiene que durar hasta unir el programa.
        self.dir = o._dir.take();
        o.path
    }

    /// `fail` cierra el programa sin ejecutar los destructores.
    fn fail(&mut self, msg: impl std::fmt::Display) -> ! {
        self.dir = None;
        fail(msg)
    }
}

/// Los encabezados que usa un código en C de los que vienen con Vampire, y los
/// que usan esos.
fn bundled_headers(code: &[u8]) -> Vec<(&'static str, &'static str)> {
    let mut found: Vec<(&str, &str)> = vec![];
    let mut texts = vec![std::str::from_utf8(code).unwrap_or("")];
    while let Some(text) = texts.pop() {
        for h in LIBRARY_C.iter().filter(|h| h.0.ends_with(".h")) {
            if !found.contains(h) && text.contains(&format!("#include \"{}\"", h.0)) {
                found.push(*h);
                texts.push(h.1);
            }
        }
    }
    found
}

fn run_cc(c: &mut Command) -> Result<(), String> {
    match c.output() {
        Ok(o) if o.status.success() => Ok(()),
        Ok(o) => {
            let text = String::from_utf8_lossy(&o.stderr);
            let mut lines: Vec<&str> = text.trim_end().lines().take(25).collect();
            if text.lines().count() > lines.len() {
                lines.push("...");
            }
            Err(lines.join("\n"))
        }
        Err(e) => fail(format!(
            "no se pudo abrir el compilador de C `{}`: {e}\n\
             Instala gcc o clang, o indica cuál usar con la variable CC.",
            c.get_program().to_string_lossy()
        )),
    }
}

/// Ruta completa de un programa del sistema, si se encuentra.
fn in_path(name: &std::ffi::OsStr) -> Option<PathBuf> {
    let mut file = name.to_os_string();
    if Path::new(name).extension().is_none() {
        file.push(std::env::consts::EXE_SUFFIX);
    }
    let path = std::env::var_os("PATH").unwrap_or_default();
    std::env::split_paths(&path).map(|d| d.join(&file)).find(|p| p.is_file())
}

fn find_program(name: &std::ffi::OsStr) -> PathBuf {
    let direct = PathBuf::from(name);
    if direct.components().count() > 1 {
        return direct;
    }
    let found = in_path(name);
    // `cc` suele ser un enlace: importa el compilador al que apunta.
    found.and_then(|p| std::fs::canonicalize(p).ok()).unwrap_or(direct)
}

fn code(status: std::process::ExitStatus) -> i32 {
    #[cfg(unix)]
    if let Some(s) = std::os::unix::process::ExitStatusExt::signal(&status) {
        return 128 + s;
    }
    status.code().unwrap_or(1)
}

fn test(file: PathBuf) {
    let (sources, checked) = analyze(file);
    report(&sources, &checked.diags, false);
    let Some(p) = checked.program else { exit(1) };
    let count = p.tests.len();
    if count == 0 {
        println!("`{}` no tiene pruebas.", sources[0].name);
        return;
    }
    let (links, parts) = split_quick(&to_c(&p, &sources, true, true), &sources);
    let exe = compile_parts(&parts, &links, &sources);
    let lines = Lines::new(&parts, &sources);
    // Sin permisos, un programa no puede ver nada de afuera: si no cambió, sus
    // pruebas darán lo mismo.
    let mark = exe.path.with_extension("ok");
    if exe.reused && !p.has_permissions && mark.is_file() {
        cache::touch(&mark);
        println!("{count} bien, sin cambios desde la última vez");
        return;
    }
    let assets = program_dir(&sources);
    let mut failed = 0;
    for (i, (name, _)) in p.tests.iter().enumerate() {
        // Cada prueba corre en su propio proceso: si una falla, las demás siguen.
        let mut c = Command::new(&exe.path);
        match lines.set(&mut c).arg(i.to_string()).env("VAMPIRE_DIR", &assets).output() {
            Ok(o) if o.status.success() => println!("bien   {name}"),
            Ok(o) => {
                failed += 1;
                println!("FALLA  {name}");
                for out in [&o.stdout, &o.stderr] {
                    String::from_utf8_lossy(out).lines().for_each(|l| println!("       {l}"));
                }
            }
            Err(e) => fail(format!("no se pudo ejecutar la prueba: {e}")),
        }
    }
    if failed == 0 && exe.saved && !p.has_permissions {
        let _ = std::fs::write(&mark, "");
    }
    drop((exe, lines));
    println!("\n{} bien, {failed} con fallas", count - failed);
    if failed > 0 {
        exit(1);
    }
}

// ---- Proyecto nuevo ----

fn new(args: &[OsString]) {
    let [name] = args else { fail("escribe el nombre del proyecto: `vampire new juego`") };
    let dir = Path::new(name);
    let title = dir.file_name().unwrap_or(name).to_string_lossy().into_owned();
    if let Err(e) = std::fs::create_dir(dir) {
        let why = match e.kind() {
            std::io::ErrorKind::AlreadyExists => "ya existe".into(),
            _ => e.to_string(),
        };
        fail(format!("no se pudo crear `{}`: {why}", dir.display()));
    }
    let files = [
        ("main.vamp", include_str!("../lib/extra/proyecto.vamp").to_string()),
        (".gitignore", format!("/{title}\n/packages\n/export\n")),
        (project::FILE, format!("name = {}\nversion = \"0.1\"\n", diag::quote(&title))),
    ];
    for (file, text) in files {
        if let Err(e) = std::fs::write(dir.join(file), text) {
            fail(format!("no se pudo escribir `{file}`: {e}"));
        }
    }
    println!("Listo. Para probarlo:\n\n  cd {}\n  vampire live", dir.display());
}
