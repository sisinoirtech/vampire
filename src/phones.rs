//! Juegos para teléfonos. Android se arma con las herramientas oficiales de Google, sin
//! Gradle ni Android Studio abierto; iOS necesita una Mac con Xcode, porque Apple no
//! permite otra cosa.

use crate::export::{file_name, licenses, plist, save, Game};
use crate::target::{home, Compiler, Target};
use crate::zip::File;
use crate::{fail, in_path, pack, target, zip, Source, TempDir};
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::Command;

/// Android 9, de 2018.
const ANDROID: u32 = 28;
/// La que pide Google Play para los juegos nuevos.
const ANDROID_NOW: u32 = 36;
const IOS: &str = "13.0";

const SDL_ANDROID: (&str, &str) = (
    "https://github.com/libsdl-org/SDL/releases/download/release-3.4.0/SDL3-devel-3.4.0-android.zip",
    "ed8e9278b4a944fc0ad93ece64cfc6d46693eaa4d47a5f87d891a3c24c783c21",
);
const SDL_APPLE: (&str, &str) = (
    "https://github.com/libsdl-org/SDL/releases/download/release-3.4.0/SDL3-3.4.0.dmg",
    "adf14bde6258b9f4a8775bec093f26797f1679aeb60ecb832cb34f9df5c85812",
);
/// Arma los `.aab` que pide Google Play.
const BUNDLETOOL: (&str, &str) = (
    "https://github.com/google/bundletool/releases/download/1.18.1/bundletool-all-1.18.1.jar",
    "675786493983787ffa11550bdb7c0715679a44e1643f3ff980a529e9c822595c",
);

fn own() -> PathBuf {
    home().unwrap_or_else(|| fail("no se sabe cuál es tu carpeta personal"))
}

fn run(c: &mut Command) -> String {
    let name = Path::new(c.get_program()).file_name().unwrap_or_default().to_string_lossy().into_owned();
    match c.output() {
        Ok(o) if o.status.success() => String::from_utf8_lossy(&o.stdout).into_owned(),
        Ok(o) => {
            let said = [o.stdout, o.stderr].concat();
            fail(format!("`{name}` no pudo:\n{}", String::from_utf8_lossy(&said).trim()))
        }
        Err(e) => fail(format!("no se pudo abrir `{name}`: {e}")),
    }
}

fn write(path: &Path, data: impl AsRef<[u8]>) {
    let made = path.parent().map_or(Ok(()), std::fs::create_dir_all);
    if let Err(e) = made.and_then(|_| std::fs::write(path, data)) {
        fail(format!("no se pudo escribir `{}`: {e}", path.display()));
    }
}

fn read(path: &Path) -> Vec<u8> {
    std::fs::read(path).unwrap_or_else(|e| fail(format!("no se pudo leer `{}`: {e}", path.display())))
}

fn copy(from: &Path, to: &Path) {
    write(to, read(from));
}

/// La última versión dentro de una carpeta con una por versión.
fn newest(dir: &Path, prefix: &str) -> Option<PathBuf> {
    let number = |p: &PathBuf| -> Option<Vec<u32>> {
        let n = p.file_name()?.to_str()?.strip_prefix(prefix)?.to_string();
        n.split('.').map(|x| x.parse().ok()).collect()
    };
    let all = std::fs::read_dir(dir).ok()?.flatten().map(|e| e.path());
    all.filter_map(|p| Some((number(&p)?, p))).max().map(|(_, p)| p)
}

pub fn compiler(t: Target) -> Compiler {
    let text = |a: &[&str]| a.iter().map(|x| x.to_string()).collect::<Vec<_>>();
    if t.os == "ios" {
        need_mac();
        let sim = t.name == "ios-sim";
        let kit = if sim { "iphonesimulator" } else { "iphoneos" };
        let least = format!("-m{}-version-min={IOS}", if sim { "ios-simulator" } else { "iphoneos" });
        let mut lead = text(&["--sdk", kit, "clang", "-arch", "arm64"]);
        lead.extend([least, "-Dmain=vampire_main".into(), "-DVAMPIRE_PHONE".into()]);
        return Compiler { program: "xcrun".into(), lead };
    }
    let kit = AndroidKit::find();
    let system = if t.name == "android-sim" { "x86_64" } else { "aarch64" };
    let lead = vec![
        format!("--target={system}-linux-android{ANDROID}"),
        "-fPIC".into(),
        "-Dmain=vampire_main".into(),
        "-DVAMPIRE_PHONE".into(),
    ];
    Compiler { program: kit.clang.into(), lead }
}

