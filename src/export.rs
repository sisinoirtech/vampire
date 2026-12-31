//! `vampire export`: el juego listo para repartir, en una carpeta y en un ZIP.

use crate::project::Project;
use crate::target::{self, Target};
use crate::zip::{self, File};
use crate::{fail, icon, pack, Source};
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::{exit, Command};

pub struct Game {
    pub name: String,
    pub version: String,
    pub author: String,
    /// Un nombre único, como `com.ana.cueva`.
    pub id: String,
    pub icon: icon::Picture,
    /// Los dibujos, sonidos y demás: su nombre y dónde están.
    pub files: Vec<(String, PathBuf)>,
    /// La carpeta del archivo principal.
    pub dir: PathBuf,
    pub main: PathBuf,
}

/// Un nombre que sirve para archivos en cualquier sistema.
pub fn file_name(t: &str) -> String {
    let clean: String =
        t.chars().map(|c| if c.is_alphanumeric() || "-_ .".contains(c) { c } else { '-' }).collect();
    // Un punto al comienzo lo esconde, y al final Windows no lo acepta.
    clean.trim_matches([' ', '.']).to_string()
}

impl Game {
    pub fn read(main: PathBuf) -> Game {
        let dir = main.parent().unwrap_or(Path::new("")).to_path_buf();
        let p = Project::read(&dir);
        let get = |n: &str| p.text("", n);
        let name = get("name").unwrap_or_else(|| {
            let full = std::fs::canonicalize(&main).ok();
            let folder =
                full.as_ref().and_then(|f| f.parent()?.file_name()).map(|n| n.to_string_lossy().into_owned());
            let stem = main.file_stem().unwrap_or_default().to_string_lossy().into_owned();
            if stem == "main" {
                folder.unwrap_or(stem)
            } else {
                stem
            }
        });
        if file_name(&name).is_empty() {
            fail("el juego necesita un nombre: escribe `name = \"Mi juego\"` en `vampire.toml`");
        }
        let author = get("author").unwrap_or_default();
        let word = |t: &str| {
            let plain = |c| "aeiouun".chars().nth("áéíóúüñ".chars().position(|x| x == c)?);
            let t = t.to_lowercase();
            let t: String =
                t.chars().map(|c| plain(c).unwrap_or(c)).filter(char::is_ascii_alphanumeric).collect();
            if t.is_empty() || t.starts_with(|c: char| c.is_ascii_digit()) {
                format!("juego{t}")
            } else {
                t
            }
        };
        let id = get("id").unwrap_or_else(|| {
            format!(
                "com.{}.{}",
                if author.is_empty() { "vampire".into() } else { word(&author) },
                word(&name)
            )
        });
        let parts: Vec<&str> = id.split('.').collect();
        let ok = |p: &&str| {
            p.starts_with(|c: char| c.is_ascii_alphabetic())
                && p.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
        };
        if parts.len() < 2 || !parts.iter().all(|p| ok(&p)) {
            fail(format!("`id = \"{id}\"` no sirve; va como `com.ana.cueva`, con letras sin tildes"));
        }
        let picture = match get("icon") {
            Some(i) => {
                let path = dir.join(&i);
                let data = std::fs::read(&path)
                    .unwrap_or_else(|e| fail(format!("no se pudo leer el ícono `{}`: {e}", path.display())));
                icon::read(&data).unwrap_or_else(|e| fail(format!("el ícono `{}` {e}", path.display())))
            }
            None => icon::read(include_bytes!("../docs/logo/vampire.png")).unwrap(),
        };
        let with: Vec<PathBuf> = p.list("", "files").into_iter().map(PathBuf::from).collect();
        Game {
            version: get("version").unwrap_or_else(|| "1.0".into()),
            files: pack::collect(&dir, &with),
            icon: picture,
            name,
            author,
            id,
            dir,
            main,
        }
    }
}

