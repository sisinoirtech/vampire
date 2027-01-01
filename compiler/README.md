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
| `diag.vamp` | Los mensajes de error |

Se compila a sí mismo, y el resultado es idéntico. De las bibliotecas solo lee y revisa las funciones que el programa usa.