/// El programa compilado, listo para poner en el teléfono.
fn compile(game: &Game, out: &Path, extra: &[OsString]) -> Vec<(String, u32)> {
    let (sources, p): (Vec<Source>, _) = crate::load(game.main.clone());
    crate::need_molly(&sources, &p);
    let program = crate::to_c(&p, &sources, false, false);
    crate::compile_to(&program, &sources, out, extra);
    program.links
}

/// Lo que dice el proyecto en `[android]` o en `[ios]`.
fn setting(game: &Game, section: &str, name: &str) -> Option<String> {
    crate::project::Project::read(&game.dir).text(section, name)
}

// ---- Android ----

struct AndroidKit {
    /// aapt2, d8, zipalign y apksigner.
    tools: PathBuf,
    /// Lo que ofrece el sistema.
    platform: PathBuf,
    clang: PathBuf,
    java: Option<PathBuf>,
}

const ANDROID_HELP: &str = "instala Android Studio, o solo las herramientas de línea de comandos de \
     https://developer.android.com/studio, y después `vampire setup android`";

fn android_home() -> Option<PathBuf> {
    let set = ["ANDROID_HOME", "ANDROID_SDK_ROOT"].iter().filter_map(std::env::var_os).map(PathBuf::from);
    let user = std::env::var_os(if cfg!(windows) { "LOCALAPPDATA" } else { "HOME" }).map(PathBuf::from);
    let usual = ["Android/Sdk", "Library/Android/sdk"].iter().filter_map(|d| Some(user.as_ref()?.join(d)));
    set.chain(usual).find(|d| d.is_dir())
}

impl AndroidKit {
    fn find() -> AndroidKit {
        let Some(sdk) = android_home() else {
            fail(format!("no están las herramientas de Android: {ANDROID_HELP}"))
        };
        let missing = |what: &str| -> ! {
            fail(format!(
                "a las herramientas de Android les falta {what}; tráelo con `vampire setup android`"
            ))
        };
        let tools = newest(&sdk.join("build-tools"), "").unwrap_or_else(|| missing("build-tools"));
        let platform = newest(&sdk.join("platforms"), "android-").map(|p| p.join("android.jar"));
        let platform = platform.filter(|p| p.is_file()).unwrap_or_else(|| missing("una plataforma"));
        let set =
            ["ANDROID_NDK_HOME", "ANDROID_NDK_ROOT"].iter().filter_map(std::env::var_os).map(PathBuf::from);
        let ndk =
            set.chain(newest(&sdk.join("ndk"), "")).find(|d| d.is_dir()).unwrap_or_else(|| missing("el NDK"));
        let hosts = std::fs::read_dir(ndk.join("toolchains/llvm/prebuilt")).ok();
        let host = hosts.and_then(|mut d| d.next()?.ok()).unwrap_or_else(|| missing("el NDK"));
        let clang = host.path().join("bin").join(if cfg!(windows) { "clang.exe" } else { "clang" });
        let studio = [
            "/Applications/Android Studio.app/Contents/jbr/Contents/Home",
            "/opt/android-studio/jbr",
            "C:/Program Files/Android/Android Studio/jbr",
        ];
        let java = std::env::var_os("JAVA_HOME").map(PathBuf::from).into_iter();
        let java = java.chain(studio.iter().map(PathBuf::from)).find(|d| d.join("bin").is_dir());
        AndroidKit { tools, platform, clang, java }
    }

