<div align="center">

<img src="docs/logo/vampire.svg" width="120" alt="Vampire">

# Vampire

**Un lenguaje de programación para hacer videojuegos. Rápido al correr, fácil de leer.**

[English](README.md) · Español

</div>

```vampire
---
import window, geometry
---

molly {
    var w = try window.open("Hola", 640, 360)
    var lugar = geometry.vec2(320, 180)
    while w.next_frame() {
        if w.is_down("left") { lugar.x -= 200 * w.dt }
        if w.is_down("right") { lugar.x += 200 * w.dt }
        w.clear(window.rgb(28, 20, 32))
        w.circle(lugar, 20, window.rgb(200, 40, 66))
    }
}
```

Ese es un programa completo: abre una ventana y mueve una pelota con las flechas. Todo programa empieza en `molly`.

## Por qué Vampire

- **Trae todo para hacer juegos.** Ventanas, imágenes, sonido, mandos, 2D y 3D, física, menús, partidas guardadas, juego en línea y [202 bibliotecas](docs/es/bibliotecas.md) con nombres que dicen lo que hacen. No hay que salir a buscar nada más.
- **Los cambios se ven al instante.** Con `vampire live` guardas el archivo y el juego abierto sigue donde estaba, con el código nuevo.
- **Un juego, todos los sistemas.** `vampire export` lo crea para Windows, Linux, macOS, navegadores, Android y iPhone.
- **Es rápido.** Se convierte en código nativo, sin intérprete y sin un recolector de basura que frene el juego. Un programa simple pesa unos 20 KB.
- **Encuentra los errores antes de ejecutar.** No hay valores nulos, un error no se puede ignorar, y un archivo chico se revisa en menos de una décima de milisegundo.
- **Se ve qué puede hacer un programa.** Si no dice `use files` en su cabecera, no puede tocar archivos.

![Un bosque con pasto, una casa de piedra, una bandera al viento y una esfera que refleja todo](docs/img/bosque.png)

_[`examples/bosque.vamp`](examples/bosque.vamp): decenas de miles de pastos que mueve el viento, en unas 100 líneas._

| | |
|---|---|
| ![Un laberinto isométrico con monedas](docs/img/isometrico.png) | ![Un pueblo con habitantes que conversan](docs/img/aldea.png) |
| [`isometrico.vamp`](examples/isometrico.vamp) | [`aldea.vamp`](examples/aldea.vamp): cada habitante tiene su personalidad y se acuerda de ti |

## Instalar

**Linux y macOS**

```bash
curl -fsSL https://raw.githubusercontent.com/sisinoirtech/vampire/main/install.sh | sh
```

**Windows**, en PowerShell

```powershell
irm https://raw.githubusercontent.com/sisinoirtech/vampire/main/install.ps1 | iex
```

El instalador trae todo lo necesario para ejecutar y repartir juegos. No hace falta Rust, ni un compilador de C, ni nada más. Para quitarlo, borra la carpeta `~/.vampire` (en Windows, `%LOCALAPPDATA%\vampire`).

## Tu primer programa

```bash
vampire new juego
```

```bash
cd juego
```

```bash
vampire run
```

Abre `main.vamp` con cualquier editor y cámbialo. Para [Visual Studio Code hay una extensión](docs/es/herramientas.md#visual-studio-code), con sugerencias, errores mientras escribes y depurador.

## Aprender

| | |
|---|---|
| [El lenguaje](docs/es/lenguaje.md) | Todo lo que tiene, con un ejemplo de cada cosa |
| [Hacer juegos](docs/es/juegos.md) | De una ventana vacía a una escena en 3D |
| [Repartir tu juego](docs/es/publicar.md) | Windows, Linux, macOS, navegadores, Android y iPhone |
| [Bibliotecas](docs/es/bibliotecas.md) | Las 202 que vienen incluidas |
| [Herramientas](docs/es/herramientas.md) | Comandos, editor, depurador y bibliotecas de otras personas |
| [Ejemplos](examples) | Programas completos |

## Errores que ayudan

```text
error: `luna` no puede cambiar
  --> main.vamp:12:5
   |
12 |     luna.herir(30)
   |     ^^^^
   = ayuda: créalo con `var luna` en vez de `let luna`
```

## Velocidad

Medido en una máquina virtual con Linux y 4 núcleos (x86-64, gcc 13). Son medianas; en tu equipo serán distintas.

| Revisar el código | Tiempo |
|---|---|
| 12 líneas | 0,09 ms |
| 103 líneas | 0,28 ms |
| 1.000 líneas | 0,8 ms |
| 100.000 líneas | 78 ms |

| `vampire run`, con un programa chico | Tiempo |
|---|---|
| Después de cambiar algo | 55 ms |
| Si no cambió nada | 7 ms |

## Estado del proyecto

Vampire es joven: esta es la versión 0.11, y la sintaxis todavía puede cambiar. Cada cambio se prueba en Windows, Linux y macOS, y también en un Android simulado, un iPhone simulado y un navegador.

Si encuentras algo mal, [abre un issue](https://github.com/sisinoirtech/vampire/issues). Para trabajar en Vampire mismo, lee [CONTRIBUTING.es.md](CONTRIBUTING.es.md).

Licencia [MIT](LICENSE). El código de otras personas que usa Vampire está en [THIRD_PARTY.md](THIRD_PARTY.md).
