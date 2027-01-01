# El compilador, escrito en Vampire

Hace lo mismo que `src`, con las mismas partes:

| Archivo | Qué hace |
|---|---|
| `lexer.vamp` | Separa el código en piezas |
| `parser.vamp` | Junta las piezas en un árbol, `ast.vamp` |
| `decls.vamp` | Lee los tipos y funciones de todos los archivos |
| `typed.vamp` | El programa ya revisado |
| `body.vamp` | Revisa el contenido de cada función |
| `check.vamp` y `load.vamp` | Unen todo: leen los archivos y las bibliotecas, y los revisan |
| `codegen.vamp` | Escribe el programa en C; `ctypes.vamp` y `uses.vamp` lo ayudan |
| `native.vamp` | Traduce el programa a instrucciones de una máquina sencilla, `machine.vamp` |
| `promote.vamp` | Lleva los valores chicos a los registros y saca copias que sobran |
| `x64.vamp` | Reparte los registros y escribe el código del procesador |
| `link.vamp` | Une al programa las partes en C que usa, ya compiladas |
| `elf.vamp` y `pe.vamp` | Arman el programa para Linux y para Windows |
| `live.vamp` | Compara dos versiones de un programa y arma el cambio para el que está abierto |
| `start.vamp` | Construye la herramienta cuando todavía no hay una |
| `main.vamp` | La herramienta y sus comandos; `tool.vamp` tiene lo que todos usan |
| `format.vamp` y `doc.vamp` | `vampire format` y `vampire doc` |
| `project.vamp`, `packages.vamp` y `pack.vamp` | El archivo del proyecto, las bibliotecas de otras personas y lo que va dentro del ejecutable |
| `ide.vamp` y `server.vamp` | Lo que usan los editores |
| `debug.vamp` y `measure.vamp` | `vampire debug`, `profile` y `memory` |
| `export.vamp`, `icon.vamp` y `sdl.vamp` | `vampire export` |
| `through_c.vamp`, `others.vamp`, `web.vamp` y `phones.vamp` | Los sistemas que todavía pasan por C |
| `serve.vamp` | `vampire serve` |
| `names.vamp` | La lista de bibliotecas incluidas |
| `diag.vamp` | Los mensajes de error |

Se compila a sí mismo, y el resultado es idéntico. Hay dos formas de generar un programa: la nativa, que funciona en Linux y Windows, y la que pasa por C, que se usa en los demás sistemas. Con `--target windows` se construye para Windows desde Linux. Lo que un programa nativo usa mientras corre (memoria, textos, listas, archivos, hilos) está en `lib/native/core.vamp`, y lo que cambia en Windows, en `lib/native/windows.vamp`.

Un programa nativo llama directo a C: a las bibliotecas del sistema y a los archivos `.c` que nombra en `extern`. Todo queda en un solo ejecutable. `vampire prepare` deja compiladas las partes en C que vienen con Vampire.

De las bibliotecas solo lee y revisa las funciones que el programa usa.

Las bibliotecas con partes en C tienen la misma parte en Vampire dentro de `lib/native`, con el mismo nombre de archivo. El código nativo usa esa.

Para construirla desde cero, con la de `src`:

```bash
target/release/vampire build compiler/start.vamp -o start
```

```bash
./start lib compiler/main.vamp vampire && chmod +x vampire
```

Busca sus bibliotecas en la carpeta `lib` que esté a su lado, o en la que diga `VAMPIRE_LIB`. Para construirla con una que ya funcione:

```bash
vampire build compiler/main.vamp -o vampire-nativo
```

Las pruebas están en `tests/native.vamp`:

```bash
vampire run tests/native.vamp vampire
```