    /// Un programa de Java, como `javac`.
    fn java(&self, name: &str) -> Command {
        let file = if cfg!(windows) { format!("{name}.exe") } else { name.into() };
        let place = self.java.as_ref().map(|j| j.join("bin").join(&file)).filter(|p| p.is_file());
        match place.or_else(|| in_path(name.as_ref())) {
            Some(p) => Command::new(p),
            None => fail("hace falta Java (JDK 17 o más nuevo); viene con Android Studio"),
        }
    }

    /// Una de las herramientas de Google.
    fn tool(&self, name: &str) -> Command {
        let jar = self.tools.join("lib").join(format!("{name}.jar"));
        if jar.is_file() {
            // Directo con Java: los `.bat` de Windows se confunden con los espacios.
            let mut c = self.java("java");
            if name == "d8" {
                c.arg("-cp").arg(jar).arg("com.android.tools.r8.D8");
            } else {
                c.arg("-jar").arg(jar);
            }
            return c;
        }
        Command::new(self.tools.join(if cfg!(windows) { format!("{name}.exe") } else { name.into() }))
    }
}

fn sdl_android() -> PathBuf {
    let place = own().join("sdl/android");
    if place.join("classes.jar").is_file() {
        return place;
    }
    let outer = target::download(SDL_ANDROID.0, SDL_ANDROID.1)
        .unwrap_or_else(|e| fail(format!("no se pudo bajar SDL para Android: {e}")));
    let work = TempDir::new();
    let get = |data: &[u8], to: &Path, keep: &dyn Fn(&str) -> Option<String>| {
        zip::extract(data, to, keep).unwrap_or_else(|e| fail(format!("no se pudo abrir SDL: {e}")))
    };
    get(&outer, &work.0, &|n| n.ends_with(".aar").then(|| "sdl.aar".into()));
    let part = own().join(format!("sdl/android-{}", std::process::id()));
    get(&read(&work.0.join("sdl.aar")), &part, &|n| {
        let library =
            n.strip_prefix("prefab/modules/SDL3-shared/libs/android.").filter(|n| n.ends_with(".so"));
        library.map(String::from).or_else(|| (n == "classes.jar").then(|| n.into()))
    });
    if let Err(e) = std::fs::rename(&part, &place) {
        let _ = std::fs::remove_dir_all(&part);
        fail(format!("no se pudo guardar SDL: {e}"));
    }
    place
}

pub fn setup_android() {
    sdl_android();
    println!("SDL para Android: listo.");
    let jar = own().join("bundletool.jar");
    if !jar.is_file() {
        match target::download(BUNDLETOOL.0, BUNDLETOOL.1) {
            Ok(d) => write(&jar, d),
            Err(e) => fail(format!("no se pudo bajar bundletool: {e}")),
        }
    }
    println!("bundletool, para Google Play: listo.");
    let Some(sdk) = android_home() else {
        fail(format!("falta lo de Google: {ANDROID_HELP}"));
    };
    let name = if cfg!(windows) { "sdkmanager.bat" } else { "sdkmanager" };
    let places = ["cmdline-tools/latest/bin", "cmdline-tools/bin", "tools/bin"];
    let manager = places.iter().map(|p| sdk.join(p).join(name)).find(|p| p.is_file());
    let Some(manager) = manager.or_else(|| in_path(name.as_ref())) else {
        AndroidKit::find();
        return println!("Listo. Ahora `vampire export --target android` crea el juego.");
    };
    // Las licencias las acepta la persona, en la misma ventana.
    let done = Command::new(&manager)
        .arg(format!("--sdk_root={}", sdk.display()))
        .args([
            format!("platforms;android-{ANDROID_NOW}"),
            "build-tools;36.0.0".into(),
            "ndk;28.2.13676358".into(),
        ])
        .status();
    if !done.is_ok_and(|s| s.success()) {
        fail("`sdkmanager` no pudo instalar lo que falta");
    }
    println!("Listo. Ahora `vampire export --target android` crea el juego.");
}

