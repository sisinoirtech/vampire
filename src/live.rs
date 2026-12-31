//! `vampire live`: aplica los cambios del código con el programa abierto.
//!
//! Al guardar se compilan solo las funciones que cambiaron, como una biblioteca
//! que el programa abre y empieza a usar; los valores que tenía siguen ahí. Hay
//! cambios que no se pueden hacer así, como agregar un campo a un `struct` que
//! ya está en uso. En esos casos se abre el programa de nuevo.

use crate::arena::{HashMap, HashSet};
use crate::parts::{Func, Parts};
use crate::*;
use std::process::Child;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant, SystemTime};

/// Cada cuánto se mira si cambió un archivo.
const PAUSE: Duration = Duration::from_millis(5);
/// Cuánto se espera a que el programa tome un cambio.
const PATIENCE: Duration = Duration::from_secs(2);

/// Una versión del programa que se está ejecutando, con sus cambios.
struct Running {
    child: Child,
    /// Solo para que no se borre mientras está en uso.
    exe: Exe,
    /// Lo que hace hoy cada función, y las que ya tienen su variable.
    funcs: HashMap<String, String>,
    types: HashMap<String, String>,
    defines: HashSet<String>,
    bridge: String,
    tasks: bool,
    links: Vec<(String, u32)>,
    /// Bibliotecas con cambios que ya abrió.
    changes: Vec<PathBuf>,
    /// Los archivos en C que usa, como estaban al abrirlo.
    c_files: Vec<(PathBuf, Stamp)>,
}

enum Outcome {
    Applied(Vec<String>),
    /// No cambió nada de lo que hace el programa.
    Same,
    /// Hay que abrirlo de nuevo, y por qué.
    Reopen(String),
}

/// Después de tantos cambios se dejan de guardar las líneas de versiones viejas.
const MAX_CHANGES: usize = 200;

type Stamp = Option<(SystemTime, u64)>;

struct Live {
    file: PathBuf,
    args: Vec<OsString>,
    dir: TempDir,
    lines: Lines,
    /// Archivos del programa y cuándo cambiaron.
    watched: Vec<(PathBuf, Stamp)>,
    count: usize,
}

pub fn live(file: PathBuf, args: Vec<OsString>) {
    listen_ctrl_c();
    let dir = TempDir::new();
    let lines = Lines(dir.0.join("lineas"), None);
    let mut l = Live { file, args, dir, lines, watched: vec![], count: 0 };
    let mut running: Option<Running> = None;
    let mut start = Instant::now();
    let mut first = true;
    loop {
        if let Some((sources, program)) = l.read() {
            let (links, parts) = split_quick(&program, &sources);
            // Primero las de ahora: valen más que las de versiones anteriores.
            let mut lines = Lines::text(&parts, &sources);
            if l.count < MAX_CHANGES {
                lines += &std::fs::read_to_string(&l.lines.0).unwrap_or_default();
            }
            l.lines.write(&lines);
            let outcome = match &mut running {
                Some(r) => l.change(r, &parts, &links),
                None => Outcome::Reopen(String::new()),
            };
            match outcome {
                Outcome::Same => {}
                Outcome::Applied(names) => {
                    eprintln!("Cambio aplicado en {}: {}", human(start.elapsed()), names.join(", "));
                }
                Outcome::Reopen(why) => {
                    if let Some(mut old) = running.take() {
                        let _ = old.child.kill();
                        let _ = old.child.wait();
                    }
                    running = Some(l.open(parts, links, &sources));
                    let time = human(start.elapsed());
                    match (first, why.as_str()) {
                        (true, _) => eprintln!("Guarda un cambio y lo verás al instante. Ctrl+C para salir."),
                        (_, "") => eprintln!("Programa abierto de nuevo en {time}."),
                        _ => eprintln!("Programa abierto de nuevo en {time}: {why}."),
                    }
                    first = false;
                }
            }
        }
        // Espera a que cambie un archivo o a que el programa termine.
        loop {
            if CLOSE.load(Ordering::Relaxed) {
                if let Some(mut r) = running {
                    let _ = r.child.kill();
                    let _ = r.child.wait();
                }
                drop(l);
                exit(130);
            }
            if l.changed() {
                start = Instant::now();
                break;
            }
            let ended = running.as_mut().and_then(|r| r.child.try_wait().ok().flatten());
            if let Some(status) = ended {
                if status.success() {
                    return;
                }
                running = None;
                eprintln!("El programa se cerró por un error. Guarda un cambio para abrirlo de nuevo.");
            }
            std::thread::sleep(PAUSE);
        }
    }
}

