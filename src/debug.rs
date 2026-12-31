//! `vampire debug`: detener el programa, mirar las variables y avanzar de a una
//! línea. En la terminal, o desde un editor con `--dap`.

use crate::diag::quote;
use crate::ide::Json;
use crate::{codegen, fail, TempDir};
use std::ffi::OsString;
use std::io::{BufRead, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{exit, Child, Command, Stdio};
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// Un programa abierto para depurarlo; ver `runtime/debug.c`.
struct Session {
    child: Child,
    dir: TempDir,
    /// Archivo y línea de cada parada.
    points: Vec<(String, usize)>,
}

#[derive(Default, Clone)]
struct Stop {
    /// `step`, `breakpoint` o `error` con su mensaje.
    why: String,
    /// Función, archivo y línea, desde la de más adentro.
    frames: Vec<(String, String, usize)>,
    /// Nombre, tipo y valor.
    vars: Vec<(String, String, String)>,
}

/// Compila el programa con las preguntas del depurador.
fn build(file: PathBuf) -> (crate::Exe, PathBuf) {
    let (sources, p) = crate::load(file);
    crate::need_molly(&sources, &p);
    codegen::DEBUG.store(true, Ordering::Relaxed);
    let exe = crate::compile_with(&crate::to_c(&p, &sources, false, false), &sources, &["-O0"]);
    (exe, crate::program_dir(&sources))
}

impl Session {
    fn start(exe: &Path, place: &Path, args: &[OsString], piped: bool) -> Session {
        let dir = TempDir::new();
        let mut c = Command::new(exe);
        c.args(args).env("VAMPIRE_DEBUG", &dir.0).env("VAMPIRE_DIR", place);
        if piped {
            c.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
        }
        let child = c.spawn().unwrap_or_else(|e| fail(format!("no se pudo ejecutar: {e}")));
        Session { child, dir, points: vec![] }
    }

    /// Le dice qué hacer: `run`, `step`, `next`, `out`, `pause`, `same` o `quit`.
    fn order(&self, what: &str) {
        let mut text: String = self.points.iter().map(|(f, l)| format!("b {f}:{l}\n")).collect();
        text += what;
        text.push('\n');
        let temp = self.dir.0.join("orden.tmp");
        let _ = std::fs::write(&temp, text).and_then(|_| std::fs::rename(&temp, self.dir.0.join("orden")));
    }

    /// Dónde se detuvo, si hay novedades.
    fn stopped(&self) -> Option<Stop> {
        let path = self.dir.0.join("parada");
        let bytes = std::fs::read(&path).ok()?;
        let _ = std::fs::remove_file(&path);
        let text = String::from_utf8_lossy(&bytes);
        let mut lines = text.lines();
        let mut stop = Stop { why: lines.next()?.into(), ..Stop::default() };
        for l in lines {
            if let Some(f) = l.strip_prefix("f ") {
                let (name, place) = f.split_once('\t')?;
                let (file, line) = place.rsplit_once(':')?;
                stop.frames.push((name.into(), file.into(), line.parse().unwrap_or(0)));
            } else if let Some(v) = l.strip_prefix("v ") {
                let mut parts = v.splitn(3, '\t').map(String::from);
                stop.vars.push((parts.next()?, parts.next()?, parts.next().unwrap_or_default()));
            }
        }
        Some(stop)
    }
}

pub fn debug(mut args: Vec<OsString>) {
    if args.first().is_some_and(|a| a == "--dap") {
        return serve();
    }
    let is_file = args.first().is_some_and(|a| Path::new(a).extension().is_some_and(|e| e == "vamp"));
    let file: PathBuf = if is_file { args.remove(0).into() } else { "main.vamp".into() };
    let main = file.display().to_string();
    let (exe, place) = build(file);
    let mut s = Session::start(&exe.path, &place, &args, false);
    println!("Depurando {main}. Escribe `h` para ver qué se puede hacer.");
    s.order("step");
    terminal(&mut s, &main);
    let _ = s.child.wait();
}

const COMMANDS: &str = "\
  n          avanza una línea
  s          avanza, entrando en la función que se llama
  o          sigue hasta salir de esta función
  c          sigue hasta la próxima parada
  b 12       pone o quita una parada en la línea 12; `b jefe.vamp:12` en otro archivo
  v          muestra las variables; `v vida` muestra una
  w          por dónde se llegó hasta aquí
  l          muestra el código cercano
  q          termina";

fn terminal(s: &mut Session, main: &str) {
    let input = std::io::stdin();
    let mut last = String::from("n");
    loop {
        let stop = loop {
            if let Some(stop) = s.stopped() {
                break stop;
            }
            if let Ok(Some(status)) = s.child.try_wait() {
                println!("El programa terminó{}.", if status.success() { "" } else { " con un error" });
                return;
            }
            std::thread::sleep(Duration::from_millis(3));
        };
        let here = stop.frames.first().cloned().unwrap_or_default();
        if stop.why.starts_with("error") {
            println!("El programa está por cerrarse por ese error.");
        } else if stop.why == "breakpoint" {
            println!("Parada en {}:{}", here.1, here.2);
        }
        show_code(&here.1, here.2, 0);
        loop {
            print!("({}) ", here.0);
            let _ = std::io::stdout().flush();
            let mut line = String::new();
            if input.lock().read_line(&mut line).unwrap_or(0) == 0 {
                line = "q".into();
            }
            // Enter solo repite lo anterior.
            let line = if line.trim().is_empty() { last.clone() } else { line.trim().to_string() };
            last.clone_from(&line);
            let (word, rest) = line.split_once(' ').unwrap_or((&line, ""));
            let order = match word {
                "n" | "next" => "next",
                "s" | "step" => "step",
                "o" | "out" => "out",
                "c" | "continue" => "run",
                "q" | "quit" => "quit",
                "b" | "break" => {
                    let (file, n) = rest.trim().rsplit_once(':').unwrap_or((&here.1, rest.trim()));
                    match n.parse::<usize>() {
                        Ok(n) => {
                            // En otro archivo se escribe solo su nombre.
                            let base = Path::new(main).parent().unwrap_or(Path::new(""));
                            let near = base.join(file).display().to_string();
                            let file =
                                if file != here.1 && Path::new(&near).is_file() { near } else { file.into() };
                            let p = (file, n);
                            match s.points.iter().position(|q| *q == p) {
                                Some(i) => {
                                    s.points.remove(i);
                                    println!("Sin parada en {}:{}", p.0, p.1);
                                }
                                None => {
                                    println!("Parada en {}:{}", p.0, p.1);
                                    s.points.push(p);
                                }
                            }
                        }
                        Err(_) => s.points.iter().for_each(|(f, l)| println!("  {f}:{l}")),
                    }
                    continue;
                }
                "v" | "vars" | "p" => {
                    let wanted = rest.trim();
                    let mut any = false;
                    for (name, ty, value) in stop.vars.iter().filter(|v| wanted.is_empty() || v.0 == wanted) {
                        println!("  {name}: {ty} = {value}");
                        any = true;
                    }
                    if !any {
                        println!(
                            "  no hay ninguna{}",
                            if wanted.is_empty() { String::new() } else { format!(" `{wanted}` a la vista") }
                        );
                    }
                    continue;
                }
                "w" | "where" => {
                    stop.frames.iter().for_each(|(n, f, l)| println!("  {n}  {f}:{l}"));
                    continue;
                }
                "l" | "list" => {
                    show_code(&here.1, here.2, 5);
                    continue;
                }
                _ => {
                    println!("{COMMANDS}");
                    continue;
                }
            };
            s.order(order);
            break;
        }
    }
}

fn show_code(file: &str, line: usize, around: usize) {
    let text = std::fs::read_to_string(file).unwrap_or_default();
    for (i, l) in text.lines().enumerate().map(|(i, l)| (i + 1, l)) {
        if i + around >= line && i <= line + around {
            println!("{} {i:4} │ {l}", if i == line { "→" } else { " " });
        }
    }
}

// ---- Para editores: el protocolo DAP ----

struct Adapter {
    out: Mutex<usize>,
    session: Mutex<Option<Session>>,
    stop: Mutex<Stop>,
    /// Lo que pidió el editor antes de que el programa existiera.
    points: Mutex<Vec<(String, usize)>>,
}

impl Adapter {
    /// Cada mensaje lleva su número y su largo.
    fn send(&self, body: String) {
        let mut n = self.out.lock().unwrap();
        *n += 1;
        let body = format!("{{\"seq\":{n},{body}}}");
        let mut out = std::io::stdout().lock();
        let _ = write!(out, "Content-Length: {}\r\n\r\n{body}", body.len());
        let _ = out.flush();
    }

    fn event(&self, name: &str, body: &str) {
        self.send(format!("\"type\":\"event\",\"event\":\"{name}\",\"body\":{body}"));
    }

    fn order(&self, what: &str) {
        if let Some(s) = &mut *self.session.lock().unwrap() {
            s.points.clone_from(&self.points.lock().unwrap());
            s.order(what);
        }
    }
}

/// La ruta completa, que es como la nombra el editor.
fn full(place: &Path, file: &str) -> String {
    let p = place.join(file);
    std::fs::canonicalize(&p).unwrap_or(p).display().to_string()
}

fn serve() {
    let a = Arc::new(Adapter {
        out: Mutex::new(0),
        session: Mutex::new(None),
        stop: Mutex::default(),
        points: Mutex::default(),
    });
    let mut input = std::io::stdin().lock();
    let mut program: Option<(crate::Exe, PathBuf, Vec<OsString>, bool)> = None;
    // El nombre con que se compiló cada archivo, según su ruta completa.
    let cwd = std::env::current_dir().unwrap_or_default();
    while let Some(m) = crate::ide::read_message(&mut input) {
        let command = m.get("command").text().to_string();
        let p = m.get("arguments");
        let mut body = String::from("{}");
        let mut problem = None;
        let mut order = None;
        match command.as_str() {
            "initialize" => {
                body = "{\"supportsConfigurationDoneRequest\":true,\"supportsTerminateRequest\":true}".into();
            }
            "launch" => {
                let file = PathBuf::from(p.get("program").text());
                let args = p.get("args").list().iter().map(|a| a.text().into()).collect();
                match compile_apart(&file) {
                    Ok(()) => {
                        let (exe, place) = build(file);
                        program = Some((exe, place, args, *p.get("stopOnEntry") == Json::Bool(true)));
                    }
                    Err(e) => problem = Some(e),
                }
            }
            "setBreakpoints" => {
                let file = p.get("source").get("path").text().to_string();
                let lines: Vec<usize> =
                    p.get("breakpoints").list().iter().map(|b| b.get("line").number()).collect();
                let all: Vec<_> =
                    lines.iter().map(|l| format!("{{\"verified\":true,\"line\":{l}}}")).collect();
                body = format!("{{\"breakpoints\":[{}]}}", all.join(","));
                let mut points = a.points.lock().unwrap();
                points.retain(|p| p.0 != file);
                points.extend(lines.into_iter().map(|l| (file.clone(), l)));
                drop(points);
                // Con el programa detenido no hace falta que siga.
                order = Some("same");
            }
            "configurationDone" => {
                if let Some((exe, place, args, entry)) = program.take() {
                    launch(&a, exe, place, args, entry);
                }
            }
            "threads" => body = "{\"threads\":[{\"id\":1,\"name\":\"molly\"}]}".into(),
            "stackTrace" => {
                let stop = a.stop.lock().unwrap();
                let all: Vec<_> = stop.frames.iter().enumerate().map(|(i, (name, file, line))| {
                    let path = full(&cwd, file);
                    let short = Path::new(file).file_name().unwrap_or_default().to_string_lossy().into_owned();
                    format!(
                        "{{\"id\":{i},\"name\":{},\"line\":{line},\"column\":1,\"source\":{{\"name\":{},\"path\":{}}}}}",
                        quote(name), quote(&short), quote(&path)
                    )
                }).collect();
                body = format!("{{\"stackFrames\":[{}],\"totalFrames\":{}}}", all.join(","), all.len());
            }
            "scopes" => {
                // Solo se conocen las variables de la función donde se detuvo.
                let first = p.get("frameId").number() == 0;
                let one = "{\"name\":\"Variables\",\"variablesReference\":1,\"expensive\":false}";
                body = format!("{{\"scopes\":[{}]}}", if first { one } else { "" });
            }
            "variables" => {
                let stop = a.stop.lock().unwrap();
                let show = |(n, t, v): &(String, String, String)| {
                    format!(
                        "{{\"name\":{},\"value\":{},\"type\":{},\"variablesReference\":0}}",
                        quote(n),
                        quote(v),
                        quote(t)
                    )
                };
                body = format!(
                    "{{\"variables\":[{}]}}",
                    stop.vars.iter().map(show).collect::<Vec<_>>().join(",")
                );
            }
            "evaluate" => {
                let stop = a.stop.lock().unwrap();
                match stop.vars.iter().find(|v| v.0 == p.get("expression").text().trim()) {
                    Some((_, t, v)) => {
                        body = format!(
                            "{{\"result\":{},\"type\":{},\"variablesReference\":0}}",
                            quote(v),
                            quote(t)
                        )
                    }
                    None => problem = Some("no hay ninguna variable con ese nombre a la vista".into()),
                }
            }
            "continue" => order = Some("run"),
            "next" => order = Some("next"),
            "stepIn" => order = Some("step"),
            "stepOut" => order = Some("out"),
            "pause" => order = Some("pause"),
            "disconnect" | "terminate" => {
                if let Some(s) = &mut *a.session.lock().unwrap() {
                    let _ = s.child.kill();
                }
            }
            _ => problem = Some(format!("no existe `{command}`")),
        }
        let head = format!(
            "\"type\":\"response\",\"request_seq\":{},\"command\":{}",
            m.get("seq").number(),
            quote(&command)
        );
        a.send(match &problem {
            None => format!("{head},\"success\":true,\"body\":{body}"),
            Some(e) => format!("{head},\"success\":false,\"message\":{}", quote(e)),
        });
        if command == "launch" && problem.is_none() {
            // Recién ahora puede mandar las paradas.
            a.event("initialized", "{}");
        }
        if let Some(o) = order {
            // Las paradas se comparan con el nombre con que se compiló cada archivo.
            a.order(o);
        }
        if command == "disconnect" {
            exit(0);
        }
    }
}

/// Los errores del programa cerrarían al adaptador: se buscan antes en otro proceso.
fn compile_apart(file: &Path) -> Result<(), String> {
    let me = std::env::current_exe().map_err(|e| e.to_string())?;
    let o = Command::new(me).arg("check").arg(file).output().map_err(|e| e.to_string())?;
    if o.status.success() {
        return Ok(());
    }
    Err(String::from_utf8_lossy(&o.stderr).into_owned())
}

fn launch(a: &Arc<Adapter>, exe: crate::Exe, place: PathBuf, args: Vec<OsString>, entry: bool) {
    let mut s = Session::start(&exe.path, &place, &args, true);
    // Lo que escribe el programa va a la consola del editor.
    for (kind, pipe) in [
        ("stdout", s.child.stdout.take().map(|p| Box::new(p) as Box<dyn Read + Send>)),
        ("stderr", s.child.stderr.take().map(|p| Box::new(p) as Box<dyn Read + Send>)),
    ] {
        let (a, mut pipe) = (a.clone(), pipe.unwrap());
        std::thread::spawn(move || {
            let mut data = vec![0; 8192];
            let mut left: Vec<u8> = vec![];
            while let Ok(n @ 1..) = pipe.read(&mut data) {
                left.extend(&data[..n]);
                // Una letra puede llegar partida.
                let good = match std::str::from_utf8(&left) {
                    Ok(t) => t.len(),
                    Err(e) if e.error_len().is_none() => e.valid_up_to(),
                    Err(_) => left.len(),
                };
                let text = String::from_utf8_lossy(&left[..good]).into_owned();
                left.drain(..good);
                a.event("output", &format!("{{\"category\":\"{kind}\",\"output\":{}}}", quote(&text)));
            }
        });
    }
    *a.session.lock().unwrap() = Some(s);
    a.order(if entry { "step" } else { "run" });
    let a = a.clone();
    std::thread::spawn(move || {
        // El ejecutable vive mientras alguien lo tenga.
        let _exe = exe;
        loop {
            std::thread::sleep(Duration::from_millis(5));
            let mut session = a.session.lock().unwrap();
            let Some(s) = &mut *session else { return };
            if let Some(stop) = s.stopped() {
                drop(session);
                let (reason, text) = match stop.why.strip_prefix("error ") {
                    Some(e) => ("exception", format!(",\"text\":{}", quote(e))),
                    None => (stop.why.as_str(), String::new()),
                };
                let body =
                    format!("{{\"reason\":\"{reason}\",\"threadId\":1,\"allThreadsStopped\":true{text}}}");
                *a.stop.lock().unwrap() = stop.clone();
                a.event("stopped", &body);
                continue;
            }
            if let Ok(Some(status)) = s.child.try_wait() {
                drop(session);
                // Lo último que escribió puede venir en camino.
                std::thread::sleep(Duration::from_millis(60));
                a.event("exited", &format!("{{\"exitCode\":{}}}", crate::code(status)));
                a.event("terminated", "{}");
                return;
            }
        }
    });
}