/// `1.2.3` da 10203: Android compara versiones con un solo número.
fn version_number(v: &str) -> u32 {
    let mut n = v.split('.').map(|p| p.parse::<u32>().unwrap_or(0).min(99));
    let mut next = || n.next().unwrap_or(0);
    (next() * 10000 + next() * 100 + next()).max(1)
}

fn manifest(game: &Game) -> String {
    let x = |t: &str| t.replace('&', "&amp;").replace('<', "&lt;").replace('"', "&quot;");
    let project = crate::project::Project::read(&game.dir);
    let mut asks: Vec<String> = vec!["INTERNET".into(), "VIBRATE".into()];
    asks.extend(project.list("android", "permissions"));
    let asks: String = asks
        .iter()
        .map(|p| if p.contains('.') { p.clone() } else { format!("android.permission.{p}") })
        .map(|p| format!("  <uses-permission android:name=\"{}\"/>\n", x(&p)))
        .collect();
    let code = project.text("android", "code").and_then(|c| c.parse().ok());
    let code = code.unwrap_or_else(|| version_number(&game.version));
    let turn = match project.text("", "orientation").as_deref() {
        Some("landscape") => " android:screenOrientation=\"sensorLandscape\"",
        Some("portrait") => " android:screenOrientation=\"sensorPortrait\"",
        _ => "",
    };
    format!(
        r#"<?xml version="1.0" encoding="utf-8"?>
<manifest xmlns:android="http://schemas.android.com/apk/res/android" package="{}" android:versionCode="{code}" android:versionName="{}">
  <uses-sdk android:minSdkVersion="{ANDROID}" android:targetSdkVersion="{ANDROID_NOW}"/>
{asks}  <uses-feature android:glEsVersion="0x00030000" android:required="true"/>
  <uses-feature android:name="android.hardware.touchscreen" android:required="false"/>
  <uses-feature android:name="android.hardware.gamepad" android:required="false"/>
  <uses-feature android:name="android.hardware.microphone" android:required="false"/>
  <uses-feature android:name="android.hardware.camera" android:required="false"/>
  <application android:label="{}" android:icon="@mipmap/icon" android:allowBackup="true" android:appCategory="game" android:extractNativeLibs="true" android:usesCleartextTraffic="true" android:hardwareAccelerated="true" android:theme="@android:style/Theme.NoTitleBar.Fullscreen">
    <activity android:name="vampire.game.Juego" android:exported="true" android:launchMode="singleInstance" android:alwaysRetainTaskState="true" android:preferMinimalPostProcessing="true"{turn} android:configChanges="layoutDirection|locale|grammaticalGender|fontScale|fontWeightAdjustment|orientation|uiMode|screenLayout|screenSize|smallestScreenSize|keyboard|keyboardHidden|navigation">
      <intent-filter>
        <action android:name="android.intent.action.MAIN"/>
        <category android:name="android.intent.category.LAUNCHER"/>
      </intent-filter>
    </activity>
  </application>
</manifest>
"#,
        x(&game.id),
        x(&game.version),
        x(&game.name)
    )
}

const ICONS: [(&str, usize); 5] =
    [("mdpi", 48), ("hdpi", 72), ("xhdpi", 96), ("xxhdpi", 144), ("xxxhdpi", 192)];

