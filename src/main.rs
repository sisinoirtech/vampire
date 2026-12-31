//! La herramienta `vampire`.

mod arena;
mod ast;
mod cache;
mod check;
mod codegen;
mod diag;
mod lexer;
mod parser;
mod typed;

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
  vampire build [archivo] [-o x]  crea un ejecutable optimizado
  vampire check [archivo]         revisa el código sin ejecutarlo
  vampire check --json [archivo]  lo mismo, con un mensaje JSON por línea
  vampire check --stdin <archivo> revisa el texto de la entrada como si fuera ese archivo
  vampire test [archivo]          corre las pruebas del archivo
  vampire map [archivo]           resume permisos, tipos y funciones
  vampire guide                   muestra la guía del lenguaje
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
    match command.as_str() {
        "new" => new(&args),
        "run" => {
            let is_file = args.first().is_some_and(|a| Path::new(a).extension().is_some_and(|e| e == "vamp"));
            let file = if is_file { args.remove(0).into() } else { "main.vamp".into() };
            let (sources, p) = load(file);
            need_molly(&sources, &p);
            let exe = compile(&to_c(&p, &sources, false), &sources, false);
            let status =
                Command::new(&exe.path).args(&args).env("VAMPIRE_DIR", program_dir(&sources)).status();
            drop(exe);
            exit(code(status.unwrap_or_else(|e| fail(format!("no se pudo ejecutar: {e}")))))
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
            let file = only_file(args);
            let out = out.unwrap_or_else(|| default_output(&file));
            let (sources, p) = load(file);
            need_molly(&sources, &p);
            let exe = compile(&to_c(&p, &sources, false), &sources, true);
            // Se borra antes el anterior: así se puede reemplazar aunque esté abierto.
            let _ = std::fs::remove_file(&out);
            if let Err(e) = std::fs::copy(&exe.path, &out) {
                fail(format!("no se pudo crear `{}`: {e}", out.display()));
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
            let (sources, checked) = analyze_with(file, text, false);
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
            let (sources, checked) = analyze_with(only_file(args), None, true);
            report(&sources, &checked.diags, false);
            for (s, lines) in sources.iter().zip(&checked.outline) {
                if s.name.starts_with(LIBRARY_DIR) {
                    continue;
                }
                println!("// {}", s.name);
                lines.iter().for_each(|l| println!("{l}"));
                println!();
            }
            if checked.program.is_none() {
                exit(1);
            }
        }
        "emit-c" => {
            let (sources, p) = load(only_file(args));
            print!("{}", to_c(&p, &sources, false).code);
        }
        "guide" => print!("{}", include_str!("../docs/lenguaje.md")),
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

/// Archivos que vienen dentro de la herramienta y se usan con `import`.
const LIBRARY: &[(&str, &str)] = &[
    ("camera", include_str!("../lib/camera.vamp")),
    ("grid", include_str!("../lib/grid.vamp")),
    ("image", include_str!("../lib/image.vamp")),
    ("math", include_str!("../lib/math.vamp")),
    ("queue", include_str!("../lib/queue.vamp")),
    ("random", include_str!("../lib/random.vamp")),
    ("sound", include_str!("../lib/sound.vamp")),
    ("sprite", include_str!("../lib/sprite.vamp")),
    ("vec", include_str!("../lib/vec.vamp")),
    ("window", include_str!("../lib/window.vamp")),
];
/// Archivos de C que usan esas bibliotecas.
const LIBRARY_C: &[(&str, &str)] = &[
    ("asset.h", include_str!("../lib/asset.h")),
    ("font.h", include_str!("../lib/font.h")),
    ("image.c", include_str!("../lib/image.c")),
    ("sdl.h", include_str!("../lib/sdl.h")),
    ("sound.c", include_str!("../lib/sound.c")),
    ("window.c", include_str!("../lib/window.c")),
];
const LISTS: &str = include_str!("../lib/lists.vamp");
/// Carpeta que aparece en los mensajes sobre esos archivos.
const LIBRARY_DIR: &str = "<vampire>";

fn to_c(p: &typed::Program, sources: &[Source], tests: bool) -> codegen::Output {
    codegen::generate(p, sources, tests).unwrap_or_else(|e| fail(e))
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
    args.into_iter().next().map_or("main.vamp".into(), PathBuf::from)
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
    name.push(std::env::consts::EXE_SUFFIX);
    PathBuf::from(name)
}

// ---- Carga y revisión ----

/// Un archivo por leer: su ruta y quién lo importa.
type Pending = (PathBuf, Option<diag::Span>);

type Parsed = (Source, Result<ast::Module, Diag>);

/// Lee un archivo y lo convierte en un módulo.
fn read(id: usize, file: &Pending) -> Parsed {
    if let Ok(name) = file.0.strip_prefix(LIBRARY_DIR) {
        let name = name.with_extension("");
        let found = LIBRARY.iter().find(|l| name.as_os_str() == l.0);
        let (source, module) = parse(id, file, Ok(found.map_or(LISTS, |l| l.1).into()));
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
            let d = Diag::error(format!("no se pudo leer `{name}`: {e}"), *span);
            (Source::new(name, ""), Err(d))
        }
    }
}

/// Lee varios archivos a la vez, repartidos entre los núcleos.
fn read_all(first: usize, files: &[Pending]) -> Vec<Parsed> {
    let cores = if files.len() < 8 { 1 } else { cores() };
    if cores == 1 {
        return files.iter().enumerate().map(|(i, f)| read(first + i, f)).collect();
    }
    let size = files.len().div_ceil(cores);
    std::thread::scope(|s| {
        let jobs: Vec<_> = files
            .chunks(size)
            .enumerate()
            .map(|(n, part)| {
                let job = move || {
                    let ids = first + n * size..;
                    ids.zip(part).map(|(id, f)| read(id, f)).collect::<Vec<_>>()
                };
                let thread = std::thread::Builder::new().stack_size(STACK);
                thread.spawn_scoped(s, job).expect("no se pudo crear un hilo")
            })
            .collect();
        jobs.into_iter().flat_map(|j| j.join().unwrap()).collect()
    })
}

fn analyze(file: PathBuf) -> (Vec<Source>, check::Checked) {
    analyze_with(file, None, false)
}

/// `text` reemplaza el contenido del archivo principal, para revisar cambios que
/// aún no se guardan. `outline` pide además el resumen de cada archivo.
fn analyze_with(file: PathBuf, mut text: Option<Vec<u8>>, outline: bool) -> (Vec<Source>, check::Checked) {
    let mut sources = vec![];
    let mut modules: Vec<ast::Module> = vec![];
    let mut diags = vec![];
    let mut queue: Vec<Pending> = vec![(file, None)];
    // Archivos ya vistos, por su ruta real, para no leer ninguno dos veces.
    let mut known: arena::HashMap<PathBuf, usize> = Default::default();

    let mut lists = None;

    // El archivo principal, luego todo lo que importa, y así sucesivamente.
    while modules.len() < queue.len() {
        let first = modules.len();
        let read = match text.take() {
            Some(text) => vec![parse(0, &queue[0], Ok(text))],
            None => read_all(first, &queue[first..]),
        };
        for (i, (source, parsed)) in read.into_iter().enumerate() {
            sources.push(source);
            let mut module = parsed.unwrap_or_else(|d| {
                diags.push(d);
                ast::Module::default()
            });
            if !module.imports.is_empty() {
                let real = |p: &Path| std::fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf());
                if known.is_empty() {
                    known.insert(real(&queue[0].0), 0);
                }
                let dir = queue[first + i].0.parent().unwrap_or(Path::new("")).to_path_buf();
                for import in &mut module.imports {
                    let mut path = dir.join(format!("{}.vamp", import.name.text));
                    // Un archivo del proyecto tiene prioridad sobre la biblioteca.
                    if LIBRARY.iter().any(|l| l.0 == import.name.text) && !path.is_file() {
                        path = Path::new(LIBRARY_DIR).join(format!("{}.vamp", import.name.text));
                    }
                    import.module = *known.entry(real(&path)).or_insert_with(|| {
                        queue.push((path, Some(import.name.span)));
                        queue.len() - 1
                    });
                }
            }
            modules.push(module);
        }
        if modules.len() == queue.len() && lists.is_none() && modules.iter().any(|m| m.needs_lists) {
            lists = Some(queue.len());
            queue.push((Path::new(LIBRARY_DIR).join("lists.vamp"), None));
        }
    }
    if !diags.is_empty() {
        let outline = vec![vec![]; modules.len()];
        return (sources, check::Checked { program: None, diags, outline });
    }
    let checked = check::check(&modules, lists, outline);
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
fn compile(program: &codegen::Output, sources: &[Source], release: bool) -> Exe {
    let cc = c_compiler();
    let mut flags: Vec<String> = vec!["-std=gnu11".into(), "-w".into(), "-fno-strict-aliasing".into()];
    // Las funciones chicas se insertan donde se usan: pesa algo más y corre
    // bastante más rápido.
    let more: &[&str] = match release {
        true => &["-O2", "-finline-limit=400", "-ffunction-sections", "-fdata-sections"],
        false => &["-O0"],
    };
    flags.extend(more.iter().map(|f| f.to_string()));
    if let Ok(extra) = std::env::var("VAMPIRE_CFLAGS") {
        flags.extend(extra.split_whitespace().map(String::from));
    }
    let mut build = Build { cc, flags, store: cache::dir().filter(|d| cache::prepare(d)), dir: None };

    // Lo que solo importa al unir las partes.
    let mut link: Vec<OsString> = vec![];
    if release && cfg!(target_os = "linux") {
        link.extend(["-s".into(), "-Wl,--gc-sections".into()]);
    }
    if cfg!(windows) {
        // Sin bibliotecas aparte que copiar, y con la misma pila que en Linux.
        link.push("-static".into());
        if !build.cc.to_string_lossy().contains("clang") {
            link.push("-Wl,--stack,8388608".into());
        }
    }
    if !program.bridge.is_empty() {
        let code = format!("{}{}", include_str!("../runtime/bridge.c"), program.bridge);
        link.push(build.object(code.as_bytes(), None).into());
    }
    let mut libraries: Vec<OsString> = vec![];
    let mut objects: Vec<PathBuf> = vec![];
    for (name, file) in &program.links {
        let from = &sources[*file as usize].name;
        if !name.ends_with(".c") {
            if cfg!(windows) {
                // Las bibliotecas de otros sí pueden venir como `.dll`.
                libraries.extend(["-Wl,-Bdynamic".into(), format!("-l{name}").into(), "-Wl,-Bstatic".into()]);
            } else {
                libraries.push(format!("-l{name}").into());
            }
        } else if from.starts_with(LIBRARY_DIR) {
            let code = LIBRARY_C.iter().find(|l| l.0 == name).unwrap().1;
            objects.push(build.object(code.as_bytes(), None));
        } else {
            let path = Path::new(from).parent().unwrap_or(Path::new("")).join(name);
            let code = std::fs::read(&path)
                .unwrap_or_else(|e| build.fail(format!("no se pudo leer `{}`: {e}", path.display())));
            objects.push(build.object(&code, Some(&path)));
        }
    }
    // Varios archivos pueden usar el mismo `.c`.
    objects.sort();
    objects.dedup();
    link.extend(objects.into_iter().map(OsString::from));
    link.extend(libraries);
    if cfg!(target_os = "linux") {
        link.push("-ldl".into());
    }
    link.push("-lm".into());

    let mut key = build.key(program.code.as_bytes());
    link.iter().for_each(|f| key.add(f));
    let name = format!("{}{}", key.finish(), std::env::consts::EXE_SUFFIX);
    build.once(&name, |b, out| {
        let source = b.temp().join("program.c");
        b.write(&source, program.code.as_bytes());
        let mut c = Command::new(&b.cc);
        c.args(&b.flags).arg("-o").arg(out).arg(&source).args(&link);
        if let Err(e) = run_cc(&mut c) {
            // Sin código ajeno, el C que no compila es el que escribió Vampire.
            b.fail(match program.links.is_empty() {
                true => {
                    format!("{e}\nel compilador de C falló; esto es una falla de Vampire, no de tu programa")
                }
                false => format!(
                    "{e}\nno se pudo unir el programa con el código en C; revisa los nombres en `extern` \
                     y que las bibliotecas estén instaladas"
                ),
            });
        }
    })
}

/// Las opciones de una compilación y dónde quedan sus resultados.
struct Build {
    cc: OsString,
    flags: Vec<String>,
    /// Carpeta de guardados, si se puede usar.
    store: Option<PathBuf>,
    /// Carpeta temporal; se crea solo si hay algo que compilar.
    dir: Option<TempDir>,
}

impl Build {
    /// Todo lo que influye en el resultado de compilar `code`.
    fn key(&self, code: &[u8]) -> cache::Key {
        let mut key = cache::Key::default();
        key.add_bytes(code);
        key.add_file(&find_program(&self.cc));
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
        let headers = LIBRARY_C.iter().filter(|l| path.is_none() && l.0.ends_with(".h"));
        headers.clone().for_each(|h| key.add(h.1));
        let name = format!("{}.o", key.finish());
        let mut o = self.once(&name, |b, out| {
            let source = b.temp().join(format!("{name}.c"));
            b.write(&source, code);
            for (name, code) in headers {
                let path = b.temp().join(name);
                b.write(&path, code.as_bytes());
            }
            let mut c = Command::new(&b.cc);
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

/// El compilador de C que indica la variable CC o el primero que haya.
fn c_compiler() -> OsString {
    if let Some(cc) = std::env::var_os("CC").filter(|c| !c.is_empty()) {
        return cc;
    }
    let names = ["cc", "gcc", "clang"];
    names.into_iter().find(|n| in_path(n.as_ref()).is_some()).unwrap_or("cc").into()
}

fn in_path(name: &std::ffi::OsStr) -> Option<PathBuf> {
    let mut file = name.to_os_string();
    if Path::new(name).extension().is_none() {
        file.push(std::env::consts::EXE_SUFFIX);
    }
    let path = std::env::var_os("PATH").unwrap_or_default();
    std::env::split_paths(&path).map(|d| d.join(&file)).find(|p| p.is_file())
}

/// Ruta completa de un programa del sistema, si se encuentra.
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
    let exe = compile(&to_c(&p, &sources, true), &sources, false);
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
        match Command::new(&exe.path).arg(i.to_string()).env("VAMPIRE_DIR", &assets).output() {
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
    drop(exe);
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
    let files =
        [("main.vamp", include_str!("template.vamp").to_string()), (".gitignore", format!("/{title}\n"))];
    for (file, text) in files {
        if let Err(e) = std::fs::write(dir.join(file), text) {
            fail(format!("no se pudo escribir `{file}`: {e}"));
        }
    }
    println!("Listo. Para probarlo:\n\n  cd {}\n  vampire run", dir.display());
}
