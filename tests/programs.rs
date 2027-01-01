//! Pruebas de punta a punta: compilan programas Vampire y comparan resultados.
//!
//! - `run/`: el programa termina bien y muestra lo que dice su `.out`.
//! - `errors/`: cada línea con `//! mensaje` debe producir ese mensaje, y
//!   ninguna otra línea debe producir uno.
//! - `panics/`: el programa se detiene con el mensaje de su `//!`.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

fn vampire(args: &[&str], file: &Path, input: &str, flags: &str) -> Output {
    let mut child = Command::new(env!("CARGO_BIN_EXE_vampire"))
        .args(args)
        .arg(file)
        .env("VAMPIRE_CFLAGS", flags)
        // Sin guardar resultados: cada prueba compila de verdad.
        .env("VAMPIRE_CACHE_DIR", "")
        // Los archivos que crea un programa de prueba no quedan en el proyecto.
        .current_dir(std::env::temp_dir())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    // El programa puede terminar sin leer su entrada.
    let _ = child.stdin.take().unwrap().write_all(input.as_bytes());
    child.wait_with_output().unwrap()
}

fn files(dir: &str) -> Vec<PathBuf> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join(dir);
    let mut out: Vec<PathBuf> = std::fs::read_dir(dir).unwrap().map(|e| e.unwrap().path()).collect();
    out.retain(|p| p.extension().is_some_and(|e| e == "vamp"));
    out.sort();
    assert!(!out.is_empty());
    out
}

fn text(b: &[u8]) -> String {
    String::from_utf8_lossy(b).into_owned()
}

/// Detectores de errores de memoria, si el compilador de C los tiene.
fn sanitizers() -> &'static str {
    const FLAGS: &str = "-fsanitize=address,undefined -fno-sanitize-recover=all";
    let file = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/run/entrada.vamp");
    let ok = vampire(&["run"], &file, "", FLAGS).status.success();
    if ok {
        FLAGS
    } else {
        eprintln!("sin detectores de memoria");
        ""
    }
}

#[test]
fn programs_print_what_is_expected() {
    let flags = sanitizers();
    let files = files("tests/run");
    let check = |file: &Path| {
        // Los archivos sin `.out` solo existen para que otros los importen.
        let Ok(expected) = std::fs::read_to_string(file.with_extension("out")) else { return };
        let input = std::fs::read_to_string(file.with_extension("in")).unwrap_or_default();
        let o = vampire(&["run"], file, &input, flags);
        assert_eq!(text(&o.stderr), "", "{}", file.display());
        assert_eq!(text(&o.stdout), expected, "{}", file.display());
        assert!(o.status.success(), "{}", file.display());
    };
    std::thread::scope(|s| {
        for k in 0..3 {
            let (files, check) = (&files, &check);
            s.spawn(move || files.iter().skip(k).step_by(3).for_each(|f| check(f)));
        }
    });
}

#[test]
fn optimized_programs_behave_the_same() {
    let dir = std::env::temp_dir().join(format!("vampire-test-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    for name in ["basico", "listas", "objetos", "textos", "lib_datos", "lib_patrones", "lib_physics2d"] {
        let file = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("tests/run/{name}.vamp"));
        let exe = dir.join(name);
        let o = vampire(&["build", "-o", exe.to_str().unwrap()], &file, "", "");
        assert!(o.status.success(), "{}", text(&o.stderr));
        let o = Command::new(&exe).output().unwrap();
        let expected = std::fs::read_to_string(file.with_extension("out")).unwrap();
        assert_eq!(text(&o.stdout), expected, "{name}");
    }
    std::fs::remove_dir_all(&dir).unwrap();
}

/// Línea y mensaje de cada `//!`.
fn marks(file: &Path) -> Vec<(usize, String)> {
    let code = std::fs::read_to_string(file).unwrap();
    let lines = code.lines().enumerate();
    lines.filter_map(|(i, l)| Some((i + 1, l.split_once("//! ")?.1.to_string()))).collect()
}

#[test]
fn errors_point_at_the_right_line() {
    for file in files("tests/errors") {
        let o = vampire(&["check", "--json"], &file, "", "");
        let out = text(&o.stdout);
        let marks = marks(&file);
        let found: Vec<&str> = out.lines().collect();
        for (line, message) in &marks {
            let at = format!("\"line\":{line},");
            let ok = found.iter().any(|f| f.contains(&at) && f.contains(message.as_str()));
            assert!(ok, "{}:{line}: falta «{message}» en\n{out}", file.display());
        }
        assert_eq!(found.len(), marks.len(), "{}: sobran mensajes\n{out}", file.display());
    }
}