pub fn android(game: &Game, t: Target) {
    let kit = AndroidKit::find();
    let sdl = sdl_android();
    let work = TempDir::new();
    let dir = &work.0;
    let system = if t.name == "android-sim" { "x86_64" } else { "arm64-v8a" };
    // El juego es una biblioteca que abre el sistema.
    let main = dir.join("lib").join(system).join("libmain.so");
    let lib = sdl.join(system).join("libSDL3.so");
    write(&main, "");
    let start = dir.join("android.c");
    write(&start, include_str!("../lib/extra/phone/android.c"));
    let mut extra: Vec<OsString> = [
        "-shared",
        "-s",
        "-Wl,--gc-sections",
        "-Wl,-z,max-page-size=16384",
        "-Wl,-soname,libmain.so",
        "-Wl,--no-undefined",
    ]
    .iter()
    .map(OsString::from)
    .collect();
    extra.extend([start.into(), lib.clone().into(), "-llog".into(), "-landroid".into()]);
    let links = compile(game, &main, &extra);
    if !game.files.is_empty() {
        pack::append(&main, &game.files).unwrap_or_else(|e| fail(e));
    }
    copy(&lib, &dir.join("lib").join(system).join("libSDL3.so"));
    // Lo que va en Java: la pantalla de SDL y lo de Vampire.
    write(&dir.join("java/Juego.java"), include_str!("../lib/extra/phone/Juego.java"));
    write(&dir.join("java/Red.java"), include_str!("../lib/extra/phone/Red.java"));
    let jar = sdl.join("classes.jar");
    let with = std::env::join_paths([&kit.platform, &jar]).unwrap_or_else(|e| fail(e));
    let classes = dir.join("clases");
    run(kit
        .java("javac")
        .args(["-nowarn", "-encoding", "UTF-8", "-source", "8", "-target", "8", "-classpath"])
        .arg(with)
        .arg("-d")
        .arg(&classes)
        .arg(dir.join("java/Juego.java"))
        .arg(dir.join("java/Red.java")));
    let mut d8 = kit.tool("d8");
    d8.args(["--release", "--min-api", &ANDROID.to_string(), "--lib"])
        .arg(&kit.platform)
        .arg("--output")
        .arg(dir)
        .arg(&jar);
    for e in std::fs::read_dir(classes.join("vampire/game")).into_iter().flatten().flatten() {
        d8.arg(e.path());
    }
    run(&mut d8);
    write(&dir.join("AndroidManifest.xml"), manifest(game));
    for (name, size) in ICONS {
        write(&dir.join(format!("res/mipmap-{name}/icon.png")), game.icon.resized(size).png());
    }
    let res = dir.join("res.zip");
    run(kit.tool("aapt2").arg("compile").arg("--dir").arg(dir.join("res")).arg("-o").arg(&res));
    let link = |out: &Path, more: &[&str]| {
        run(kit
            .tool("aapt2")
            .arg("link")
            .args(more)
            .arg("-o")
            .arg(out)
            .arg("-I")
            .arg(&kit.platform)
            .arg("--manifest")
            .arg(dir.join("AndroidManifest.xml"))
            .arg(&res));
    };
    let raw = dir.join("base.apk");
    link(&raw, &[]);
    run(kit
        .java("jar")
        .arg("-uMf")
        .arg(&raw)
        .arg("-C")
        .arg(dir)
        .arg("classes.dex")
        .arg("-C")
        .arg(dir)
        .arg("lib"));
    let even = dir.join("parejo.apk");
    run(kit.tool("zipalign").args(["-P", "16", "-f", "4"]).arg(&raw).arg(&even));

    // Se firma siempre: sin firma, Android no instala nada.
    let own_key = setting(game, "android", "key").map(|k| game.dir.join(k));
    let pass = std::env::var("VAMPIRE_ANDROID_PASSWORD").ok();
    let (key, pass) = match own_key {
        Some(k) => (
            k,
            pass.unwrap_or_else(|| {
                fail("falta la clave de tu firma: ponla en la variable de entorno VAMPIRE_ANDROID_PASSWORD")
            }),
        ),
        None => (test_key(&kit), "android".into()),
    };
    let signed = dir.join("juego.apk");
    run(kit
        .tool("apksigner")
        .args(["sign", "--ks"])
        .arg(&key)
        .args(["--ks-pass", "env:VAMPIRE_CLAVE", "--out"])
        .arg(&signed)
        .arg(&even)
        .env("VAMPIRE_CLAVE", &pass));
    let title = file_name(&game.name);
    let mut files: Vec<File> = vec![(format!("{title}.apk"), read(&signed), false)];

    // Google Play pide otro archivo, y con tu propia firma.
    let tool = own().join("bundletool.jar");
    let own_key = setting(game, "android", "key").is_some();
    if own_key && tool.is_file() {
        let base = dir.join("base.zip");
        link(&base, &["--proto-format"]);
        let module = dir.join("modulo");
        zip::extract(&read(&base), &module, |n| {
            Some(if n == "AndroidManifest.xml" { "manifest/AndroidManifest.xml".into() } else { n.into() })
        })
        .unwrap_or_else(|e| fail(e));
        copy(&dir.join("classes.dex"), &module.join("dex/classes.dex"));
        for name in ["libmain.so", "libSDL3.so"] {
            copy(&dir.join("lib").join(system).join(name), &module.join("lib").join(system).join(name));
        }
        let ready = dir.join("listo.zip");
        run(kit.java("jar").arg("-cMf").arg(&ready).arg("-C").arg(&module).arg("."));
        let how = dir.join("como.json");
        write(&how, "{\"optimizations\":{\"uncompressNativeLibraries\":{\"enabled\":false}}}");
        let bundle = dir.join("juego.aab");
        let arg = |k: &str, p: &Path| {
            let mut a = OsString::from(k);
            a.push(p);
            a
        };
        run(kit
            .java("java")
            .arg("-jar")
            .arg(&tool)
            .arg("build-bundle")
            .arg(arg("--modules=", &ready))
            .arg(arg("--config=", &how))
            .arg(arg("--output=", &bundle)));
        let name = setting(game, "android", "alias").unwrap_or_else(|| "vampire".into());
        run(kit
            .java("jarsigner")
            .arg("-keystore")
            .arg(&key)
            .args(["-storepass:env", "VAMPIRE_CLAVE"])
            .arg(&bundle)
            .arg(name)
            .env("VAMPIRE_CLAVE", &pass));
        files.push((format!("{title}.aab"), read(&bundle), false));
    }
    files.push(("LICENCIAS.txt".into(), licenses(&links).into(), false));
    save(game, t.name, &files);
    println!("Para probarlo con el teléfono conectado: `adb install -r \"{title}.apk\"`");
    if !own_key {
        println!(
            "Va con una firma de prueba. Para publicarlo pon tu firma en `[android] key` de `vampire.toml`."
        );
    }
}

