# Vampire

Un lenguaje de programación rápido y fácil de leer, pensado para hacer videojuegos.

```vampire
---
use files
---

struct Jugador {
    nombre: text
    vida: int = 100

    fn herir(var self, golpe: int) {
        self.vida = max(self.vida - golpe, 0)
    }
}

molly {
    var luna = Jugador(nombre: "Luna")
    luna.herir(30)
    print("{luna.nombre} tiene {luna.vida} de vida")
    try files.write("partida.txt", "{luna.vida}")
}
```

- **Todo programa empieza en `molly`.** Lo que está dentro de ese bloque se ejecuta al abrirlo.
- **Los permisos se ven.** Un programa que no declara `use files` en su cabecera no puede tocar archivos: el compilador lo rechaza.
- **Revisión en microsegundos.** Un archivo de 100 líneas se revisa en unas 0,2 milésimas de segundo.
- **Los cambios se ven al instante.** Con `vampire live`, guardas el archivo y el juego abierto sigue donde estaba, con el código nuevo. Suele tomar unas 45 milésimas de segundo.
- **Programas rápidos y chicos.** Se compila a código nativo, sin intérprete ni recolector de basura. Un programa simple pesa unos 15 KB.
- **Listo para juegos.** Incluye ventana, imágenes, tipografías, sonido con efectos, mandos y pantalla táctil, cámara, luces y sombras, física, animación con esqueletos, búsqueda de caminos, menús y partidas en línea.
- **También en 3D.** Luces, sombras, reflejos, niebla, terrenos, telas, efectos, física, y personajes hechos en Blender con sus animaciones.
- **72 bibliotecas incluidas.** JSON, internet, fechas, expresiones regulares, ZIP y [muchas más](docs/lenguaje.md#bibliotecas-incluidas), con nombres que dicen lo que hacen: `compression`, `http`, `physics2d`, `lighting2d`.
- **Personajes con personalidad.** `npc` crea habitantes que sienten, recuerdan, hacen amigos y hablan según su carácter.
- **Varias cosas a la vez, sin peligro.** `parallel` reparte el trabajo entre los núcleos, y dos tareas nunca pueden estorbarse.
- **Se entiende con C.** Puede usar cualquier biblioteca escrita en C, y ese código queda a la vista.
- **Sin sorpresas.** No hay valores nulos, los errores no se pueden ignorar, y salirse de una lista o pasarse del número máximo detiene el programa con un mensaje claro.

![Un bosque con pasto, una casa de piedra, una bandera al viento y una esfera que refleja todo](docs/bosque.png)

![Luna camina por una cripta en 3D con antorchas, columnas y almas que brillan](docs/cripta3d.png)

![Luna, una vampira de pixeles, en un laberinto isométrico con monedas](docs/isometrico.png)

![Un pueblo con habitantes que conversan; una ficha muestra el carácter y el humor de una sepulturera](docs/aldea.png)

_[`examples/aldea.vamp`](examples/aldea.vamp): cada habitante tiene su personalidad, se acuerda de lo que le haces y tiene opinión de los demás._

_[`examples/bosque.vamp`](examples/bosque.vamp): decenas de miles de pastos con viento, reflejos, telas y muros tallados, en unas 100 líneas._

_[`examples/cripta3d.vamp`](examples/cripta3d.vamp): un juego en 3D con física, luces y sombras, en unas 200 líneas._

_[`examples/isometrico.vamp`](examples/isometrico.vamp): unas 250 líneas, en un ejecutable de 120 KB._

> Vampire recién empieza; esta es la versión 0.10. La sintaxis todavía puede cambiar.

## Instalar

Necesitas [Rust](https://rustup.rs) 1.77 o más nuevo para compilar la herramienta, y `gcc` o `clang` para que Vampire cree programas. Funciona en Linux, macOS y Windows. En Windows sirve el `gcc` de [WinLibs](https://winlibs.com) o MSYS2, que debe estar en el PATH; Rust se instala con la opción `x86_64-pc-windows-gnu`.

```bash
git clone https://github.com/sisinoirtech/vampire
```

```bash
cargo install --path vampire
```

## Empezar

```bash
vampire new juego
```

```bash
cd juego && vampire run
```

| Comando | Qué hace |
|---|---|
| `vampire run` | Ejecuta el programa |
| `vampire live` | Lo ejecuta y aplica tus cambios sin cerrarlo |
| `vampire check` | Revisa el código sin ejecutarlo |
| `vampire test` | Corre las pruebas |
| `vampire build` | Crea un ejecutable optimizado |
| `vampire map` | Resume permisos, tipos y funciones |
| `vampire libs` | Muestra las bibliotecas incluidas |
| `vampire guide` | Muestra la guía del lenguaje |

Para abrir ventanas hace falta también [SDL 3](docs/lenguaje.md#sdl).

Todos usan `main.vamp` si no indicas otro archivo.

## En VS Code

La extensión, en [`editors/vscode`](editors/vscode), da colores, muestra los errores mientras escribes y agrega botones para ejecutar y probar. Para armarla necesitas Node.js:

```bash
cd vampire/editors/vscode && npm run package
```

```bash
code --install-extension vampire-0.10.0.vsix
```

## Errores que ayudan

```text
error: `luna` no puede cambiar
  --> main.vamp:12:5
   |
12 |     luna.herir(30)
   |     ^^^^
   = ayuda: créalo con `var luna` en vez de `let luna`
```

Con `vampire check --json` cada mensaje sale como un objeto JSON, para editores y otras herramientas.

## Velocidad

Medido en una máquina virtual Linux x86-64 de 4 núcleos, con gcc 13. Son medianas; en tu equipo serán distintas.

| Revisar | Tiempo |
|---|---|
| 12 líneas | 0,07 ms |
| 100 líneas | 0,2 ms |
| 1.000 líneas | 0,9 ms |
| 100.000 líneas | 78 ms |

| `vampire run` en un programa chico | Tiempo |
|---|---|
| La primera vez que usas Vampire | 260 ms |
| Después de cambiar algo | 41 ms |
| Si el código no cambió | 6 ms |

| Ejecutar | Vampire | Rust | Python |
|---|---|---|---|
| [Cálculo](benches/calculo.vamp) | 40 ms | 85 ms | 1.900 ms |
| [Parecido a un juego](benches/juego.vamp) | 29 ms | 12 ms | |

Los programas de Rust son equivalentes, compilados con `-O` y con control de desborde, como los de Vampire.

## Más

- [Guía del lenguaje](docs/lenguaje.md)
- [Ejemplos](examples)
- [Hacia dónde va](docs/plan.md)
- [Todo lo que se quiere agregar](docs/lista.md)
- [Cómo colaborar](CONTRIBUTING.md)

Licencia [MIT](LICENSE).