pub fn export(mut args: Vec<OsString>) {
    let mut names: Vec<String> = vec![];
    while let Some(i) = args.iter().position(|a| a == "--target") {
        if i + 1 >= args.len() {
            fail("falta el sistema después de `--target`");
        }
        names.extend(args.remove(i + 1).to_string_lossy().split(',').map(String::from));
        args.remove(i);
    }
    // Cada sistema se compila en un proceso aparte: el destino es uno solo.
    if names.len() > 1 {
        let me = std::env::current_exe().unwrap_or_else(|e| fail(e));
        let mut bad = false;
        for n in &names {
            bad |= !Command::new(&me)
                .args(["export", "--target", n])
                .args(&args)
                .status()
                .is_ok_and(|s| s.success());
        }
        exit(i32::from(bad));
    }
    let name = names.pop().unwrap_or_else(|| target::host().name.into());
    let game = Game::read(crate::only_file(args));
    let t = target::choose(&name);
    let _ = crate::parser::TARGET.set(crate::parser::Target { os: t.os, release: true, test: false });
    desktop(&game, t);
}

/// Si el programa abre una ventana o usa sonido, necesita SDL.
fn uses_window(links: &[(String, u32)]) -> bool {
    let code = |n: &str| crate::LIBRARY_C.iter().find(|l| l.0 == n).map_or("", |l| l.1);
    links.iter().any(|(n, _)| code(n).contains("#include \"sdl.h\""))
}

pub fn write_all(dir: &Path, files: &[File]) {
    // Uno anterior puede traer archivos que ya no van.
    if dir.is_dir() {
        if let Err(e) = std::fs::remove_dir_all(dir) {
            fail(format!("no se pudo reemplazar `{}`: {e}", dir.display()));
        }
    }
    for (name, data, run) in files {
        let path = dir.join(name);
        let made = std::fs::create_dir_all(path.parent().unwrap()).and_then(|_| std::fs::write(&path, data));
        if let Err(e) = made {
            fail(format!("no se pudo escribir `{}`: {e}", path.display()));
        }
        if *run {
            zip::make_executable(&path);
        }
    }
}

fn desktop(game: &Game, t: Target) {
    let (sources, p): (Vec<Source>, _) = crate::load(game.main.clone());
    crate::need_molly(&sources, &p);
    let program = crate::to_c(&p, &sources, false, false);
    let window = uses_window(&program.links);
    let mut extra: Vec<PathBuf> = vec![];
    let work = crate::TempDir::new();
    if t.os == "windows" {
        let object = work.0.join("icono.o");
        if let Err(e) = std::fs::write(&object, game.icon.windows_object(t.name.ends_with("arm64"))) {
            fail(format!("no se pudo preparar el ícono: {e}"));
        }
        extra.push(object);
    }
    let how: &[&str] =
        if t.os == "windows" && window { &["-O2", "-Wl,--subsystem,windows"] } else { &["-O2"] };
    let exe = crate::compile_linked(&program, &sources, how, &extra);
    let title = file_name(&game.name);
    let get = |p: &Path| {
        std::fs::read(p).unwrap_or_else(|e| fail(format!("no se pudo leer `{}`: {e}", p.display())))
    };
    let mut files: Vec<File> = vec![];
    let run = work.0.join("programa");
    if let Err(e) = std::fs::copy(&exe.path, &run) {
        fail(format!("no se pudo copiar el programa: {e}"));
    }
    let sdl = window.then(|| {
        target::sdl(t)
            .map(|p| get(&p))
            .unwrap_or_else(|e| fail(format!("para repartir el juego en {} {e}", t.name)))
    });
    if t.os != "macos" && !game.files.is_empty() {
        pack::append(&run, &game.files).unwrap_or_else(|e| fail(e));
    }
    match t.os {
        "windows" => {
            files.push((format!("{title}.exe"), get(&run), true));
            files.extend(sdl.map(|d| ("SDL3.dll".into(), d, false)));
        }
        "macos" => {
            let base = format!("{title}.app/Contents");
            files.push((format!("{base}/MacOS/{title}"), get(&run), true));
            files.push((format!("{base}/Resources/icon.icns"), game.icon.icns(), false));
            files.push((format!("{base}/Info.plist"), plist(game, &title).into(), false));
            files.extend(sdl.map(|d| (format!("{base}/Frameworks/libSDL3.0.dylib"), d, true)));
            for (name, path) in &game.files {
                files.push((format!("{base}/MacOS/{name}"), get(path), false));
            }
        }
        _ => {
            files.push((title.clone(), get(&run), true));
            files.extend(sdl.map(|d| ("libSDL3.so.0".into(), d, true)));
            files.push((format!("{title}.png"), game.icon.resized(256).png(), false));
            let entry = format!(
                "[Desktop Entry]\nType=Application\nName={}\nExec=sh -c 'exec \"$(dirname \"$1\")/{title}\"' sh %k\nIcon={title}\nCategories=Game;\nTerminal={}\n",
                game.name.replace('\n', " "),
                !window
            );
            files.push((format!("{title}.desktop"), entry.into(), true));
        }
    }
    files.push(("LICENCIAS.txt".into(), licenses(&program.links).into(), false));
    save(game, t.name, &files);
}