#[test]
fn panics_explain_what_happened() {
    for file in files("tests/panics") {
        let o = vampire(&["run"], &file, "", "");
        let err = text(&o.stderr);
        let (line, message) = marks(&file).remove(0);
        assert_eq!(o.status.code(), Some(101), "{}: {err}", file.display());
        assert!(err.contains(&message), "{}: {err}", file.display());
        if !file.ends_with("recursion.vamp") {
            assert!(err.contains(&format!(":{line}: ")), "{}: {err}", file.display());
        }
        assert_eq!(text(&o.stdout), "antes\n", "{}", file.display());
    }
}

#[test]
fn examples_pass_their_own_tests() {
    for file in files("examples") {
        let o = vampire(&["test"], &file, "", "");
        assert!(o.status.success(), "{}\n{}{}", file.display(), text(&o.stdout), text(&o.stderr));
    }
    // Juegos enteros: sus mecánicas, y un robot que los termina.
    for game in ["molly", "solsticio"] {
        let file = Path::new(env!("CARGO_MANIFEST_DIR")).join("examples").join(game).join("pruebas.vamp");
        let o = vampire(&["test"], &file, "", "");
        assert!(o.status.success(), "{game}\n{}{}", text(&o.stdout), text(&o.stderr));
    }
}

/// No mide la velocidad exacta, que depende del equipo: detecta si revisar un
/// archivo grande pasa a tardar de más, por ejemplo cien veces más por línea.
#[test]
fn checking_a_large_file_stays_fast() {
    let mut code = String::from("molly { print(f0(1)) }\n");
    for i in 0..5000 {
        code += &format!("fn f{i}(n: int) -> int {{\n    var t = n\n    for k in 0..9 {{ t += k * {i} }}\n    return t\n}}\n");
    }
    let file = std::env::temp_dir().join(format!("vampire-grande-{}.vamp", std::process::id()));
    std::fs::write(&file, code).unwrap();
    let start = std::time::Instant::now();
    let o = vampire(&["check"], &file, "", "");
    let time = start.elapsed();
    std::fs::remove_file(&file).unwrap();
    assert!(o.status.success(), "{}", text(&o.stderr));
    assert!(time.as_secs() < 5, "25.000 líneas tardaron {time:?}");
}

