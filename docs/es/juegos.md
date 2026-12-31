# Hacer juegos

[English](../en/games.md) · [Volver al comienzo](../../README.es.md)

De una ventana vacía a una escena en 3D, paso a paso. Cada ejemplo es un programa completo.

[Una ventana](#una-ventana) · [Imágenes y animación](#imágenes-y-animación) · [Controles](#controles) · [Sonido](#sonido) · [Física](#física) · [Un juego de plataformas](#un-juego-de-plataformas) · [Cámara y mapas](#cámara-y-mapas) · [Efectos](#efectos) · [Menús](#menús) · [Guardar](#guardar) · [3D](#3d) · [Personajes con personalidad](#personajes-con-personalidad) · [En línea](#en-línea) · [Cambiar el juego mientras corre](#cambiar-el-juego-mientras-corre)

## Una ventana

```vampire
---
import window, geometry
---

molly {
    var w = try window.open("Mi juego", 640, 360)
    var lugar = geometry.vec2(320, 180)
    while w.next_frame() {
        var rumbo = geometry.vec2(0, 0)
        if w.is_down("left") { rumbo.x -= 1 }
        if w.is_down("right") { rumbo.x += 1 }
        if w.is_down("up") { rumbo.y -= 1 }
        if w.is_down("down") { rumbo.y += 1 }
        lugar += rumbo * 200 * w.dt

        w.clear(window.rgb(28, 20, 32))
        w.circle(lugar, 20, window.rgb(200, 40, 66))
        w.text(10, 10, "Usa las flechas", 16, window.WHITE)
    }
}
```

- `next_frame` muestra lo que dibujaste, lee el teclado y el ratón, y entrega `false` cuando se cierra la ventana.
- `w.dt` son los segundos que pasaron desde el cuadro anterior. Al multiplicar por él, el juego va a la misma velocidad en cualquier equipo.
- La ventana puede cambiar de tamaño, o cubrir toda la pantalla de un teléfono: tu dibujo conserva sus proporciones.

| | |
|---|---|
| Dibujar | `.clear(color)` `.rect(x, y, ancho, alto, color)` `.line(a, b, color)` `.circle(centro, radio, color)` `.polygon(puntos, color)` `.text(x, y, texto, tamaño, color)` |
| Más figuras | `.polyline` `.outline` `.ring` `.arc` `.gradient` `.nine_patch` `.mesh`, y `.clip(rect)` para dibujar solo adentro |
| Teclado | `.is_down(tecla)` `.was_pressed(tecla)`, con nombres como `"left"`, `"space"`, `"enter"` o `"a"` |
| Ratón | `.mouse()` `.mouse_down("left")` `.mouse_pressed("left")` |
| Dedos | `.touches()` |
| Escribir | `.type_text(true)`, y después `.typed()` |
| La ventana | `.fullscreen(true)` `.set_title(t)` `.set_size(ancho, alto)` `.capture_mouse(true)` `.is_focused()` |
| Colores | `window.rgb(r, g, b)`, `.shade(k)` para aclarar u oscurecer, `.fade(a)` para transparentar |

## Imágenes y animación

```vampire
---
use files
import window, geometry, image, sprite
---

molly {
    var w = try window.open("Luna", 640, 360)
    let fondo = try image.load("dibujos/fondo.png")
    let luna = sprite.Sheet(image: try image.load("dibujos/luna.png"), columns: 4, rows: 2)
    var caminar = sprite.Animation(frames: [0, 1, 2, 3], speed: 9)

    while w.next_frame() {
        caminar.update(w.dt)
        w.image(fondo, geometry.vec2(0, 0))
        luna.draw(w, caminar.frame(), geometry.vec2(320, 300))
    }
}
```

`image.load` abre PNG, JPG, WebP, BMP, TGA y GIF. Una ruta como `"dibujos/luna.png"` parte de la carpeta de tu programa, tanto mientras lo desarrollas como cuando lo repartes.

`window.Look` dice cómo se dibuja una imagen: `scale`, `flip`, `angle`, `color` y `pivot`. Otras bibliotecas que ayudan aquí: `atlas` para láminas y archivos de Aseprite, `svg`, `font` para cualquier tipografía TTF u OTF, `skeleton2d` y `spine` para personajes con huesos, y `tween` para transiciones suaves.

## Controles

Ponle nombre a cada acción y di qué la activa. Así el juego funciona con teclado, ratón y mandos sin cambiar nada más.

```vampire
---
import window, geometry, input
---

molly {
    var w = try window.open("Controles", 640, 360)
    var c = input.Controls()
    c.bind("izquierda", ["a", "left", "pad:left", "stick:left"])
    c.bind("derecha", ["d", "right", "pad:right", "stick:right"])
    c.bind("arriba", ["w", "up", "pad:up", "stick:up"])
    c.bind("abajo", ["s", "down", "pad:down", "stick:down"])
    c.bind("saltar", ["space", "pad:a"])

    var lugar = geometry.vec2(320, 180)
    while w.next_frame() {
        lugar += c.direction(w, "izquierda", "derecha", "arriba", "abajo") * 200 * w.dt
        if c.pressed(w, "saltar") { c.rumble(w, 0.5, 0.2) }
        w.clear(window.BLACK)
        w.circle(lugar, 16, window.WHITE)
    }
}
```

Con `c.rebind(...)` cada persona elige sus teclas, y `c.to_json()` las guarda. Para teléfonos, `touch_controls` dibuja palancas y botones en la pantalla.

## Sonido

```vampire
---
use files
import audio
---

molly {
    let moneda = try audio.load("sonidos/moneda.wav")
    let tema = (try audio.load("sonidos/tema.ogg")).loop(0.5)
    moneda.play()
    moneda.play_with(audio.Playback(volume: 0.8, pitch: 1.2, pan: -0.5))   // más a la izquierda
    audio.bus(audio.MUSIC).reverb(0.8, 0.4)                                // como en una catedral
    tema.fade_out(2)
}
```

Abre WAV, OGG, MP3 y FLAC. Los sonidos pasan por canales, `EFFECTS`, `MUSIC` y `VOICES`, y cada uno puede tener su volumen, eco, sala y filtros. `audio.synth(...)` inventa sonidos sin ningún archivo. Además: `music` para capas que entran y salen, `sequencer` para notas y MIDI, y `voice_chat` para que los jugadores conversen.

## Física

```vampire
---
import window, geometry, physics2d
---

molly {
    var w = try window.open("Cajas", 640, 360)
    var mundo = physics2d.World(gravity: geometry.vec2(0, 900))
    mundo.add(physics2d.wall(geometry.vec2(320, 340), 640, 40))
    for i in 0..8 {
        mundo.add(physics2d.Body(position: geometry.vec2(300 + float(i) * 6, 40 - float(i) * 50), shape: physics2d.box(40, 40)))
    }

    while w.next_frame() {
        mundo.step(w.dt)
        w.clear(window.rgb(20, 20, 30))
        w.rect(0, 320, 640, 40, window.rgb(80, 80, 90))
        for b in mundo.bodies.skip(1) {
            let esquinas = [(-20, -20), (20, -20), (20, 20), (-20, 20)]
            w.polygon(esquinas.map((e) => b.to_world(geometry.vec2(float(e.0), float(e.1)))), window.rgb(200, 90, 60))
        }
    }
}
```

Hay círculos, cajas, cápsulas y cualquier polígono, uniones, sensores, capas, rayos y zonas de viento o de agua. `physics3d` hace lo mismo en 3D y agrega autos, muñecos y personajes que caminan. El resultado es idéntico en todos los sistemas, que es lo que necesitan los juegos en línea.

## Un juego de plataformas

`platformer` trae lo que hace que un salto se sienta bien: más altura si mantienes el botón, algo de perdón en los bordes, doble salto, muros y embestidas.

```vampire
---
import window, geometry, physics2d, platformer
---

molly {
    var w = try window.open("Salta", 640, 360)
    var mundo = physics2d.World(gravity: geometry.vec2(0, 0))
    let yo = mundo.add(physics2d.Body(position: geometry.vec2(100, 200), shape: physics2d.box(20, 32), fixed_rotation: true))
    mundo.add(physics2d.wall(geometry.vec2(320, 340), 640, 40))
    mundo.add(physics2d.wall(geometry.vec2(400, 250), 120, 16))
    var heroe = platformer.Hero(extra_jumps: 1)

    while w.next_frame() {
        let lado = (if w.is_down("right") { 1.0 } else { 0.0 }) - (if w.is_down("left") { 1.0 } else { 0.0 })
        (mundo, heroe) = platformer.step(mundo, yo, heroe, platformer.Buttons(move: lado, jump: w.is_down("space")), w.dt)

        w.clear(window.rgb(24, 24, 36))
        w.rect(0, 320, 640, 40, window.rgb(80, 80, 90))
        w.rect(340, 242, 120, 16, window.rgb(80, 80, 90))
        let p = mundo.bodies[yo].position
        w.rect(p.x - 10, p.y - 16, 20, 32, window.rgb(200, 40, 66))
    }
}
```

Más piezas listas: `topdown`, `first_person`, `health`, `combat`, `inventory`, `quest`, `dialogue`, `cards`, `turns`, `racing`, `rhythm`. [Están todas aquí](bibliotecas.md#piezas-de-juego).

## Cámara y mapas

```vampire
---
use files
import window, camera, tilemap, geometry
---

molly {
    var w = try window.open("Aldea", 640, 360)
    let mapa = try tilemap.load("mapas/aldea.tmj")
    var cam = camera.Camera(view: geometry.vec2(640, 360))
    var lugar = geometry.vec2(200, 200)

    while w.next_frame() {
        if w.is_down("right") { lugar.x += 120 * w.dt }
        if w.is_down("left") { lugar.x -= 120 * w.dt }
        cam.follow(lugar, 5, w.dt)
        w.clear(window.BLACK)
        mapa.draw(w, cam)
        w.circle(cam.to_screen(lugar), 8, window.WHITE)
    }
}
```

`tilemap` abre mapas hechos con [Tiled](https://www.mapeditor.org) y [LDtk](https://ldtk.io). Para crear mundos con código están `worldgen`, `noise`, `grid`, `hexgrid` y `autotile`.

### Una cámara que sabe filmar

Seguir al personaje es fácil; que se vea bien es otra cosa. `camera.Operator` se adelanta hacia donde corres, no sube con cada saltito, mira hacia abajo cuando caes y se aleja cuando todo va rápido.

```vampire
---
import window, camera, geometry, physics2d, platformer
---

molly {
    var w = try window.open("Persecución", 960, 540)
    var mundo = physics2d.World(gravity: geometry.Vec2())
    mundo.add(physics2d.wall(geometry.vec2(3000, 400), 6000, 80))
    let yo = mundo.add(physics2d.Body(position: geometry.vec2(100, 300), shape: physics2d.box(20, 40), mass: 0))
    var heroe = platformer.Hero(speed: 400)

    var vista = camera.Camera(view: geometry.vec2(960, 540))
    var filma = camera.Operator(zoom: 1.4, fast_zoom: 1.1)

    while w.next_frame() {
        let b = platformer.Buttons(move: if w.is_down("right") { 1 } else { 0 }, jump: w.is_down("space"))
        (mundo, heroe) = platformer.step(mundo, yo, heroe, b, w.dt)
        let lugar = mundo.bodies[yo].position
        vista = filma.follow(vista, lugar, heroe.velocity, heroe.on_floor, w.dt)
        w.clear(window.rgb(20, 18, 40))
        for i in 0..60 { w.circle(vista.to_screen(geometry.vec2(float(i) * 100, 340)), 6, window.WHITE) }
        w.circle(vista.to_screen(lugar), 20 * vista.zoom, window.rgb(214, 19, 44))
    }
}
```

### Capas y pelo que se mueven solos

`cloth2d` toma un dibujo, lo recorta y lo cuelga de tu personaje. Ondea al correr, se levanta al caer y se queda quieto cuando paras. No dibujas ni un cuadro de más.

```vampire
---
use files
import window, cloth2d, geometry, image
---

molly {
    var w = try window.open("Capa", 960, 540)
    let dibujo = try image.read("capa.png")
    let capa = try dibujo.to_image()
    var tela = cloth2d.cut(dibujo, 6, 10, geometry.vec2(70, 5))

    while w.next_frame() {
        tela.update(cloth2d.Hanger(at: w.mouse()), w.dt)
        w.clear(window.rgb(20, 18, 40))
        tela.draw(w, capa)
    }
}
```

Con `memory` alto vuelve a su forma y sirve para el pelo; con `wind` sopla el viento. Míralas juntas en [Molly](../../examples/molly), un juego completo.

## Efectos

```vampire
---
import window, geometry, particles, lighting2d
---

molly {
    var w = try window.open("Noche", 640, 360)
    var fuego = particles.fire()
    fuego.at = geometry.vec2(320, 300)
    var noche = lighting2d.Lighting(ambient: window.rgb(30, 30, 60))
    noche.add(lighting2d.Light(at: geometry.vec2(320, 290), radius: 200, color: window.rgb(255, 170, 90)))

    while w.next_frame() {
        fuego.update(w.dt)
        w.clear(window.rgb(70, 90, 70))
        fuego.draw(w)
        try noche.draw(w)
    }
}
```

`shader` pone efectos sobre toda la imagen, como brillo, desenfoque o una pantalla vieja, o usa tu propio código GLSL. `effects2d` tiene rayos, láseres y cambios de escena.

## Menús

```vampire
---
import window, geometry, ui
---

molly {
    var w = try window.open("Menú", 640, 360)
    var menu = ui.Ui()
    var volumen = 0.8
    var musica = true

    while w.next_frame() {
        w.clear(window.rgb(20, 16, 26))
        menu.begin(w)
        menu.panel(geometry.Rect(x: 220, y: 60, width: 200, height: 240), "Pausa")
        volumen = menu.slider("Volumen", volumen, 0, 1)
        musica = menu.toggle("Música", musica)
        if menu.button("Salir") { break }
    }
}
```

Los menús funcionan con ratón, dedos, teclado y mando. También hay campos de texto, tablas, árboles, pestañas, diálogos, selectores de color y temas. `hud` trae barras de vida, minimapas y números de daño.

## Guardar

`savegame` guarda cualquier valor tuyo, en la carpeta que corresponde a cada sistema.

```vampire
---
use files
import savegame
---

struct Avance {
    nivel: int = 1
    monedas: int = 0
    cosas: list[text] = []
}

molly {
    let partidas = savegame.new("Mi juego")
    var a: Avance = partidas.load_value("ranura 1") ?? Avance()
    a.monedas += 10
    a.cosas.push("llave")
    try partidas.save_value("ranura 1", a)
    print(a)
}
```

Si otra versión de tu juego agrega campos, las partidas viejas igual abren. `settings` hace lo mismo con lo que cada persona prefiere, y `savegame.AutoSave` guarda cada cierto tiempo.

## 3D

`render3d` pinta una escena con luces, sombras y niebla en una imagen. Encima puedes dibujar letras, menús y cualquier cosa en 2D.

```vampire
---
import geometry, mesh, physics3d, render3d, sky, window
---

molly {
    var w = try render3d.open("Cajas", 960, 540)
    let vista = try render3d.view(960, 540)
    let caja = try render3d.upload(mesh.box(geometry.vec3(1, 1, 1)))
    let piso = try render3d.upload(mesh.plane(30, 30, 1))

    var mundo = physics3d.World()
    mundo.add(physics3d.wall(geometry.vec3(0, -0.5, 0), geometry.vec3(30, 1, 30)))
    for i in 0..5 {
        mundo.add(physics3d.Body(position: geometry.vec3(float(i) * 0.3, 1.0 + float(i) * 1.5, 0), shape: physics3d.box(1, 1, 1)))
    }

    while w.next_frame() {
        mundo.step(w.dt)
        let ojo = render3d.Camera(at: geometry.vec3(4, 4, 9), target: geometry.vec3(0, 1, 0))
        var cuadro = render3d.Frame(camera: ojo, world: sky.at_hour(17))
        cuadro.draw(piso, geometry.Transform3D(), render3d.Material(color: window.rgb(90, 120, 80)))
        for b in mundo.bodies.skip(1) {
            cuadro.draw(caja, b.transform(), render3d.Material(color: window.rgb(180, 60, 70), roughness: 0.4))
        }
        vista.show(w, cuadro)
        w.text(20, 20, "Cinco cajas", 18, window.WHITE)
    }
}
```

Las medidas son en metros, `y` crece hacia arriba, y lo que está adelante tiene `z` negativo.

| | |
|---|---|
| Modelos | `model3d.load("zorro.glb")` abre glTF, con su esqueleto y sus animaciones; también OBJ, y FBX con `fbx` |
| Materiales | Color, aspereza, metal, vidrio, relieve, texturas, brillo, y tu propio código GLSL con `render3d.look` |
| Luces | Sol, lámparas, focos, paneles, reflejos, y luz calculada de antemano |
| Mundo | `terrain` `sky` `water` `foliage` `voxel` `particles3d`, y `softbody` para telas y cuerdas |
| Aspecto de cine | `post`: brillo, enfoque, reflejos, rayos de luz, color, bordes suaves |
| Cámara | `camera3d`: seguir, orbitar y filmar |

El 3D usa OpenGL 2.1, u OpenGL ES 3 en teléfonos y navegadores.

![Una cripta en 3D con antorchas, columnas y almas que brillan](../img/cripta3d.png)

_[`examples/cripta3d.vamp`](../../examples/cripta3d.vamp): un juego chico en 3D con física, luces y sombras, en unas 200 líneas._

## Personajes con personalidad

Con `npc`, cada personaje tiene carácter, emociones, necesidades, opiniones y memoria. El mismo golpe enoja a un valiente y espanta a un cobarde.

```vampire
---
import npc
---

molly {
    var ana = npc.create("Ana", npc.Archetype.Guardian, true)
    ana.live(npc.Event.Gift(60), "Luna")        // Luna le hizo un regalo
    ana.live(npc.Event.Insult, "Bruno")
    print("{ana.mood()} {ana.relation("Luna")} {ana.relation("Bruno")}")
    print(ana.say("greeting", "Luna"))
    print(ana.decide("Bruno", ""))              // qué quiere hacer ahora
    ana.pass(48)                                // pasan dos días
    print(ana.say("memory", "Bruno"))
}
```

| | |
|---|---|
| Moldes | `Archetype`: `Guardian` `Merchant` `Sage` `Joker` `Hermit` `Hero` `Villain` `Thief` `Child` `Gossip` `Coward` |
| Carácter | `Traits`: `courage` `kindness` `curiosity` `calm` `warmth` `honesty` `greed` `humor`, de 0 a 1 |
| Lo que le pasa | `Event`: `Greeting` `Gift` `Praise` `Joke` `Help` `Insult` `Threat` `Attack` `Theft` `Betrayal` `GoodNews` `BadNews` `Danger` y `Custom` |
| Hablar | `.say(tema, quién)`: `greeting` `farewell` `help` `trade` `threat` `thanks` `joke` `memory` `dream` `fear` `secret`. Con `phrases` le das frases tuyas |

Para moverse y decidir en el mundo están `behavior`, `behavior_tree`, `crowd`, `tactics`, `schedule`, y `navigation` para encontrar el camino.

![Un pueblo con habitantes que conversan; una ficha muestra el carácter y el humor de una sepulturera](../img/aldea.png)

_[`examples/aldea.vamp`](../../examples/aldea.vamp): cada habitante tiene su personalidad y se acuerda de lo que le haces._

## En línea

Un programa espera jugadores y los demás se conectan a él.

```vampire
---
use net, time
import network
---

molly {
    var servidor = try network.serve_local(0)
    var cliente = try network.connect("127.0.0.1", servidor.port())
    cliente.send("hola")
    let hasta = time.now() + 2
    while time.now() < hasta {
        for e in servidor.poll() {
            match e {
                Message(quien, dice): servidor.send(quien, "dijiste {dice}")
                else: { }
            }
        }
        for m in cliente.poll() {
            print(m)
            return
        }
        time.wait(0.01)
    }
}
```

Sobre esto hay bibliotecas para todo lo que pide un juego en línea: `serve_secure` para cifrarlo, `state_sync` para copiar el estado de la partida, `replication` para que se vea suave, `rollback` para juegos de pelea, `lag_compensation`, `lobby`, `voice_chat`, y `online` para tu propio servidor con cuentas, récords y chat. En un navegador se usa `websocket`.

## Cambiar el juego mientras corre

```bash
vampire live
```

Cada vez que guardas el archivo, el juego abierto toma el código nuevo y sigue donde estaba, con los mismos enemigos, los mismos puntos y el mismo nivel.

```text
Cambio aplicado en 42 ms: Jugador.saltar
```

Si el código nuevo tiene un error, te lo muestra y sigue la versión anterior. El juego se abre de nuevo solo cuando el cambio toca `molly`, los campos de un struct o código en C. Por eso conviene que el ciclo principal sea corto y llame a otras funciones.

Lo que sigue: [repartir tu juego](publicar.md).