impl Live {
    /// Revisa el programa. Si tiene errores los muestra, y sigue abierta la
    /// versión anterior.
    fn read(&mut self) -> Option<(Vec<Source>, codegen::Output)> {
        let (sources, checked) = analyze(self.file.clone());
        report(&sources, &checked.diags, false);
        let own = sources.iter().map(|s| &s.name).filter(|n| !n.starts_with(LIBRARY_DIR));
        let mut files: Vec<PathBuf> = own.map(PathBuf::from).collect();
        let program = checked.program.filter(|p| {
            if p.molly.is_none() {
                eprintln!("Falta `molly {{ }}`: es donde empieza el programa.");
            }
            p.molly.is_some()
        });
        let program = program.map(|p| to_c(&p, &sources, false, true));
        for (name, from) in program.iter().flat_map(|p| &p.links) {
            let from = &sources[*from as usize].name;
            if name.ends_with(".c") && !from.starts_with(LIBRARY_DIR) {
                files.push(Path::new(from).parent().unwrap_or(Path::new("")).join(name));
            }
        }
        if program.is_none() {
            // Con errores no se sabe qué más importa: se siguen mirando los de antes.
            files.extend(self.watched.iter().map(|w| w.0.clone()));
        }
        files.sort();
        files.dedup();
        let old = std::mem::take(&mut self.watched);
        self.watched = files
            .into_iter()
            .map(|f| {
                // Si cambió mientras se revisaba, hay que revisarlo otra vez.
                let stamp = old.iter().find(|o| o.0 == f).map_or_else(|| stamp(&f), |o| o.1);
                (f, stamp)
            })
            .collect();
        program.map(|p| (sources, p))
    }

    /// Si cambió algún archivo. Espera a que terminen de escribirlo.
    fn changed(&mut self) -> bool {
        let mut any = false;
        loop {
            let mut now = false;
            for (file, old) in &mut self.watched {
                let new = stamp(file);
                if new != *old {
                    *old = new;
                    now = true;
                }
            }
            if !now {
                return any;
            }
            any = true;
            std::thread::sleep(Duration::from_millis(2));
        }
    }

    fn open(&mut self, parts: Parts, links: Vec<(String, u32)>, sources: &[Source]) -> Running {
        let units = parts.units();
        let exe = compile_units(&units, &parts.bridge, &links, sources, &[]);
        for f in ["cambio", "respuesta"] {
            let _ = std::fs::remove_file(self.dir.0.join(f));
        }
        let mut c = Command::new(&exe.path);
        c.args(&self.args).env("VAMPIRE_DIR", program_dir(sources)).env("VAMPIRE_LIVE", &self.dir.0);
        let child = self.lines.set(&mut c).spawn();
        let child = child.unwrap_or_else(|e| fail(format!("no se pudo ejecutar: {e}")));
        Running {
            child,
            exe,
            defines: units.iter().flat_map(|u| &u.defines).cloned().collect(),
            funcs: parts.funcs.into_iter().map(|f| (f.name, f.text)).collect(),
            types: parts.types,
            bridge: parts.bridge,
            tasks: parts.tasks,
            links,
            changes: vec![],
            c_files: self.c_files(),
        }
    }