/// Un programa guardado no debe usarse si el código cambió.
#[test]
fn saved_programs_follow_the_code() {
    let dir = std::env::temp_dir().join(format!("vampire-cache-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("a.vamp");
    let vampire = |command: &str| {
        let mut c = Command::new(env!("CARGO_BIN_EXE_vampire"));
        let o = c.arg(command).arg(&file).env("VAMPIRE_CACHE_DIR", dir.join("cache")).output().unwrap();
        text(&o.stdout)
    };
    let write = |n: i32| {
        let code = format!("test \"t\" {{ assert {n} < 3 }}\nmolly {{ print({n}) }}\n");
        std::fs::write(&file, code).unwrap();
    };
    write(1);
    assert_eq!(vampire("run"), "1\n");
    assert_eq!(vampire("run"), "1\n");
    assert!(vampire("test").contains("1 bien, 0 con fallas"));
    assert!(vampire("test").contains("sin cambios"));
    write(5);
    assert_eq!(vampire("run"), "5\n");
    for _ in 0..2 {
        assert!(vampire("test").contains("0 bien, 1 con fallas"));
    }
    write(1);
    assert_eq!(vampire("run"), "1\n");
    std::fs::remove_dir_all(&dir).unwrap();
}

/// Todo bloque ```vampire de la documentación debe pasar la revisión.
#[test]
fn documentation_examples_are_valid() {
    let dir = std::env::temp_dir().join(format!("vampire-docs-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let docs = [
        "README.md",
        "README.es.md",
        "docs/en/language.md",
        "docs/en/games.md",
        "docs/es/lenguaje.md",
        "docs/es/juegos.md",
    ];
    for doc in docs {
        let doc_text = std::fs::read_to_string(root.join(doc)).unwrap().replace("\r\n", "\n");
        let blocks: Vec<&str> =
            doc_text.split("```vampire\n").skip(1).map(|b| b.split("```").next().unwrap()).collect();
        assert!(!blocks.is_empty(), "{doc}");
        for code in blocks {
            let file = dir.join("ejemplo.vamp");
            std::fs::write(&file, code).unwrap();
            let o = vampire(&["check"], &file, "", "");
            assert!(o.status.success(), "{doc}:\n{code}\n{}", text(&o.stderr));
        }
    }
    std::fs::remove_dir_all(&dir).unwrap();
    // Todas las bibliotecas están en las dos listas.
    for doc in ["docs/en/libraries.md", "docs/es/bibliotecas.md"] {
        let list = std::fs::read_to_string(root.join(doc)).unwrap();
        for file in files("lib") {
            let name = file.file_stem().unwrap().to_string_lossy().into_owned();
            // Las de listas y textos son parte del lenguaje.
            let own = ["lists", "texts"].contains(&name.as_str());
            assert!(own || list.contains(&format!("[`{name}`]")), "falta `{name}` en {doc}");
        }
    }
}

/// Los editores revisan así un archivo con cambios sin guardar.
#[test]
fn unsaved_text_replaces_the_file() {
    let file = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/run/archivos.vamp");
    let saved = std::fs::read_to_string(&file).unwrap();
    let check = |code: &str| vampire(&["check", "--json", "--stdin"], &file, code, "");
    // Los archivos importados se buscan junto al original.
    let o = check(&saved);
    assert_eq!((text(&o.stdout), o.status.success()), (String::new(), true), "{}", text(&o.stderr));
    let o = check(&saved.replace("print(p)", "print(pp)"));
    assert!(text(&o.stdout).contains("no existe `pp`"));
    // También sirve para un archivo que todavía no existe.
    let o = vampire(&["check", "--stdin"], Path::new("/no/existe.vamp"), "molly { }", "");
    assert!(o.status.success(), "{}", text(&o.stderr));
}

/// Windows explica de otra forma que una ruta es una carpeta.
#[cfg(unix)]
#[test]
fn reading_a_folder_is_an_error() {
    let file = std::env::temp_dir().join(format!("vampire-carpeta-{}.vamp", std::process::id()));
    std::fs::write(&file, "---\nuse files\n---\nmolly { print(files.read(\"/\")) }\n").unwrap();
    let o = vampire(&["run"], &file, "", "");
    std::fs::remove_file(&file).unwrap();
    assert_eq!(text(&o.stdout), "Error(\"no se pudo leer `/`: es una carpeta\")\n");
}

/// Usa SDL sin pantalla ni parlantes. Donde no está instalado no se puede
/// probar, salvo que `VAMPIRE_TEST_SDL` diga que tendría que estar.
///
/// Sin pantalla no hay OpenGL, así que del 3D solo se prueba que compile y avise.
/// Con `VAMPIRE_TEST_3D` se dibuja de verdad, y se compara con el archivo `.3d`.
#[test]
fn windows_images_and_sounds_work() {
    for file in files("tests/window") {
        let draws = std::env::var_os("VAMPIRE_TEST_3D").is_some() && file.with_extension("3d").exists();
        let expected =
            std::fs::read_to_string(file.with_extension(if draws { "3d" } else { "out" })).unwrap();
        let mut c = Command::new(env!("CARGO_BIN_EXE_vampire"));
        if !draws {
            c.env("SDL_VIDEO_DRIVER", "dummy").env("SDL_RENDER_DRIVER", "software");
        }
        let o = c
            .arg("run")
            .arg(&file)
            .env("VAMPIRE_CACHE_DIR", "")
            .env("SDL_AUDIO_DRIVER", "dummy")
            // Los archivos se encuentran aunque se ejecute desde otra carpeta.
            .current_dir(std::env::temp_dir())
            .output()
            .unwrap();
        let out = text(&o.stdout);
        assert!(o.status.success(), "{}: {out}{}", file.display(), text(&o.stderr));
        if out.ends_with("sin SDL\n") && std::env::var_os("VAMPIRE_TEST_SDL").is_none() {
            eprintln!("SDL 3 no está instalado; no se probó {}", file.display());
            continue;
        }
        assert_eq!(out, expected, "{}", file.display());
    }
}

/// Los cambios se aplican sin cerrar el programa, y conservan sus valores.
#[test]
fn live_changes_keep_the_program_open() {
    let dir = std::env::temp_dir().join(format!("vampire-live-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("vivo.vamp");
    let base = "\
---
use time
---
let TASA = 1
let TABLA = [TASA, 2]
struct Caja {
    n: int
    fn texto(self) -> text { return \"uno {self.n > 0}\" }
}
fn paso(n: int) -> int { return n + 1 }
molly {
    var c = Caja(n: 0)
    while true {
        c.n = paso(c.n)
        print(\"{c.texto()} {TABLA} {c.n > 40}\")
        time.wait(0.01)
        if c.n > 3000 { panic(\"nadie lo cerró\") }
    }
}
";
    std::fs::write(&file, base).unwrap();
    let mut child = Command::new(env!("CARGO_BIN_EXE_vampire"))
        .arg("live")
        .arg(&file)
        .env("VAMPIRE_CACHE_DIR", dir.join("cache"))
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    // Todo lo que escriben el programa y `vampire live`, a medida que llega.
    let seen = std::sync::Arc::new(std::sync::Mutex::new(String::new()));
    let pipes: [Box<dyn std::io::Read + Send>; 2] =
        [Box::new(child.stdout.take().unwrap()), Box::new(child.stderr.take().unwrap())];
    for pipe in pipes {
        let seen = seen.clone();
        std::thread::spawn(move || {
            for line in std::io::BufRead::lines(std::io::BufReader::new(pipe)).map_while(Result::ok) {
                *seen.lock().unwrap() += &(line + "\n");
            }
        });
    }
    let mut problem = None;
    let mut wait = |what: &str| {
        let start = std::time::Instant::now();
        while problem.is_none() {
            if seen.lock().unwrap().contains(what) {
                return;
            }
            if start.elapsed().as_secs() > 30 {
                problem = Some(format!("no apareció `{what}`"));
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
    };
    // Que ya haya contado un rato: así se nota si el valor se pierde.
    wait("uno true [1, 2] true");
    let mut code = base.to_string();
    let mut change = |from: &str, to: &str, what: &str| {
        seen.lock().unwrap().clear();
        assert!(code.contains(from));
        code = code.replace(from, to);
        std::fs::write(&file, &code).unwrap();
        wait(what);
    };
    change("uno {", "dos {", "dos true [1, 2] true");
    // Una constante que se calcula a partir de otra, y que usa `molly`.
    change("TASA = 1", "TASA = 7", "dos true [7, 2] true");
    change("return n + 1", "return mas(n)", "no existe la función `mas`");
    change("fn paso", "fn mas(n: int) -> int { return n + 1 }\nfn paso", "Cambio aplicado");
    change("dos {", "tres {", "tres true [7, 2] true");
    let same = !seen.lock().unwrap().contains("de nuevo");
    // Con otra forma los valores no sirven: se abre otra vez.
    change("    n: int\n", "    n: int\n    m: int = 0\n", "de nuevo");
    change("tres {", "cuatro {", "cuatro true [7, 2] false");
    change("return n + 1", "panic(\"adiós\")", "se cerró por un error");
    let end = seen.lock().unwrap().clone();
    let _ = child.kill();
    let _ = child.wait();
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(problem, None, "{end}");
    assert!(same, "un cambio simple cerró el programa");
    assert!(end.contains("vivo.vamp:11: adiós"), "{end}");
}

/// Pide páginas a un servidor de prueba, en este mismo equipo.
#[test]
fn internet_requests_work() {
    use std::io::{Read, Write};
    let server = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = server.local_addr().unwrap().port();
    std::thread::spawn(move || {
        for mut s in server.incoming().flatten() {
            let mut got = vec![];
            let mut b = [0; 4096];
            // Hasta tener el encabezado y todo el contenido.
            loop {
                let n = s.read(&mut b).unwrap_or(0);
                got.extend(&b[..n]);
                let all = String::from_utf8_lossy(&got).to_string();
                let size = all
                    .to_lowercase()
                    .split("content-length: ")
                    .nth(1)
                    .map_or(0, |t| t.split("\r\n").next().unwrap().parse::<usize>().unwrap());
                if n == 0 || all.split_once("\r\n\r\n").is_some_and(|p| p.1.len() >= size) {
                    break;
                }
            }
            let got = String::from_utf8_lossy(&got).to_string();
            let path = got.split(' ').nth(1).unwrap_or("");
            let (status, extra, body) = match path {
                "/json" => ("200 OK", "X-Dato: uno\r\n", "[1, \"ñ\"]".to_string()),
                "/salto" => ("302 Found", "Location: /json\r\n", String::new()),
                "/eco" => ("200 OK", "", format!("{} {}", &got[..4], got.split("\r\n\r\n").nth(1).unwrap())),
                // Un router de mentira, para `port_mapping`.
                "/router.xml" => {
                    let service = "urn:schemas-upnp-org:service:WANIPConnection:1";
                    let xml = format!("<root><service><serviceType>{service}</serviceType><controlURL>/ordenes</controlURL></service></root>");
                    ("200 OK", "", xml)
                }
                "/ordenes" if got.contains("#AddPortMapping") => {
                    let good = got.contains("<NewExternalPort>7777</NewExternalPort>")
                        && got.contains("<NewInternalClient>127.0.0.1</NewInternalClient>")
                        && got.contains("Mi &lt;juego&gt;");
                    if good {
                        ("200 OK", "", String::new())
                    } else {
                        ("500 Error", "", got.clone())
                    }
                }
                "/ordenes" => {
                    ("200 OK", "", "<NewExternalIPAddress>203.0.113.9</NewExternalIPAddress>".to_string())
                }
                _ => ("404 Not Found", "", "nada".to_string()),
            };
            let _ = write!(
                s,
                "HTTP/1.1 {status}\r\n{extra}Content-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
        }
    });
    let radio = std::net::UdpSocket::bind("127.0.0.1:0").unwrap();
    let radio_port = radio.local_addr().unwrap().port();
    std::thread::spawn(move || {
        let mut b = [0; 2048];
        while let Ok((n, who)) = radio.recv_from(&mut b) {
            if b[..n].starts_with(b"M-SEARCH") {
                let answer =
                    format!("HTTP/1.1 200 OK\r\nLOCATION: http://127.0.0.1:{port}/router.xml\r\n\r\n");
                let _ = radio.send_to(answer.as_bytes(), who);
            }
        }
    });
    let file = std::env::temp_dir().join(format!("vampire-red-{}.vamp", std::process::id()));
    let code = format!(
        "---\nuse net, time\nimport http, json, port_mapping\n---\nmolly {{\n    let u = \"http://127.0.0.1:{port}\"\n    let radio = {radio_port}\n{}",
        r#"    let r = http.get(u + "/salto")
    if let e = r.error() {
        print(e.message)
        return
    }
    let j = try http.get(u + "/json")
    print("{(try r).status} {(try j.json()).write()} {j.header("X-Dato")}")
    print((try http.post_json(u + "/eco", json.from_int(7))).text)
    print("{(try http.get(u + "/otra")).status} {(try http.get(u + "/otra")).is_ok()}")
    let router = try port_mapping.find_at("127.0.0.1", radio, 5)
    try router.open(7777, "Mi <juego>", 60)
    print("{try router.address()} {router.open(1, "", 0).error() != none}")
}
"#
    );
    std::fs::write(&file, code).unwrap();
    let mut c = Command::new(env!("CARGO_BIN_EXE_vampire"));
    let o =
        c.arg("run").arg(&file).env("VAMPIRE_CACHE_DIR", "").env("no_proxy", "127.0.0.1").output().unwrap();
    std::fs::remove_file(&file).unwrap();
    let out = text(&o.stdout);
    if out.contains("falta la biblioteca libcurl") {
        eprintln!("libcurl no está instalada; no se probó internet");
        return;
    }
    assert_eq!(out, "200 [1,\"ñ\"] \"uno\"\nPOST 7\n404 false\n203.0.113.9 true\n", "{}", text(&o.stderr));
}

/// Al revisar un archivo no se mira el interior de las bibliotecas incluidas; aquí
/// sí, todas juntas.
#[test]
fn bundled_libraries_have_no_errors() {
    let names = vampire(&["libs"], Path::new(""), "", "");
    let names: Vec<String> = text(&names.stdout)
        .lines()
        .filter_map(|l| l.strip_prefix("  ")?.split(' ').next().map(String::from))
        .collect();
    assert!(names.len() > 50);
    let file = std::env::temp_dir().join(format!("vampire-libs-{}.vamp", std::process::id()));
    let code =
        format!("---\nuse files, args, time, net, programs\nimport {}\n---\nmolly {{ }}\n", names.join(", "));
    std::fs::write(&file, code).unwrap();
    let o = Command::new(env!("CARGO_BIN_EXE_vampire"))
        .arg("check")
        .arg(&file)
        .env("VAMPIRE_CHECK_ALL", "1")
        .output()
        .unwrap();
    let _ = std::fs::remove_file(&file);
    assert!(o.status.success(), "{}", text(&o.stderr));
}
