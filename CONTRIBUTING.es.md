# Trabajar en Vampire

[English](CONTRIBUTING.md)

Esta página es para quien quiera cambiar Vampire mismo. Para usarlo, empieza por el [README](README.es.md).

Si es algo grande, abre antes un issue y conversamos el diseño. El código, sus comentarios y sus mensajes están en español.

## Compilarlo

Necesitas [Rust](https://rustup.rs) 1.77 o más nuevo, y `gcc` o `clang`. En Windows, la versión `x86_64-pc-windows-gnu` de Rust con [WinLibs](https://winlibs.com) o MSYS2.

```bash
git clone https://github.com/sisinoirtech/vampire
```

```bash
cd vampire && cargo build --release
```

El programa queda en `target/release/vampire`. Mientras trabajas en las bibliotecas, pon en `VAMPIRE_LIB` la carpeta `lib` y tus cambios se usan sin volver a compilar. Los de archivos `.h` sí lo necesitan.

## Probarlo

```bash
cargo test
```

Y con la herramienta escrita en Vampire:

```bash
vampire run tests/native.vamp vampire
```

Las pruebas compilan programas reales y, si el compilador de C lo permite, buscan errores de memoria mientras corren. También se revisan los ejemplos de la documentación.

| Carpeta | Qué hay |
|---|---|
| `tests/run/` | Un programa y, en un `.out` con el mismo nombre, lo que tiene que mostrar |
| `tests/errors/` | Código con errores, cada uno marcado con `//! parte del mensaje` en su línea |
| `tests/panics/` | Programas que tienen que detenerse, marcados igual |
| `tests/window/` | Programas con ventana |
| `tests/phone/` | El juego que se abre en los teléfonos simulados |

El 3D solo se dibuja si hay pantalla:

```bash
VAMPIRE_TEST_SDL=1 VAMPIRE_TEST_3D=1 cargo test windows_images
```

La extensión de VS Code tiene sus propias pruebas:

```bash
cd editors/vscode && npm install && npm test
```

## Cómo está organizado

En Linux y Windows con procesador x64, la herramienta está escrita en Vampire y vive en `compiler/`: pasa de texto a código del procesador sin usar C. Cómo está hecha y cómo construirla se cuenta en [compiler/README.md](compiler/README.md). En Mac y en procesadores ARM se usa la de `src/`, que pasa por C.

Ahí un programa pasa por estos pasos: texto → piezas → árbol → árbol revisado → C → ejecutable.

| Archivo | Qué hace |
|---|---|
| `src/lexer.rs` | Texto a piezas. Aquí están las palabras del lenguaje |
| `src/parser.rs`, `src/ast.rs` | Piezas a un árbol |
| `src/check/`, `src/typed.rs` | Nombres, tipos y permisos |
| `src/codegen.rs` | Programa revisado a C |
| `src/parts.rs` | Divide ese C para compilar solo lo que cambió |
| `src/target.rs`, `src/export.rs`, `src/phones.rs` | Otros sistemas, y juegos listos para repartir |
| `src/live.rs`, `src/debug.rs`, `src/measure.rs` | `live`, `debug`, `profile` y `memory` |
| `src/ide.rs`, `src/format.rs`, `src/doc.rs` | Editores, orden del código y documentación |
| `src/names.rs` | El nombre de cada biblioteca, y otros nombres con que se la busca |
| `runtime/` | Código C que acompaña a cada programa |
| `lib/` | Las bibliotecas, escritas en Vampire; algunas se apoyan en un `.c` |
| `editors/vscode/` | La extensión de VS Code |

Una palabra nueva del lenguaje va también en `editors/vscode/syntaxes`, y una biblioteca nueva, en `compiler/names.vamp`, `src/names.rs`, `docs/en/libraries.md` y `docs/es/bibliotecas.md`. Una prueba avisa si falta alguna.

## Criterios

- Una sola forma de escribir cada cosa.
- Todo error dice dónde está y, si se puede, cómo arreglarlo.
- Un programa sin `unsafe` no puede dañar la memoria.
- La revisión sigue siendo rápida: microsegundos para un archivo normal.

Para medirla:

```bash
python3 benches/generar.py 100000 > grande.vamp
```

```bash
target/release/vampire check grande.vamp
```

## Publicar una versión

Cambia el número en `compiler/main.vamp`, en `Cargo.toml` y en `editors/vscode/package.json`, y sube el cambio. En la página de GitHub, en Actions, abre «Publicar», aprieta «Run workflow» y escribe la versión. GitHub arma todo, lo instala en equipos limpios, y lo publica solo si funciona en todos.

El código de otras personas va en `lib/third_party`, sin cambios, con su licencia, y se anota en [THIRD_PARTY.md](THIRD_PARTY.md).
