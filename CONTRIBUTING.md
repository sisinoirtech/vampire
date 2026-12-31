# Colaborar con Vampire

Las tareas pendientes están en [docs/plan.md](docs/plan.md). Para algo grande, abre primero un issue y conversemos el diseño.

## Preparar

```bash
cargo test
```

Necesitas Rust y `gcc` o `clang`. Las pruebas compilan programas reales y, si el compilador lo permite, buscan errores de memoria mientras corren.

## Cómo está organizado

| Archivo | Qué hace |
|---|---|
| `src/lexer.rs` | Texto a piezas. Aquí están las palabras del lenguaje |
| `src/parser.rs`, `src/ast.rs` | Piezas a un árbol con el programa |
| `src/check/`, `src/typed.rs` | Revisa nombres, tipos y permisos |
| `src/codegen.rs` | Programa revisado a C |
| `src/parts.rs` | Divide ese C para compilar solo lo que cambió |
| `src/live.rs` | `vampire live`: cambios con el programa abierto |
| `runtime/` | Código C que acompaña a cada programa |
| `lib/` | Bibliotecas incluidas, escritas en Vampire; algunas se apoyan en archivos `.c` |
| `build.rs`, `src/signatures.rs` | Meten las bibliotecas dentro de la herramienta, con un resumen para revisar rápido |
| `src/names.rs` | El nombre de cada biblioteca y cómo se la suele buscar |
| `src/cache.rs` | Guarda programas ya compilados |
| `src/arena.rs` | Memoria rápida para el compilador |
| `src/main.rs` | Comandos de la herramienta |
| `editors/vscode/` | Extensión para VS Code |

## Agregar una prueba

- `tests/run/`: un programa y, en un `.out` con el mismo nombre, lo que debe mostrar.
- `tests/errors/`: código con errores. Cada uno se marca con `//! parte del mensaje` en su línea.
- `tests/panics/`: programas que deben detenerse, marcados igual.

Los ejemplos de la documentación también se revisan.

Las de la extensión se corren aparte, después de `cargo build`:

```bash
cd editors/vscode && npm install && npm test
```

Si agregas una palabra al lenguaje, agrégala también en `editors/vscode/syntaxes`; una prueba avisa si falta.

## Criterios

- Una sola forma de escribir cada cosa.
- Todo error dice dónde está y, si se puede, cómo arreglarlo.
- Un programa sin `unsafe` no puede dañar la memoria.
- La revisión se mantiene rápida. Para medirla:

```bash
python3 benches/generar.py 100000 > /tmp/grande.vamp
```

```bash
cargo run --release -- check /tmp/grande.vamp
```

Al publicar un número, indica en qué equipo se midió.

## Código de otros

`lib/third_party` tiene bibliotecas de otros autores, sin cambios salvo el nombre de algún archivo. El texto de cada licencia está en el mismo archivo o a su lado.

| Archivo | Para qué | De quién | Licencia |
|---|---|---|---|
| `stb_truetype.h`, `stb_image.h`, `stb_vorbis.h` | Tipografías, JPG y OGG | [Sean Barrett](https://github.com/nothings/stb) | MIT o dominio público |
| `dr_mp3.h` | MP3 | [David Reid](https://github.com/mackron/dr_libs) | MIT-0 o dominio público |
| `pl_mpeg.h` | Video MPEG-1 | [Dominic Szablewski](https://github.com/phoboslab/pl_mpeg) | MIT |
| `monocypher.h`, `monocypher_code.h` | Cifrado | [Loup Vaillant](https://github.com/LoupVaillant/Monocypher) | BSD de 2 cláusulas o CC0 |

## Probar el 3D

Las pruebas corren sin pantalla, y ahí no hay OpenGL. Para dibujar de verdad y comparar el resultado, en un equipo con pantalla:

```bash
VAMPIRE_TEST_3D=1 cargo test windows_images
```
