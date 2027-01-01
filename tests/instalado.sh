#!/bin/sh
# Lo que hace cualquiera después de instalar: crear un proyecto, ejecutarlo, abrir una
# ventana y preparar el juego para repartirlo.
set -eu
work=$(mktemp -d)
cd "$work"
vampire --version
vampire new juego
cd juego
vampire test
cat > hola.vamp <<'FIN'
molly { print("Hola, Vampire") }
FIN
vampire run hola.vamp < /dev/null
cat > ventana.vamp <<'FIN'
---
import window
---
molly {
    var w = try window.open("Prueba", 200, 100)
    w.next_frame()
    w.clear(window.rgb(10, 20, 30))
    print(w.pixel(5, 5))
}
FIN
said=$(SDL_VIDEO_DRIVER=dummy SDL_RENDER_DRIVER=software vampire run ventana.vamp | tr -d '\r')
echo "$said"
[ "$said" = "Color(r: 10, g: 20, b: 30, a: 255)" ]
cp ventana.vamp main.vamp
# Los sistemas más comunes salen sin instalar nada más; para el resto, un compilador de C.
vampire export --target windows-x64,linux-x64,linux-arm64,macos-arm64
vampire setup
vampire export --target macos-x64
ls export
