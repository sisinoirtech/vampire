//! Para qué sistema se compila, y con qué. Sin nada instalado, `vampire setup` trae
//! un compilador de C que además sabe crear programas para los demás sistemas.

use crate::{fail, in_path, zip};
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::OnceLock;

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Target {
    pub name: &'static str,
    /// Como en `when`: `windows`, `linux` o `macos`.
    pub os: &'static str,
    arch: &'static str,
    /// Cómo lo llama zig. En Linux se pide una versión vieja del sistema para que
    /// el programa corra también en equipos de hace años.
    zig: &'static str,
}

pub const TARGETS: &[Target] = &[
    Target { name: "windows-x64", os: "windows", arch: "x86_64", zig: "x86_64-windows-gnu" },
    Target { name: "windows-arm64", os: "windows", arch: "aarch64", zig: "aarch64-windows-gnu" },
    Target { name: "linux-x64", os: "linux", arch: "x86_64", zig: "x86_64-linux-gnu.2.28" },
    Target { name: "linux-arm64", os: "linux", arch: "aarch64", zig: "aarch64-linux-gnu.2.28" },
    Target { name: "macos-arm64", os: "macos", arch: "aarch64", zig: "aarch64-macos.11.0" },
    Target { name: "macos-x64", os: "macos", arch: "x86_64", zig: "x86_64-macos.11.0" },
];

/// Los teléfonos. Los que terminan en `sim` son para probar en un equipo.
const PHONES: &[Target] = &[
    Target { name: "android", os: "android", arch: "aarch64", zig: "" },
    Target { name: "android-sim", os: "android", arch: "x86_64", zig: "" },
    Target { name: "ios", os: "ios", arch: "arm64", zig: "" },
    Target { name: "ios-sim", os: "ios", arch: "arm64", zig: "" },
];

/// El navegador, con Emscripten.
pub const WEB: Target = Target { name: "web", os: "web", arch: "wasm32", zig: "" };

static AIM: OnceLock<Target> = OnceLock::new();

/// Este equipo.
pub fn host() -> Target {
    let own = TARGETS.iter().find(|t| t.os == std::env::consts::OS && t.arch == std::env::consts::ARCH);
    own.copied().unwrap_or(Target { name: "este equipo", os: std::env::consts::OS, arch: "", zig: "native" })
}

/// Para qué se está compilando.
pub fn aim() -> Target {
    *AIM.get_or_init(host)
}

/// Elige otro sistema, por su nombre: `windows`, o `windows-arm64`.
pub fn choose(name: &str) -> Target {
    if name == "web" {
        let _ = AIM.set(WEB);
        return WEB;
    }
    if let Some(t) = PHONES.iter().find(|t| t.name == name) {
        let _ = AIM.set(*t);
        return *t;
    }
    let own = host();
    let same = |t: &&Target| t.name == name || (t.os == name && t.arch == own.arch);
    let found = TARGETS.iter().find(same).or_else(|| TARGETS.iter().find(|t| t.os == name));
    let Some(t) = found else {
        let all: Vec<_> = TARGETS.iter().map(|t| t.name).collect();
        fail(format!("no existe el destino `{name}`; están {}, web, android y ios", all.join(", ")))
    };
    let _ = AIM.set(*t);
    *t
}

pub fn suffix() -> &'static str {
    if aim().os == "windows" {
        ".exe"
    } else {
        ""
    }
}

/// Un compilador de C: el programa, y lo que va siempre antes de lo demás.
#[derive(Clone)]
pub struct Compiler {
    pub program: OsString,
    pub lead: Vec<String>,
}

impl Compiler {
    pub fn command(&self) -> Command {
        let mut c = Command::new(&self.program);
        c.args(&self.lead);
        c
    }

    pub fn is_clang(&self) -> bool {
        !self.lead.is_empty() || cfg!(target_os = "macos") || self.program.to_string_lossy().contains("clang")
    }
}

/// Dónde guarda Vampire lo que baja: el compilador de C y SDL.
pub fn home() -> Option<PathBuf> {
    if let Some(d) = std::env::var_os("VAMPIRE_HOME").filter(|d| !d.is_empty()) {
        return Some(d.into());
    }
    let base = std::env::var_os(if cfg!(windows) { "LOCALAPPDATA" } else { "HOME" })?;
    Some(PathBuf::from(base).join(if cfg!(windows) { "vampire" } else { ".vampire" }))
}