/// Lo deja en `export/`, en una carpeta y en un ZIP con lo mismo.
pub fn save(game: &Game, target: &str, files: &[File]) {
    let full = format!("{}-{}-{target}", file_name(&game.name), file_name(&game.version));
    let place = game.dir.join("export");
    write_all(&place.join(&full), files);
    let inside: Vec<File> = files.iter().map(|(n, d, r)| (format!("{full}/{n}"), d.clone(), *r)).collect();
    let path = place.join(format!("{full}.zip"));
    let data = zip::create(&inside);
    if let Err(e) = std::fs::write(&path, &data) {
        fail(format!("no se pudo escribir `{}`: {e}", path.display()));
    }
    println!("Listo: {} ({:.1} MB)", path.display(), data.len() as f64 / 1048576.0);
}

fn plist(game: &Game, title: &str) -> String {
    let x = |t: &str| t.replace('&', "&amp;").replace('<', "&lt;");
    let entries = [
        ("CFBundleName", game.name.as_str()),
        ("CFBundleExecutable", title),
        ("CFBundleIdentifier", &game.id),
        ("CFBundleVersion", &game.version),
        ("CFBundleShortVersionString", &game.version),
        ("CFBundleIconFile", "icon.icns"),
        ("CFBundlePackageType", "APPL"),
        ("LSMinimumSystemVersion", "11.0"),
        ("NSHumanReadableCopyright", &game.author),
        ("NSMicrophoneUsageDescription", "El juego usa el micrófono."),
        ("NSCameraUsageDescription", "El juego usa la cámara."),
    ];
    let all: String =
        entries.iter().map(|(k, v)| format!("  <key>{k}</key><string>{}</string>\n", x(v))).collect();
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \
         \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n<plist version=\"1.0\"><dict>\n{all}  \
         <key>NSHighResolutionCapable</key><true/>\n</dict></plist>\n"
    )
}

