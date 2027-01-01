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
| `elf.vamp` | Arma el programa para Linux |
| `live.vamp` | Compara dos versiones de un programa y arma el cambio para el que está abierto |
| `main.vamp` | La herramienta: `run`, `live`, `build`, `check` y `test` |
| `diag.vamp` | Los mensajes de error |

Se compila a sí mismo, y el resultado es idéntico. Hay dos formas de generar un programa: la nativa, que hoy funciona en Linux, y la que pasa por C, que se usa en los demás sistemas. Lo que un programa nativo usa mientras corre (memoria, textos, listas, archivos, hilos) está en `lib/native/core.vamp`.

Un programa nativo llama directo a C: a las bibliotecas del sistema y a los archivos `.c` que nombra en `extern`. Todo queda en un solo ejecutable. `vampire prepare` deja compiladas las partes en C que vienen con Vampire.

De las bibliotecas solo lee y revisa las funciones que el programa usa.

Las bibliotecas con partes en C tienen la misma parte en Vampire dentro de `lib/native`, con el mismo nombre de archivo. El código nativo usa esa.

Para construir la herramienta con una que ya funcione:

```bash
vampire build compiler/main.vamp -o vampire-nativo
```