fn zig() -> Option<PathBuf> {
    let name = if cfg!(windows) { "zig.exe" } else { "zig" };
    let beside = std::env::current_exe().ok().and_then(|e| Some(e.parent()?.join("zig").join(name)));
    let own = home().map(|h| h.join("zig").join(name));
    beside.into_iter().chain(own).find(|p| p.is_file()).or_else(|| in_path("zig".as_ref()))
}

/// El compilador para el navegador: el del PATH, o el que trajo `vampire setup web`.
fn emcc() -> OsString {
    let name = if cfg!(windows) { "emcc.bat" } else { "emcc" };
    let own = home().map(|h| h.join("emsdk/upstream/emscripten").join(name)).filter(|p| p.is_file());
    in_path(name.as_ref()).or(own).map(PathBuf::into_os_string).unwrap_or_else(|| {
        fail("para crear juegos de navegador trae antes las herramientas con `vampire setup web`")
    })
}

/// Trae Emscripten con su propio instalador.
fn setup_web() {
    let Some(home) = home() else { fail("no se sabe cuál es tu carpeta personal") };
    let place = home.join("emsdk");
    let run = |c: &mut Command| match c.status() {
        Ok(s) if s.success() => {}
        Ok(_) => fail("no se pudo instalar; el detalle está más arriba"),
        Err(e) => fail(format!("no se pudo abrir `{}`: {e}", c.get_program().to_string_lossy())),
    };
    if !place.join("emsdk.py").is_file() {
        if let Err(e) = std::fs::create_dir_all(&home) {
            fail(format!("no se pudo crear `{}`: {e}", home.display()));
        }
        let url = "https://github.com/emscripten-core/emsdk.git";
        run(Command::new("git").args(["clone", "-q", "--depth", "1", url]).arg(&place));
    }
    let tool = place.join(if cfg!(windows) { "emsdk.bat" } else { "emsdk" });
    run(Command::new(&tool).args(["install", "latest"]).current_dir(&place));
    run(Command::new(&tool).args(["activate", "latest"]).current_dir(&place));
    println!("Listo. Ahora `vampire export --target web` crea la página del juego.");
}

/// El que indica CC, el del sistema, o el que trajo `vampire setup`.
pub fn compiler() -> Compiler {
    let t = aim();
    if t == WEB {
        return Compiler { program: emcc(), lead: vec!["-sUSE_SDL=3".into()] };
    }
    if let "android" | "ios" = t.os {
        return crate::phones::compiler(t);
    }
    let plain = |p: OsString| Compiler { program: p, lead: vec![] };
    if t == host() {
        if let Some(cc) = std::env::var_os("CC").filter(|c| !c.is_empty()) {
            return plain(cc);
        }
        if let Some(cc) = ["cc", "gcc", "clang"].into_iter().find(|n| in_path(n.as_ref()).is_some()) {
            return plain(cc.into());
        }
    } else if t.name == "windows-x64" {
        let mingw = "x86_64-w64-mingw32-gcc";
        if in_path(mingw.as_ref()).is_some() {
            return plain(mingw.into());
        }
    }
    match zig() {
        Some(z) => {
            // Zig agrega sus propias revisiones; las de Vampire ya bastan.
            let mut lead: Vec<String> = vec!["cc".into(), "-fno-sanitize=undefined".into()];
            if t != host() || !cfg!(target_os = "macos") {
                lead.extend(["-target".into(), t.zig.into()]);
            }
            Compiler { program: z.into(), lead }
        }
        None if t == host() => fail(
            "este equipo no tiene un compilador de C. Trae uno con `vampire setup` (pesa unos 100 MB y se \
             hace una sola vez), o instala gcc o clang",
        ),
        None => fail(format!(
            "para crear programas de {} trae antes las herramientas con `vampire setup`",
            t.name
        )),
    }
}

// ---- Bajar herramientas ----

