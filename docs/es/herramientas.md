# Herramientas

[English](../en/tools.md) · [Volver al comienzo](../../README.es.md)

Todo se hace con el comando `vampire`. Si no dices qué archivo, usa `main.vamp`.

| Comando | Qué hace |
|---|---|
| `vampire new juego` | Crea un proyecto |
| `vampire run` | Ejecuta el programa |
| `vampire live` | Lo ejecuta, y aplica tus cambios sin cerrarlo |
| `vampire check` | Busca errores sin ejecutarlo |
| `vampire test` | Corre las pruebas |
| `vampire format` | Ordena el código |
| `vampire debug` | Lo ejecuta línea por línea |
| `vampire profile` | Muestra qué función tarda más |
| `vampire memory` | Muestra quién usa la memoria |
| `vampire build` | Crea un ejecutable optimizado |
| `vampire export` | Deja el juego [listo para repartir](publicar.md) |
| `vampire serve carpeta` | Muestra en tu navegador un juego exportado para la web |
| `vampire doc` | Crea páginas con la documentación de tu código |
| `vampire map` | Resume un archivo. `vampire map audio` muestra lo que trae una biblioteca |
| `vampire libs` | Lista las bibliotecas |
| `vampire guide` | Muestra la guía del lenguaje en la terminal |
| `vampire setup` | Baja lo que hace falta para crear programas |
| `vampire add` `install` `update` `remove` | [Bibliotecas de otras personas](#bibliotecas-de-otras-personas) |

## Visual Studio Code

La extensión da colores, sugerencias mientras escribes, errores al instante, el tipo de lo que está bajo el ratón, saltar a una definición, ordenar el código, y botones para ejecutar, probar y depurar.

Baja `vampire-vscode.vsix` de la [última versión](https://github.com/sisinoirtech/vampire/releases/latest), y en VS Code abre Extensiones, el menú `...`, “Instalar desde VSIX”.

Otros editores pueden usar `vampire lsp`, que habla el Language Server Protocol, y `vampire debug --dap` para depurar.

## Encontrar un problema

`vampire debug` se detiene en cada línea y muestra las variables.

| | |
|---|---|
| `n` | La línea siguiente |
| `s` | Entrar en la función |
| `o` | Salir de la función |
| `c` | Continuar |
| `b 12` | Detenerse en la línea 12 |
| `v` | Ver las variables |
| `w` | Ver dónde estás |
| `q` | Terminar |

En VS Code, haz clic a la izquierda de una línea para detenerte ahí y aprieta F5.

Para mirar un juego por dentro mientras lo juegas están las bibliotecas `debug_draw`, `console`, `inspector` y `profiler`. `crash_report` anota qué pasó si a alguien se le cierra el juego solo.

## Bibliotecas de otras personas

Una biblioteca es un repositorio de git con un archivo `.vamp` que se llama igual.

```bash
vampire add ana/cuevas
```

Queda en `packages/cuevas` y se usa con `import cuevas`. La versión exacta se anota en `vampire.toml`, para que todos los que trabajan en el proyecto usen la misma: `vampire install` baja las que falten.

Antes de usar una, mira qué permisos pide. Están en su cabecera, y tu programa también los tiene que declarar.

## Documentar tu código

Los comentarios que van arriba de una función, un struct o un campo pasan a ser su documentación.

```bash
vampire doc
```

`vampire doc --markdown` la escribe en archivos de texto, y `vampire doc --libs` hace lo mismo con las bibliotecas que trae Vampire.

## Ajustes

| Variable de entorno | Qué cambia |
|---|---|
| `CC` | Qué compilador de C usar |
| `VAMPIRE_CFLAGS` | Más opciones para ese compilador |
| `VAMPIRE_CACHE_DIR` | Dónde se guardan los programas compilados. Vacía, no guarda ninguno |
| `VAMPIRE_HOME` | Dónde deja `vampire setup` lo que baja |

`vampire clean` borra los programas compilados que guarda.
