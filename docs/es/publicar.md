# Repartir tu juego

[English](../en/publish.md) · [Volver al comienzo](../../README.es.md)

`vampire export` deja el juego listo para dárselo a otras personas: un ZIP con todo adentro, con su ícono, sus dibujos y sus sonidos. Quien lo recibe no necesita Vampire ni nada más.

```bash
vampire export --target windows,linux,macos,web
```

El resultado queda en la carpeta `export`.

| Destino | Qué sale | Dónde se puede crear |
|---|---|---|
| `windows` | Una carpeta con el `.exe` | Windows, Linux, macOS |
| `linux` | Una carpeta con el programa | Windows, Linux, macOS |
| `macos` | Una `.app` | Windows, Linux, macOS |
| `web` | Una página, lista para [itch.io](https://itch.io) | Windows, Linux, macOS |
| `android` | Un `.apk`, y el `.aab` que pide Google Play | Windows, Linux, macOS |
| `ios` | Un `.ipa` | Solo una Mac con Xcode, porque Apple lo exige |

Sin `--target` usa el sistema en que estás. `windows` y `linux` son para procesadores x64, y `macos` para las Mac con chip de Apple. Para otro procesador se escribe `windows-arm64`, `linux-arm64` o `macos-x64`.

## Los datos de tu juego

`vampire.toml`, junto a `main.vamp`, dice cómo se llama el juego y qué lleva. `vampire new` lo crea por ti.

```toml
name = "La cueva"
version = "1.2.0"
author = "Ana"
id = "com.ana.cueva"             # único, y no cambia nunca
icon = "dibujos/icono.png"       # un PNG cuadrado; lo mejor es 1024 x 1024
files = ["dibujos", "sonidos"]   # las carpetas y archivos que abre el juego
orientation = "landscape"        # en teléfonos: landscape, portrait, o nada para las dos
```

Si en el juego exportado falta un dibujo o un sonido, seguramente su carpeta no está en `files`.

## Antes de la primera vez

Para `windows`, `linux` y `macos` no hay que instalar nada, en ninguno de los tres sistemas.

Hace falta un compilador de C solo para `macos-x64` y `windows-arm64`, o si tu proyecto tiene archivos en C y exportas a otro sistema. Se trae con:

```bash
vampire setup
```

### Navegador

```bash
vampire setup web
```

Baja [Emscripten](https://emscripten.org), la herramienta que convierte programas en páginas. Necesita `git` y Python 3. Después de exportar, mira el juego con:

```bash
vampire serve "export/La cueva-1.2.0-web"
```

Para publicarlo en itch.io, sube el ZIP y elige “This file will be played in the browser”. En un navegador, lo que se guarda queda en ese navegador; `parallel` hace las tareas una después de otra; y las conexiones van por `http` y `websocket`, porque las páginas no pueden abrir de otro tipo.

### Android

1. Instala [Android Studio](https://developer.android.com/studio), que trae las herramientas de Google y Java.
2. Ejecuta `vampire setup android` y acepta las licencias de Google.
3. Ejecuta `vampire export --target android`.

Conecta un teléfono con la depuración por USB encendida e instala el juego:

```bash
adb install -r "export/La cueva-1.2.0-android/La cueva.apk"
```

Funciona desde Android 9. Para ver lo que escribe el juego: `adb logcat -s Vampire`.

Para publicar en Google Play necesitas tu propia firma. Créala una vez y guárdala bien: sin ella no podrás actualizar tu juego.

```bash
keytool -genkeypair -keystore mi-firma.jks -alias vampire -keyalg RSA -keysize 2048 -validity 10000
```

```toml
[android]
key = "mi-firma.jks"
permissions = ["RECORD_AUDIO"]   # solo si el juego usa el micrófono, por ejemplo
```

Pon su contraseña en la variable de entorno `VAMPIRE_ANDROID_PASSWORD`, nunca en un archivo. Así la exportación crea también el `.aab`.

### iPhone y iPad

1. En una Mac, instala Xcode desde la App Store y ábrelo una vez.
2. Ejecuta `vampire setup ios`.
3. Ejecuta `vampire export --target ios-sim` para probarlo en el simulador.

Para instalarlo en un equipo de verdad o mandarlo a la App Store necesitas una cuenta de desarrollador de Apple:

```toml
[ios]
identity = "Apple Distribution: Ana (ABCDE12345)"
profile = "cueva.mobileprovision"
```

### macOS

Los juegos creados en otro sistema no llevan la firma de Apple. La primera vez, hay que hacer clic derecho sobre el juego y elegir “Abrir”. Para evitarlo, firma la `.app` con tu cuenta de desarrollador de Apple.

## Solo el programa

Si no es un juego, o solo quieres el ejecutable:

```bash
vampire build --with datos -o mi-programa
```

`--with` mete archivos dentro del ejecutable, y `--target` lo crea para otro sistema.

## Qué se ha probado

Cada cambio de Vampire se prueba en Windows, Linux y macOS, y un juego de prueba se abre en un Android simulado, en un iPhone simulado y en un navegador. En teléfonos de verdad todavía no se ha probado.

## Licencias

La exportación incluye `LICENCIAS.txt`, con las licencias del código de otras personas que usa tu juego. Déjalo junto al juego. Vampire no te pide nada más: tu juego es tuyo.