/// Sistema, página y huella de cada paquete. Vienen de PyPI, que publica el
/// mismo compilador para todos.
const ZIG: &[(&str, &str, &str)] = &[
    ("linux-x64", "59/e3/2a34676370a11c36b7cd04ffb2439c1089c0530cf4b01408c77cf7f8d9c3/ziglang-0.17.1-py3-none-manylinux_2_12_x86_64.manylinux2010_x86_64.musllinux_1_1_x86_64.whl", "ea6cc5d87b033cf0aedfbc8f9549a908cae6c50ac31f1698188fa48a74524b54"),
    ("linux-arm64", "91/72/bb7c4f098ba3e535fa2ebefd9f26327ba63fb0672562959255cb5dd37aff/ziglang-0.17.1-py3-none-manylinux_2_17_aarch64.manylinux2014_aarch64.musllinux_1_1_aarch64.whl", "b7c5f02fccd40f89b999ee16a1f5ddced56e6182370f8affe494bcf8a28cf07e"),
    ("macos-arm64", "ea/e1/4a9a97324fcf2d292c14a2e0121ea0df86c01d0c307ea24fa35aebaccd15/ziglang-0.17.1-py3-none-macosx_13_0_arm64.whl", "09953b6af7f64168b915180a42774f520f92d86ef6331b28e33915c7e1f0bb23"),
    ("macos-x64", "17/f6/f4dfc8cf0e510980fda251a8edf99823b9446f5d7a2a6a24801e55e09c28/ziglang-0.17.1-py3-none-macosx_13_0_x86_64.whl", "4e0b4b9c02b8d0d220e9948010f860b62ff11d96abb39762eca5fa2ef3f7bc97"),
    ("windows-x64", "c8/6c/2013114fa780f0cf490cdc98bdd5bf7dce706a5dbd86e50ec4132cf7d4b1/ziglang-0.17.1-py3-none-win_amd64.whl", "69c3dfc3aff6a297ec4017aa904782c0e450eb988982d7f675d83edce27526fb"),
    ("windows-arm64", "70/34/a1d775ceaf325b08c3aca909865e057919d0fe1355e2b59081500ef230a1/ziglang-0.17.1-py3-none-win_arm64.whl", "27a8da5f8eaa0e76ebbc7c2594130ed4646c1101ada2ce0aa86fe580c74154b9"),
];

/// SDL para Windows, de su página oficial.
const SDL: &[(&str, &str, &str)] = &[
    (
        "windows-x64",
        "https://github.com/libsdl-org/SDL/releases/download/release-3.4.0/SDL3-3.4.0-win32-x64.zip",
        "fdb00563e2a17e7125681da0e8b06afcc7e0ef7ab73b7edcd8f2f7bd0ae73d3e",
    ),
    (
        "windows-arm64",
        "https://github.com/libsdl-org/SDL/releases/download/release-3.4.0/SDL3-3.4.0-win32-arm64.zip",
        "1e0af6b516cf6b09a6684305cbb6e643816ec25f1029c8ea5ee6d59c97804892",
    ),
];

/// Baja un archivo y comprueba que sea exactamente el esperado.
pub fn download(url: &str, hash: &str) -> Result<Vec<u8>, String> {
    let dir = crate::TempDir::new();
    let to = dir.0.join("bajado");
    let mut last = String::from("hace falta `curl` o `wget`");
    for (program, args) in
        [("curl", ["-fL", "--progress-bar", "-o"]), ("wget", ["-q", "--show-progress", "-O"])]
    {
        match Command::new(program).args(args).arg(&to).arg(url).status() {
            Ok(s) if s.success() => {
                let data = std::fs::read(&to).map_err(|e| e.to_string())?;
                if crate::cache::hash(&data) != hash {
                    return Err("lo que llegó no es lo esperado; prueba otra vez".into());
                }
                return Ok(data);
            }
            Ok(_) => last = format!("`{program}` no pudo bajar {url}"),
            Err(_) => {}
        }
    }
    Err(last)
}

