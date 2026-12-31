<div align="center">

<img src="docs/logo/vampire.svg" width="120" alt="Vampire">

# Vampire

**A programming language for making games. Fast to run, easy to read.**

English · [Español](README.es.md)

</div>

```vampire
---
import window, geometry
---

molly {
    var w = try window.open("Hello", 640, 360)
    var at = geometry.vec2(320, 180)
    while w.next_frame() {
        if w.is_down("left") { at.x -= 200 * w.dt }
        if w.is_down("right") { at.x += 200 * w.dt }
        w.clear(window.rgb(28, 20, 32))
        w.circle(at, 20, window.rgb(200, 40, 66))
    }
}
```

That is a complete program: it opens a window and moves a ball with the arrows. Every program starts in `molly`.

## Why Vampire

- **Everything for games is included.** Windows, images, sound, gamepads, 2D and 3D, physics, menus, saved games, online play and [202 libraries](docs/en/libraries.md) with names that say what they do. There is nothing else to look for.
- **Your changes show up instantly.** With `vampire live`, you save the file and the open game continues where it was, with the new code.
- **One game, every system.** `vampire export` creates it for Windows, Linux, macOS, browsers, Android and iPhone.
- **It is fast.** It becomes native code, with no interpreter and no garbage collector pausing your game. A simple program takes about 20 KB.
- **It catches mistakes before you run it.** There are no null values, you cannot ignore an error, and a small file is checked in under a tenth of a millisecond.
- **You can see what a program may do.** Without `use files` in its header, it cannot touch a file.

![A forest with grass, a stone house, a flag in the wind and a mirror ball](docs/img/bosque.png)

_[`examples/bosque.vamp`](examples/bosque.vamp): tens of thousands of blades of grass moved by the wind, in about 100 lines._

| | |
|---|---|
| ![An isometric maze with coins](docs/img/isometrico.png) | ![A village with people talking](docs/img/aldea.png) |
| [`isometrico.vamp`](examples/isometrico.vamp) | [`aldea.vamp`](examples/aldea.vamp): each villager has a personality and remembers you |

## Install

**Linux and macOS**

```bash
curl -fsSL https://raw.githubusercontent.com/sisinoirtech/vampire/main/install.sh | sh
```

**Windows**, in PowerShell

```powershell
irm https://raw.githubusercontent.com/sisinoirtech/vampire/main/install.ps1 | iex
```

The installer brings everything needed to run and share games. You do not need Rust, a C compiler or anything else. To uninstall, delete the folder `~/.vampire` (on Windows, `%LOCALAPPDATA%\vampire`).

## Your first program

```bash
vampire new game
```

```bash
cd game
```

```bash
vampire run
```

Open `main.vamp` with any editor and change it. For [Visual Studio Code there is an extension](docs/en/tools.md#visual-studio-code), with suggestions, errors as you type and a debugger.

## Learn

| | |
|---|---|
| [The language](docs/en/language.md) | Everything it has, with an example of each thing |
| [Making games](docs/en/games.md) | From an empty window to a 3D scene |
| [Sharing your game](docs/en/publish.md) | Windows, Linux, macOS, browsers, Android and iPhone |
| [Libraries](docs/en/libraries.md) | The 202 that are included |
| [Tools](docs/en/tools.md) | Commands, editor, debugger, other people's libraries |
| [Examples](examples) | Complete programs |

The compiler's messages, the comments inside the libraries and the examples are in Spanish.

## Errors that help

```text
error: `luna` no puede cambiar
  --> main.vamp:12:5
   |
12 |     luna.herir(30)
   |     ^^^^
   = ayuda: créalo con `var luna` en vez de `let luna`
```

_“`luna` cannot change. Help: create it with `var luna` instead of `let luna`.”_

## Speed

Measured on a Linux virtual machine with 4 cores (x86-64, gcc 13). These are medians; yours will differ.

| Checking the code | Time |
|---|---|
| 12 lines | 0.09 ms |
| 103 lines | 0.28 ms |
| 1,000 lines | 0.8 ms |
| 100,000 lines | 78 ms |

| `vampire run`, with a small program | Time |
|---|---|
| After changing something | 55 ms |
| If nothing changed | 7 ms |

## State of the project

Vampire is young: this is version 0.11, and the syntax can still change. Each change is tested on Windows, Linux and macOS, plus an Android emulator, an iPhone simulator and a browser.

If you find something wrong, [open an issue](https://github.com/sisinoirtech/vampire/issues). To work on Vampire itself, read [CONTRIBUTING.md](CONTRIBUTING.md).

[MIT](LICENSE) license. The code by other people that Vampire uses is listed in [THIRD_PARTY.md](THIRD_PARTY.md).