/// Una firma para probar, siempre la misma en este equipo.
fn test_key(kit: &AndroidKit) -> PathBuf {
    let key = own().join("android-prueba.jks");
    if !key.is_file() {
        let _ = std::fs::create_dir_all(own());
        run(kit.java("keytool").args(["-genkeypair", "-keystore"]).arg(&key).args([
            "-storepass",
            "android",
            "-keypass",
            "android",
            "-alias",
            "vampire",
            "-keyalg",
            "RSA",
            "-keysize",
            "2048",
            "-validity",
            "10000",
            "-dname",
            "CN=Vampire de prueba",
        ]));
    }
    key
}

// ---- iOS ----

fn need_mac() {
    if !cfg!(target_os = "macos") {
        fail("los juegos de iPhone solo se pueden crear en una Mac con Xcode: así lo pide Apple");
    }
}

fn sdl_apple() -> PathBuf {
    let place = own().join("sdl/apple");
    if place.is_dir() {
        return place;
    }
    let data = target::download(SDL_APPLE.0, SDL_APPLE.1)
        .unwrap_or_else(|e| fail(format!("no se pudo bajar SDL para Apple: {e}")));
    let work = TempDir::new();
    let (image, disk) = (work.0.join("sdl.dmg"), work.0.join("disco"));
    write(&image, data);
    run(Command::new("hdiutil")
        .args(["attach", "-quiet", "-nobrowse", "-readonly", "-mountpoint"])
        .arg(&disk)
        .arg(&image));
    let part = own().join(format!("sdl/apple-{}", std::process::id()));
    let _ = std::fs::create_dir_all(own().join("sdl"));
    let copied = Command::new("cp").arg("-R").arg(disk.join("SDL3.xcframework")).arg(&part).status();
    let _ = Command::new("hdiutil").args(["detach", "-quiet"]).arg(&disk).status();
    if !copied.is_ok_and(|s| s.success()) || std::fs::rename(&part, &place).is_err() {
        let _ = std::fs::remove_dir_all(&part);
        fail("no se pudo guardar SDL para Apple");
    }
    place
}