pub fn setup(args: Vec<OsString>) {
    match args.first().map(|a| a.to_string_lossy().into_owned()).as_deref() {
        None => {}
        Some("web") => return setup_web(),
        Some("android") => return crate::phones::setup_android(),
        Some("ios") => return crate::phones::setup_ios(),
        Some(a) => fail(format!("no existe `vampire setup {a}`; puede ser `web`, `android`, `ios` o nada")),
    }
    let Some(home) = home() else { fail("no se sabe cuál es tu carpeta personal") };
    let own = host();
    let place = home.join("zig");
    if place.join(if cfg!(windows) { "zig.exe" } else { "zig" }).is_file() {
        println!("El compilador de C ya estaba.");
    } else {
        let Some((_, path, hash)) = ZIG.iter().find(|z| z.0 == own.name) else {
            fail("no hay un compilador de C listo para este equipo; instala gcc o clang")
        };
        println!("Bajando el compilador de C...");
        let data = download(&format!("https://files.pythonhosted.org/packages/{path}"), hash)
            .unwrap_or_else(|e| fail(format!("no se pudo bajar: {e}")));
        // Se arma aparte: si se corta, no queda uno a medias.
        let part = home.join(format!("zig-{}", std::process::id()));
        let n = zip::extract(&data, &part, |n| n.strip_prefix("ziglang/").map(String::from));
        let done = n.and_then(|_| std::fs::rename(&part, &place).map_err(|e| e.to_string()));
        if let Err(e) = done {
            let _ = std::fs::remove_dir_all(&part);
            fail(format!("no se pudo instalar: {e}"));
        }
        zip::make_executable(&place.join("zig"));
        println!("Listo: {}", place.display());
    }
    let mut names: Vec<&str> = SDL.iter().map(|s| s.0).collect();
    if !names.contains(&own.name) {
        names.push(own.name);
    }
    for name in names {
        match sdl(*TARGETS.iter().find(|t| t.name == name).unwrap_or(&own)) {
            Ok(_) => println!("SDL para {name}: listo."),
            Err(e) => println!("SDL para {name}: {e}"),
        }
    }
}

/// La biblioteca de ventanas que acompaña a un juego.
fn sdl_file(t: Target) -> &'static str {
    match t.os {
        "windows" => "SDL3.dll",
        "macos" => "libSDL3.0.dylib",
        _ => "libSDL3.so.0",
    }
}

/// La SDL que vino con Vampire o que trajo `vampire setup`, si está.
pub fn sdl_brought(t: Target) -> Option<PathBuf> {
    let part = Path::new("sdl").join(t.name).join(sdl_file(t));
    let exe = std::env::current_exe().ok();
    // Al lado del programa, o un nivel más arriba si está en `bin`.
    let near = exe.iter().flat_map(|e| e.ancestors().skip(1).take(2)).map(|d| d.join(&part));
    // La que trae `vampire setup ios` sirve también para macOS.
    let apple = home().map(|h| h.join("sdl/apple/macos-arm64_x86_64/SDL3.framework/Versions/A/SDL3"));
    let own = home().map(|h| h.join(&part));
    own.into_iter().chain(near).chain(apple.filter(|_| t.os == "macos")).find(|p| p.is_file())
}

pub fn sdl(t: Target) -> Result<PathBuf, String> {
    let file = sdl_file(t);
    let own = home().map(|h| h.join("sdl").join(t.name).join(file));
    if let Some(p) = sdl_brought(t) {
        return Ok(p);
    }
    if t == host() {
        // La que ya usa este equipo.
        const PLACES: &[&str] = &[
            "/opt/homebrew/lib",
            "/usr/local/lib",
            "/usr/lib/x86_64-linux-gnu",
            "/usr/lib/aarch64-linux-gnu",
            "/usr/lib64",
            "/usr/lib",
        ];
        let extra = std::env::var_os("LD_LIBRARY_PATH").unwrap_or_default();
        let dirs = std::env::split_paths(&extra).chain(PLACES.iter().map(PathBuf::from));
        if let Some(p) = dirs.map(|d| d.join(file)).find(|p| p.is_file()) {
            return Ok(p);
        }
    }
    if t.os == "macos" && cfg!(target_os = "macos") {
        crate::phones::setup_ios();
        return sdl(t);
    }
    let Some((_, url, hash)) = SDL.iter().find(|s| s.0 == t.name) else {
        return Err(format!(
            "falta `{file}`; ponlo en {}",
            own.map_or(file.into(), |p| p.display().to_string())
        ));
    };
    let data = download(url, hash)?;
    let to = own.ok_or("no se sabe cuál es tu carpeta personal")?;
    zip::extract(&data, to.parent().unwrap_or(Path::new("")), |n| (n == file).then(|| n.into()))?;
    Ok(to)
}