/// Los avisos de las piezas de otros que quedan dentro del juego.
fn licenses(links: &[(String, u32)]) -> String {
    const ALL: &[(&str, &str)] = &[
        ("sdl.h", "SDL 3 — https://libsdl.org — licencia zlib. Copyright (C) 1997-2026 Sam Lantinga"),
        ("stb_", "stb (imágenes, letras y Ogg) — https://github.com/nothings/stb — dominio público o MIT. Sean Barrett"),
        ("dr_", "dr_libs (MP3 y FLAC) — https://github.com/mackron/dr_libs — dominio público o MIT-0. David Reid"),
        ("pl_mpeg", "pl_mpeg — https://github.com/phoboslab/pl_mpeg — MIT. Copyright (c) 2019 Dominic Szablewski"),
        ("nanosvg", "nanosvg — https://github.com/memononen/nanosvg — licencia zlib. Copyright (c) 2013-14 Mikko Mononen"),
        ("simplewebp", "simplewebp — https://github.com/MikuAuahDark/simplewebp — BSD de 3 cláusulas. Miku AuahDark y Google"),
        ("monocypher", "Monocypher — https://monocypher.org — BSD de 2 cláusulas o CC0. Copyright (c) 2017-2023 Loup Vaillant"),
        ("tsf.h", "TinySoundFont — https://github.com/schellingb/TinySoundFont — MIT. Copyright (C) 2017-2018 Bernhard Schelling"),
        ("ufbx", "ufbx — https://github.com/ufbx/ufbx — MIT o dominio público. Copyright (c) 2020 Samuli Raivio"),
        ("minih264", "minih264 y minimp4 — https://github.com/lieff — CC0"),
        ("openxr", "OpenXR — https://www.khronos.org/openxr — MIT o Apache 2.0. The Khronos Group"),
    ];
    let code: Vec<&str> =
        links.iter().filter_map(|(n, _)| Some(crate::LIBRARY_C.iter().find(|l| l.0 == n)?.1)).collect();
    let used = |k: &str| code.iter().any(|c| c.lines().any(|l| l.starts_with("#include") && l.contains(k)));
    let mut out =
        String::from("Hecho con Vampire, https://github.com/sisinoirtech/vampire\n\nUsa además:\n\n");
    out += "Funciones matemáticas de FreeBSD. Copyright (C) 1993 by Sun Microsystems, Inc. Permission to use, copy, modify, and distribute this software is freely granted, provided that this notice is preserved.\n";
    ALL.iter().filter(|(k, _)| used(k)).for_each(|(_, t)| out += &format!("{t}\n"));
    out + LICENSES
}

const LICENSES: &str = "
---- MIT ----
Permission is hereby granted, free of charge, to any person obtaining a copy of this software and associated documentation files (the \"Software\"), to deal in the Software without restriction, including without limitation the rights to use, copy, modify, merge, publish, distribute, sublicense, and/or sell copies of the Software, and to permit persons to whom the Software is furnished to do so, subject to the following conditions:
The above copyright notice and this permission notice shall be included in all copies or substantial portions of the Software.
THE SOFTWARE IS PROVIDED \"AS IS\", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE SOFTWARE.

---- BSD ----
Redistribution and use in source and binary forms, with or without modification, are permitted provided that the following conditions are met:
1. Redistributions of source code must retain the above copyright notice, this list of conditions and the following disclaimer.
2. Redistributions in binary form must reproduce the above copyright notice, this list of conditions and the following disclaimer in the documentation and/or other materials provided with the distribution.
3. Neither the name of the copyright holder nor the names of its contributors may be used to endorse or promote products derived from this software without specific prior written permission.
THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS \"AS IS\" AND ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT LIMITED TO, THE IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS FOR A PARTICULAR PURPOSE ARE DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT HOLDER OR CONTRIBUTORS BE LIABLE FOR ANY DIRECT, INDIRECT, INCIDENTAL, SPECIAL, EXEMPLARY, OR CONSEQUENTIAL DAMAGES (INCLUDING, BUT NOT LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS OR SERVICES; LOSS OF USE, DATA, OR PROFITS; OR BUSINESS INTERRUPTION) HOWEVER CAUSED AND ON ANY THEORY OF LIABILITY, WHETHER IN CONTRACT, STRICT LIABILITY, OR TORT (INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY OUT OF THE USE OF THIS SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY OF SUCH DAMAGE.

---- zlib ----
This software is provided 'as-is', without any express or implied warranty. In no event will the authors be held liable for any damages arising from the use of this software.
Permission is granted to anyone to use this software for any purpose, including commercial applications, and to alter it and redistribute it freely, subject to the following restrictions:
1. The origin of this software must not be misrepresented; you must not claim that you wrote the original software.
2. Altered source versions must be plainly marked as such, and must not be misrepresented as being the original software.
3. This notice may not be removed or altered from any source distribution.
";