pub fn setup_ios() {
    need_mac();
    sdl_apple();
    println!("SDL para iPhone, iPad y Mac: listo.");
    let there = Command::new("xcrun").args(["--sdk", "iphoneos", "--show-sdk-path"]).output();
    if !there.is_ok_and(|o| o.status.success()) {
        println!("Para juegos de iPhone falta Xcode; se instala gratis desde la App Store.");
    }
}

pub fn ios(game: &Game, t: Target) {
    need_mac();
    let sdl = sdl_apple();
    let sim = t.name == "ios-sim";
    let kit = sdl.join(if sim { "ios-arm64_x86_64-simulator" } else { "ios-arm64" });
    let work = TempDir::new();
    let title = file_name(&game.name);
    let app = work.0.join("Payload").join(format!("{title}.app"));
    let main = app.join("juego");
    write(&main, "");
    let start = work.0.join("ios.m");
    write(&start, include_str!("../lib/extra/phone/ios.m"));
    let mut extra: Vec<OsString> = vec![start.into(), "-F".into(), kit.clone().into()];
    extra.extend(
        ["-framework", "SDL3", "-Wl,-rpath,@executable_path/Frameworks", "-Wl,-dead_strip"]
            .map(OsString::from),
    );
    for f in ["Foundation", "CFNetwork", "OpenGLES", "Security"] {
        extra.extend(["-framework".into(), f.into()]);
    }
    let links = compile(game, &main, &extra);
    run(Command::new("cp")
        .arg("-R")
        .arg(kit.join("SDL3.framework"))
        .arg(app.join("Frameworks/"))
        .current_dir({
            let _ = std::fs::create_dir_all(app.join("Frameworks"));
            &app
        }));
    for (name, path) in &game.files {
        copy(path, &app.join(name));
    }
    write(&app.join("LICENCIAS.txt"), licenses(&links));

    // El ícono: Xcode lo guarda en un archivo propio, y sin eso la App Store no lo acepta.
    let icons = work.0.join("Imagenes.xcassets");
    let set = icons.join("AppIcon.appiconset");
    write(&set.join("icono.png"), game.icon.resized(1024).solid().png());
    write(
        &set.join("Contents.json"),
        r#"{"images":[{"filename":"icono.png","idiom":"universal","platform":"ios","size":"1024x1024"}],"info":{"author":"xcode","version":1}}"#,
    );
    let part = work.0.join("icono.plist");
    let platform = if sim { "iphonesimulator" } else { "iphoneos" };
    let made = Command::new("xcrun")
        .args(["actool", "--app-icon", "AppIcon", "--platform", platform, "--minimum-deployment-target", IOS])
        .args(["--target-device", "iphone", "--target-device", "ipad", "--output-partial-info-plist"])
        .arg(&part)
        .arg("--compile")
        .arg(&app)
        .arg(&icons)
        .output();
    let info = app.join("Info.plist");
    write(&info, ios_plist(game, sim));
    if made.is_ok_and(|o| o.status.success()) && part.is_file() {
        run(Command::new("/usr/libexec/PlistBuddy")
            .arg("-c")
            .arg(format!("Merge {}", part.display()))
            .arg(&info));
    }

    // Para un teléfono de verdad hace falta la cuenta de Apple de quien hizo el juego.
    let identity = setting(game, "ios", "identity").filter(|_| !sim);
    let sign = |what: &Path, who: &str, more: &[OsString]| {
        run(Command::new("codesign").args(["--force", "--sign", who]).args(more).arg(what));
    };
    let mut rights: Vec<OsString> = vec![];
    if identity.is_some() {
        let Some(profile) = setting(game, "ios", "profile").map(|p| game.dir.join(p)) else {
            fail("falta `profile` en `[ios]` de `vampire.toml`: el archivo `.mobileprovision` de tu cuenta de Apple")
        };
        copy(&profile, &app.join("embedded.mobileprovision"));
        let plain = work.0.join("perfil.plist");
        write(&plain, run(Command::new("security").args(["cms", "-D", "-i"]).arg(&profile)));
        let file = work.0.join("permisos.plist");
        run(Command::new("plutil").args(["-extract", "Entitlements", "xml1", "-o"]).arg(&file).arg(&plain));
        rights = vec!["--entitlements".into(), file.into()];
    }
    let who = identity.as_deref().unwrap_or("-");
    sign(&app.join("Frameworks/SDL3.framework"), who, &[]);
    sign(&app, who, &rights);

    let mut files: Vec<File> = vec![];
    if sim {
        collect(&app, &format!("{title}.app"), &mut files);
    } else {
        let mut inside: Vec<File> = vec![];
        collect(&app, &format!("Payload/{title}.app"), &mut inside);
        files.push((format!("{title}.ipa"), zip::create(&inside), false));
    }
    save(game, t.name, &files);
    if sim {
        println!("Para probarlo: `xcrun simctl install booted \"{title}.app\"`");
    } else if identity.is_none() {
        println!("Va sin firmar. Para instalarlo pon `identity` y `profile` en `[ios]` de `vampire.toml`.");
    }
}

