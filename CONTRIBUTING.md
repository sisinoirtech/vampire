# Working on Vampire

[Español](CONTRIBUTING.es.md)

This page is for people who want to change Vampire itself. To use it, start with the [README](README.md).

For something large, open an issue first so we can talk about the design. The code, its comments and its messages are in Spanish.

## Build it

You need [Rust](https://rustup.rs) 1.77 or newer, and `gcc` or `clang`. On Windows, use the `x86_64-pc-windows-gnu` version of Rust with [WinLibs](https://winlibs.com) or MSYS2.

```bash
git clone https://github.com/sisinoirtech/vampire
```

```bash
cd vampire && cargo build --release
```

The program is left in `target/release/vampire`. While you work on the libraries, set `VAMPIRE_LIB` to the `lib` folder and your changes are used without building again. Changes to `.h` files do need it.

## Test it

```bash
cargo test
```

And with the tool written in Vampire:

```bash
vampire run tests/native.vamp vampire
```

The tests compile real programs and, if the C compiler allows it, look for memory errors while they run. The examples in the documentation are checked too.

| Folder | What it holds |
|---|---|
| `tests/run/` | A program, and in a `.out` file with the same name, what it has to print |
| `tests/errors/` | Code with mistakes, each one marked with `//! part of the message` on its line |
| `tests/panics/` | Programs that have to stop, marked the same way |
| `tests/window/` | Programs with a window |
| `tests/phone/` | The game that is opened on the simulated phones |

3D is only drawn if there is a screen:

```bash
VAMPIRE_TEST_SDL=1 VAMPIRE_TEST_3D=1 cargo test windows_images
```

The VS Code extension has its own tests:

```bash
cd editors/vscode && npm install && npm test
```

## How it is organized

On Linux and Windows with an x64 processor, the tool is written in Vampire and lives in `compiler/`: it goes from text to processor code without using C. [compiler/README.md](compiler/README.md), in Spanish, tells how it is made and how to build it. Macs and ARM processors use the one in `src/`, which goes through C.

There, a program goes through these steps: text → tokens → tree → checked tree → C → executable.

| File | What it does |
|---|---|
| `src/lexer.rs` | Text to tokens. The words of the language are here |
| `src/parser.rs`, `src/ast.rs` | Tokens to a tree |
| `src/check/`, `src/typed.rs` | Names, types and permissions |
| `src/codegen.rs` | Checked program to C |
| `src/parts.rs` | Splits that C to compile only what changed |
| `src/target.rs`, `src/export.rs`, `src/phones.rs` | Other systems, and games ready to share |
| `src/live.rs`, `src/debug.rs`, `src/measure.rs` | `live`, `debug`, `profile` and `memory` |
| `src/ide.rs`, `src/format.rs`, `src/doc.rs` | Editors, formatter and documentation |
| `src/names.rs` | The name of each library, and other names people search for |
| `runtime/` | C code that goes with every program |
| `lib/` | The libraries, written in Vampire; some rely on a `.c` file |
| `editors/vscode/` | The VS Code extension |

A new word in the language also goes in `editors/vscode/syntaxes`, and a new library in `compiler/names.vamp`, `src/names.rs`, `docs/en/libraries.md` and `docs/es/bibliotecas.md`. A test tells you if one is missing.

## Principles

- One way to write each thing.
- Every error says where it is and, if possible, how to fix it.
- A program without `unsafe` cannot corrupt memory.
- Checking stays fast: microseconds for a normal file.

To measure it:

```bash
python3 benches/generar.py 100000 > big.vamp
```

```bash
target/release/vampire check big.vamp
```

## Publishing a version

Change the number in `compiler/main.vamp`, in `Cargo.toml` and in `editors/vscode/package.json`, and push the change. On the GitHub page, under Actions, open “Publicar”, press “Run workflow” and type the version. GitHub builds everything, installs it on clean machines, and publishes it only if it works on all of them.

Code by other people goes in `lib/third_party`, unchanged, with its license, and is listed in [THIRD_PARTY.md](THIRD_PARTY.md).
