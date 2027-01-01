# Sharing your game

[Español](../es/publicar.md) · [Back to the start](../../README.md)

`vampire export` leaves the game ready to give to other people: a ZIP with everything inside, with its icon, its drawings and its sounds. Whoever receives it does not need Vampire or anything else.

```bash
vampire export --target windows,linux,macos,web
```

The result goes into the `export` folder.

| Target | What comes out | Where you can create it |
|---|---|---|
| `windows` | A folder with the `.exe` | Windows, Linux, macOS |
| `linux` | A folder with the program | Windows, Linux, macOS |
| `macos` | An `.app` | Windows, Linux, macOS |
| `web` | A page, ready for [itch.io](https://itch.io) | Windows, Linux, macOS |
| `android` | An `.apk`, and the `.aab` that Google Play asks for | Windows, Linux, macOS |
| `ios` | An `.ipa` | Only a Mac with Xcode, as Apple requires |

Without `--target` it uses the system you are on. `windows` and `linux` are for x64 processors, and `macos` is for Macs with an Apple chip. For another processor, write `windows-arm64`, `linux-arm64` or `macos-x64`.

## Describing your game

`vampire.toml`, next to `main.vamp`, says how the game is called and what goes with it. `vampire new` creates it for you.

```toml
name = "The Cave"
version = "1.2.0"
author = "Ana"
id = "com.ana.cave"            # unique, never changes
icon = "art/icon.png"          # a square PNG; 1024 x 1024 is best
files = ["art", "sounds"]      # folders and files the game opens
orientation = "landscape"      # on phones: landscape, portrait, or nothing for both
```

If a drawing or a sound is missing in the exported game, its folder is probably not in `files`.

## Before the first time

For `windows`, `linux` and `macos` there is nothing to install, on any of the three systems.

A C compiler is needed only for `macos-x64` and `windows-arm64`, or if your project has C files and you export to another system. Get it with:

```bash
vampire setup
```

### Browser

```bash
vampire setup web
```

This downloads [Emscripten](https://emscripten.org), the tool that turns programs into web pages. It needs `git` and Python 3. After exporting, look at the game with:

```bash
vampire serve "export/The Cave-1.2.0-web"
```

To publish it on itch.io, upload the ZIP and choose “This file will be played in the browser”. In a browser, what the player saves stays in that browser; `parallel` does the tasks one after the other; and connections go through `http` and `websocket`, because pages cannot open other kinds.

### Android

1. Install [Android Studio](https://developer.android.com/studio), which brings Google's tools and Java.
2. Run `vampire setup android` and accept Google's licenses.
3. Run `vampire export --target android`.

Connect a phone with USB debugging turned on and install the game:

```bash
adb install -r "export/The Cave-1.2.0-android/The Cave.apk"
```

It works on Android 9 and newer. To see what the game prints: `adb logcat -s Vampire`.

To publish on Google Play you need your own signature. Create it once and keep it safe: without it you cannot update your game.

```bash
keytool -genkeypair -keystore my-key.jks -alias vampire -keyalg RSA -keysize 2048 -validity 10000
```

```toml
[android]
key = "my-key.jks"
permissions = ["RECORD_AUDIO"]   # only if the game uses the microphone, for example
```

Put its password in the environment variable `VAMPIRE_ANDROID_PASSWORD`, never in a file. The export then creates the `.aab` too.

### iPhone and iPad

1. On a Mac, install Xcode from the App Store and open it once.
2. Run `vampire setup ios`.
3. Run `vampire export --target ios-sim` to try it in the simulator.

To install it on a real device or send it to the App Store you need an Apple developer account:

```toml
[ios]
identity = "Apple Distribution: Ana (ABCDE12345)"
profile = "cave.mobileprovision"
```

### macOS

Games created on another system are not signed by Apple. The first time, the player has to right-click the game and choose “Open”. To avoid it, sign and notarize the `.app` with your Apple developer account.

## Just the program

If you are not making a game, or only want the executable:

```bash
vampire build --with data -o my-program
```

`--with` puts files inside the executable, and `--target` creates it for another system.

## What has been tested

Every change to Vampire is tested on Windows, Linux and macOS, and a test game is opened in an Android emulator, an iPhone simulator and a browser. Physical phones have not been part of those tests.

## Licenses

The export includes `LICENCIAS.txt`, with the licenses of the code by other people that your game uses. Keep it with the game. Vampire asks nothing else from you: your game is yours.
