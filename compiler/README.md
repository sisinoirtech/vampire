# El compilador, escrito en Vampire

Hace lo mismo que `src`, con las mismas partes:

| Archivo | Qué hace |
|---|---|
| `lexer.vamp` | Separa el código en piezas |
| `parser.vamp` | Junta las piezas en un árbol, `ast.vamp` |
| `decls.vamp` | Lee los tipos y funciones de todos los archivos |
| `typed.vamp` | El programa ya revisado |
| `diag.vamp` | Los mensajes de error |