/// Todo lo que hay en una carpeta, con los nombres que tendrá.
fn collect(dir: &Path, name: &str, to: &mut Vec<File>) {
    let mut all: Vec<_> = std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path()).collect();
    all.sort();
    for p in all {
        let name = format!("{name}/{}", p.file_name().unwrap_or_default().to_string_lossy());
        if p.is_dir() {
            collect(&p, &name, to);
        } else {
            let run = ["juego", "SDL3"].iter().any(|n| p.ends_with(n));
            to.push((name, read(&p), run));
        }
    }
}

fn ios_plist(game: &Game, sim: bool) -> String {
    let list = |k: &str, v: &[&str]| {
        let all: String = v.iter().map(|x| format!("<string>{x}</string>")).collect();
        format!("  <key>{k}</key><array>{all}</array>\n")
    };
    let (up, left, right) = (
        "UIInterfaceOrientationPortrait",
        "UIInterfaceOrientationLandscapeLeft",
        "UIInterfaceOrientationLandscapeRight",
    );
    let project = crate::project::Project::read(&game.dir);
    let turns: &[&str] = match project.text("", "orientation").as_deref() {
        Some("landscape") => &[left, right],
        Some("portrait") => &[up],
        _ => &[up, left, right],
    };
    let more = [
        format!("  <key>MinimumOSVersion</key><string>{IOS}</string>\n"),
        list("CFBundleSupportedPlatforms", &[if sim { "iPhoneSimulator" } else { "iPhoneOS" }]),
        list("UIRequiredDeviceCapabilities", &["arm64"]),
        list("UISupportedInterfaceOrientations", turns),
        "  <key>UIDeviceFamily</key><array><integer>1</integer><integer>2</integer></array>\n".into(),
        "  <key>UILaunchScreen</key><dict/>\n  <key>LSRequiresIPhoneOS</key><true/>\n".into(),
        "  <key>UIRequiresFullScreen</key><true/>\n  <key>UIStatusBarHidden</key><true/>\n".into(),
        "  <key>NSAppTransportSecurity</key><dict><key>NSAllowsArbitraryLoads</key><true/></dict>\n".into(),
    ]
    .concat();
    let base = plist(game, "juego");
    let skip = ["LSMinimumSystemVersion", "CFBundleIconFile", "NSHighResolutionCapable"];
    let base: String =
        base.lines().filter(|l| !skip.iter().any(|s| l.contains(s))).map(|l| format!("{l}\n")).collect();
    match base.rfind("</dict></plist>") {
        Some(at) => format!("{}{more}{}", &base[..at], &base[at..]),
        None => fail("no se pudo preparar el juego"),
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn versions_become_one_number() {
        for (v, n) in [("1.2.3", 10203), ("1.0", 10000), ("2", 20000), ("", 1), ("1.250", 19900)] {
            assert_eq!(super::version_number(v), n, "{v}");
        }
    }
}