    fn change(&mut self, r: &mut Running, new: &Parts, links: &[(String, u32)]) -> Outcome {
        if r.tasks != new.tasks {
            return Outcome::Reopen("cambió el uso de tareas".into());
        }
        if r.bridge != new.bridge || r.links != links || r.c_files != self.c_files() {
            return Outcome::Reopen("cambió el código en C que usa".into());
        }
        if let Some(t) = new.types.iter().find(|t| r.types.get(t.0).is_some_and(|old| old != t.1)) {
            return Outcome::Reopen(format!("cambió la forma de `{}`", plain_name(t.0)));
        }
        let mut names = vec![];
        let mut dirty: Vec<bool> = vec![];
        for f in &new.funcs {
            let old = r.funcs.get(&f.name);
            dirty.push(old != Some(&f.text));
            if old.is_some_and(|t| *t != f.text) {
                names.push(plain_name(&f.name));
            }
        }
        if !dirty.contains(&true) {
            return Outcome::Same;
        }
        // Una constante ya calculada se calcula de nuevo si cambió algo de lo que usa.
        for i in 0..dirty.len() {
            dirty[i] |= new.funcs[i].name.starts_with("const$") && reaches(&new.funcs, i, &dirty);
        }
        let is_molly = |f: &Func| f.name.starts_with("fn$molly$");
        if new.funcs.iter().zip(&dirty).any(|(f, d)| *d && is_molly(f)) {
            return Outcome::Reopen("cambió `molly`, que se está ejecutando".into());
        }

        let changed: Vec<usize> = (0..dirty.len()).filter(|i| dirty[*i]).collect();
        let unit = new.patch(&changed, &r.defines);
        self.count += 1;
        let library = self.dir.0.join(format!("cambio{}{}", self.count, std::env::consts::DLL_SUFFIX));
        compile_library(&unit.code, &r.exe.path, &r.changes, &library);

        // El programa mira si aparece este archivo; al renombrarlo, lo ve completo.
        let (note, answer) = (self.dir.0.join("cambio"), self.dir.0.join("respuesta"));
        let _ = std::fs::remove_file(&answer);
        let ready = self.dir.0.join("cambio.tmp");
        let path = library.to_string_lossy().into_owned();
        if std::fs::write(&ready, path).and_then(|_| std::fs::rename(&ready, &note)).is_err() {
            return Outcome::Reopen("no se pudo enviar el cambio".into());
        }
        let start = Instant::now();
        let answer = loop {
            if let Ok(a) = std::fs::read_to_string(&answer) {
                break a;
            }
            if !matches!(r.child.try_wait(), Ok(None)) {
                return Outcome::Reopen("ya se había cerrado".into());
            }
            if start.elapsed() > PATIENCE {
                return Outcome::Reopen("no estaba en un `while` donde recibir el cambio".into());
            }
            std::thread::sleep(Duration::from_micros(500));
        };
        match answer.as_str() {
            "listo" => {}
            "en uso" => return Outcome::Reopen(format!("`{}` se está ejecutando", names.join("`, `"))),
            why => return Outcome::Reopen(why.trim_end().into()),
        }
        r.changes.push(library);
        r.defines.extend(unit.defines);
        r.types.extend(new.types.iter().map(|(k, v)| (k.clone(), v.clone())));
        for i in changed {
            r.funcs.insert(new.funcs[i].name.clone(), new.funcs[i].text.clone());
        }
        if names.is_empty() {
            names.push("funciones nuevas".into());
        }
        Outcome::Applied(names)
    }

    fn c_files(&self) -> Vec<(PathBuf, Stamp)> {
        self.watched.iter().filter(|w| w.0.extension().is_some_and(|e| e == "c")).cloned().collect()
    }
}

/// Si `from` usa, directamente o no, alguna función marcada.
fn reaches(funcs: &[Func], from: usize, dirty: &[bool]) -> bool {
    let mut seen = vec![false; funcs.len()];
    let mut todo = vec![from];
    while let Some(i) = todo.pop() {
        for &u in &funcs[i].uses {
            if dirty[u] {
                return true;
            }
            if !std::mem::replace(&mut seen[u], true) {
                todo.push(u);
            }
        }
    }
    false
}

/// El nombre como se escribió: `fn$Juego_u2e_mover$1$` es `Juego.mover`.
fn plain_name(name: &str) -> String {
    let mut rest = name.split('$').nth(1).unwrap_or(name);
    let mut out = String::new();
    while let Some(i) = rest.find("_u") {
        let hex = rest[i + 2..].split('_').next().unwrap();
        let c = u32::from_str_radix(hex, 16).ok().and_then(char::from_u32);
        let end = i + 2 + hex.len();
        match c.filter(|_| rest[end..].starts_with('_')) {
            Some(c) => {
                out += &rest[..i];
                out.push(c);
                rest = &rest[end + 1..];
            }
            None => {
                out += &rest[..i + 2];
                rest = &rest[i + 2..];
            }
        }
    }
    out + rest
}

fn stamp(file: &Path) -> Stamp {
    let m = std::fs::metadata(file).ok()?;
    Some((m.modified().ok()?, m.len()))
}

static CLOSE: AtomicBool = AtomicBool::new(false);

/// Con Ctrl+C se sale con normalidad, borrando la carpeta temporal.
#[cfg(unix)]
fn listen_ctrl_c() {
    extern "C" fn close(_: i32) {
        CLOSE.store(true, Ordering::Relaxed);
    }
    extern "C" {
        fn signal(number: i32, handler: extern "C" fn(i32)) -> usize;
    }
    // SIGINT y SIGTERM.
    unsafe {
        signal(2, close);
        signal(15, close);
    }
}

#[cfg(windows)]
fn listen_ctrl_c() {
    extern "system" fn close(_: u32) -> i32 {
        CLOSE.store(true, Ordering::Relaxed);
        1
    }
    #[link(name = "kernel32")]
    extern "system" {
        fn SetConsoleCtrlHandler(handler: extern "system" fn(u32) -> i32, add: i32) -> i32;
    }
    unsafe {
        SetConsoleCtrlHandler(close, 1);
    }
}

#[cfg(not(any(unix, windows)))]
fn listen_ctrl_c() {}
