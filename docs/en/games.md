# Making games

[Español](../es/juegos.md) · [Back to the start](../../README.md)

From an empty window to a 3D scene, step by step. Every example is a complete program.

[A window](#a-window) · [Images and animation](#images-and-animation) · [Controls](#controls) · [Sound](#sound) · [Physics](#physics) · [A platform game](#a-platform-game) · [Camera and maps](#camera-and-maps) · [Effects](#effects) · [Menus](#menus) · [Saving](#saving) · [3D](#3d) · [Characters with personality](#characters-with-personality) · [Online](#online) · [Changing the game while it runs](#changing-the-game-while-it-runs)

## A window

```vampire
---
import window, geometry
---

molly {
    var w = try window.open("My game", 640, 360)
    var at = geometry.vec2(320, 180)
    while w.next_frame() {
        var way = geometry.vec2(0, 0)
        if w.is_down("left") { way.x -= 1 }
        if w.is_down("right") { way.x += 1 }
        if w.is_down("up") { way.y -= 1 }
        if w.is_down("down") { way.y += 1 }
        at += way * 200 * w.dt

        w.clear(window.rgb(28, 20, 32))
        w.circle(at, 20, window.rgb(200, 40, 66))
        w.text(10, 10, "Use the arrows", 16, window.WHITE)
    }
}
```

- `next_frame` shows what you drew, reads the keyboard and the mouse, and gives `false` when the window is closed.
- `w.dt` is how many seconds have passed since the last frame. Multiplying by it makes the game run at the same speed on every computer.
- The window can change its size, or cover a phone's whole screen: your drawing keeps its proportions.

| | |
|---|---|
| Draw | `.clear(color)` `.rect(x, y, width, height, color)` `.line(a, b, color)` `.circle(center, radius, color)` `.polygon(points, color)` `.text(x, y, content, size, color)` |
| More shapes | `.polyline` `.outline` `.ring` `.arc` `.gradient` `.nine_patch` `.mesh`, and `.clip(rect)` to draw only inside |
| Keyboard | `.is_down(key)` `.was_pressed(key)`, with names like `"left"`, `"space"`, `"enter"` or `"a"` |
| Mouse | `.mouse()` `.mouse_down("left")` `.mouse_pressed("left")` |
| Touch | `.touches()` |
| Writing | `.type_text(true)`, and then `.typed()` |
| The window | `.fullscreen(true)` `.set_title(t)` `.set_size(w, h)` `.capture_mouse(true)` `.is_focused()` |
| Colors | `window.rgb(r, g, b)`, `.shade(k)` for lighter or darker, `.fade(a)` for transparent |

## Images and animation

```vampire
---
use files
import window, geometry, image, sprite
---

molly {
    var w = try window.open("Luna", 640, 360)
    let back = try image.load("art/background.png")
    let luna = sprite.Sheet(image: try image.load("art/luna.png"), columns: 4, rows: 2)
    var walk = sprite.Animation(frames: [0, 1, 2, 3], speed: 9)

    while w.next_frame() {
        walk.update(w.dt)
        w.image(back, geometry.vec2(0, 0))
        luna.draw(w, walk.frame(), geometry.vec2(320, 300))
    }
}
```

`image.load` opens PNG, JPG, WebP, BMP, TGA and GIF. A path like `"art/luna.png"` starts at the folder of your program, both while you develop it and once you share it.

`window.Look` says how to draw an image: `scale`, `flip`, `angle`, `color` and `pivot`. Other libraries that help here: `atlas` for sheets and Aseprite files, `svg`, `font` for any TTF or OTF typeface, `skeleton2d` and `spine` for characters with bones, and `tween` for smooth transitions.

## Controls

Give each action a name and the inputs that trigger it. The game then works with keyboard, mouse and gamepads without changing anything else.

```vampire
---
import window, geometry, input
---

molly {
    var w = try window.open("Controls", 640, 360)
    var c = input.Controls()
    c.bind("left", ["a", "left", "pad:left"])
    c.bind("right", ["d", "right", "pad:right"])
    c.bind("up", ["w", "up", "pad:up"])
    c.bind("down", ["s", "down", "pad:down"])
    c.bind("jump", ["space", "pad:a"])

    var at = geometry.vec2(320, 180)
    while w.next_frame() {
        at += c.direction(w, "left", "right", "up", "down") * 200 * w.dt
        if c.pressed(w, "jump") { c.rumble(w, 0.5, 0.2) }
        w.clear(window.BLACK)
        w.circle(at, 16, window.WHITE)
    }
}
```

`c.rebind(...)` lets the player choose their own keys, and `c.to_json()` saves them. For phones, `touch_controls` draws sticks and buttons on the screen.

## Sound

```vampire
---
use files
import audio
---

molly {
    let coin = try audio.load("sounds/coin.wav")
    let theme = (try audio.load("sounds/theme.ogg")).loop(0.5)
    coin.play()
    coin.play_with(audio.Playback(volume: 0.8, pitch: 1.2, pan: -0.5))   // more to the left
    audio.bus(audio.MUSIC).reverb(0.8, 0.4)                              // like in a cathedral
    theme.fade_out(2)
}
```

It opens WAV, OGG, MP3 and FLAC. Sounds go through channels, `EFFECTS`, `MUSIC` and `VOICES`, and each one can have its own volume, echo, reverb and filters. `audio.synth(...)` invents sounds without any file. Also: `music` for layers that come and go, `sequencer` for notes and MIDI, `voice_chat` so players can talk.

## Physics

```vampire
---
import window, geometry, physics2d
---

molly {
    var w = try window.open("Boxes", 640, 360)
    var world = physics2d.World(gravity: geometry.vec2(0, 900))
    world.add(physics2d.wall(geometry.vec2(320, 340), 640, 40))
    for i in 0..8 {
        world.add(physics2d.Body(position: geometry.vec2(300 + float(i) * 6, 40 - float(i) * 50), shape: physics2d.box(40, 40)))
    }

    while w.next_frame() {
        world.step(w.dt)
        w.clear(window.rgb(20, 20, 30))
        w.rect(0, 320, 640, 40, window.rgb(80, 80, 90))
        for b in world.bodies.skip(1) {
            let corners = [(-20, -20), (20, -20), (20, 20), (-20, 20)]
            w.polygon(corners.map((c) => b.to_world(geometry.vec2(float(c.0), float(c.1)))), window.rgb(200, 90, 60))
        }
    }
}
```

There are circles, boxes, capsules and any polygon, joints, sensors, layers, rays and zones of wind or water. `physics3d` does the same in 3D and adds cars, ragdolls and moving characters. The result is identical on every system, which is what online games need.

## A platform game

`platformer` has what makes a jump feel good: more height if you hold the button, a little forgiveness at the edges, double jump, walls and dashes.

```vampire
---
import window, geometry, physics2d, platformer
---

molly {
    var w = try window.open("Jump", 640, 360)
    var world = physics2d.World(gravity: geometry.vec2(0, 0))
    let me = world.add(physics2d.Body(position: geometry.vec2(100, 200), shape: physics2d.box(20, 32), fixed_rotation: true))
    world.add(physics2d.wall(geometry.vec2(320, 340), 640, 40))
    world.add(physics2d.wall(geometry.vec2(400, 250), 120, 16))
    var hero = platformer.Hero(extra_jumps: 1)

    while w.next_frame() {
        let side = (if w.is_down("right") { 1.0 } else { 0.0 }) - (if w.is_down("left") { 1.0 } else { 0.0 })
        (world, hero) = platformer.step(world, me, hero, platformer.Buttons(move: side, jump: w.is_down("space")), w.dt)

        w.clear(window.rgb(24, 24, 36))
        w.rect(0, 320, 640, 40, window.rgb(80, 80, 90))
        w.rect(340, 242, 120, 16, window.rgb(80, 80, 90))
        let at = world.bodies[me].position
        w.rect(at.x - 10, at.y - 16, 20, 32, window.rgb(200, 40, 66))
    }
}
```

More ready-made pieces: `topdown`, `first_person`, `health`, `combat`, `inventory`, `quest`, `dialogue`, `cards`, `turns`, `racing`, `rhythm`. [See them all](libraries.md#game-pieces).

## Camera and maps

```vampire
---
use files
import window, camera, tilemap, geometry
---

molly {
    var w = try window.open("Village", 640, 360)
    let map = try tilemap.load("maps/village.tmj")
    var cam = camera.Camera(view: geometry.vec2(640, 360))
    var at = geometry.vec2(200, 200)

    while w.next_frame() {
        if w.is_down("right") { at.x += 120 * w.dt }
        if w.is_down("left") { at.x -= 120 * w.dt }
        cam.follow(at, 5, w.dt)
        w.clear(window.BLACK)
        map.draw(w, cam)
        w.circle(cam.to_screen(at), 8, window.WHITE)
    }
}
```

`tilemap` opens maps made with [Tiled](https://www.mapeditor.org) and [LDtk](https://ldtk.io). To create worlds with code there are `worldgen`, `noise`, `grid`, `hexgrid` and `autotile`.

### A camera that knows how to film

Following the character is easy; making it look good is another story. `camera.Operator` looks ahead to where you run, does not bounce with every little jump, looks down when you fall and pulls back when everything speeds up.

```vampire
---
import window, camera, geometry, physics2d, platformer
---

molly {
    var w = try window.open("Chase", 960, 540)
    var world = physics2d.World(gravity: geometry.Vec2())
    world.add(physics2d.wall(geometry.vec2(3000, 400), 6000, 80))
    let me = world.add(physics2d.Body(position: geometry.vec2(100, 300), shape: physics2d.box(20, 40), mass: 0))
    var hero = platformer.Hero(speed: 400)

    var view = camera.Camera(view: geometry.vec2(960, 540))
    var film = camera.Operator(zoom: 1.4, fast_zoom: 1.1)

    while w.next_frame() {
        let b = platformer.Buttons(move: if w.is_down("right") { 1 } else { 0 }, jump: w.is_down("space"))
        (world, hero) = platformer.step(world, me, hero, b, w.dt)
        let place = world.bodies[me].position
        view = film.follow(view, place, hero.velocity, hero.on_floor, w.dt)
        w.clear(window.rgb(20, 18, 40))
        for i in 0..60 { w.circle(view.to_screen(geometry.vec2(float(i) * 100, 340)), 6, window.WHITE) }
        w.circle(view.to_screen(place), 20 * view.zoom, window.rgb(214, 19, 44))
    }
}
```

### Capes and hair that move on their own

`cloth2d` takes a drawing, cuts it out and hangs it from your character. It waves when you run, lifts when you fall and settles when you stop. You do not draw a single extra frame.

```vampire
---
use files
import window, cloth2d, geometry, image
---

molly {
    var w = try window.open("Cape", 960, 540)
    let drawing = try image.read("cape.png")
    let cape = try drawing.to_image()
    var cloth = cloth2d.cut(drawing, 6, 10, geometry.vec2(70, 5))

    while w.next_frame() {
        cloth.update(cloth2d.Hanger(at: w.mouse()), w.dt)
        w.clear(window.rgb(20, 18, 40))
        cloth.draw(w, cape)
    }
}
```

With a high `memory` it returns to its shape and works for hair; with `wind` the wind blows. See them together in [Molly](../../examples/molly), a complete game.

## Effects

```vampire
---
import window, geometry, particles, lighting2d
---

molly {
    var w = try window.open("Night", 640, 360)
    var fire = particles.fire()
    fire.at = geometry.vec2(320, 300)
    var night = lighting2d.Lighting(ambient: window.rgb(30, 30, 60))
    night.add(lighting2d.Light(at: geometry.vec2(320, 290), radius: 200, color: window.rgb(255, 170, 90)))

    while w.next_frame() {
        fire.update(w.dt)
        w.clear(window.rgb(70, 90, 70))
        fire.draw(w)
        try night.draw(w)
    }
}
```

`shader` puts effects over the whole image, such as glow, blur or an old TV screen, or runs your own GLSL code. `effects2d` has lightning, lasers and scene transitions.

## Menus

```vampire
---
import window, geometry, ui
---

molly {
    var w = try window.open("Menu", 640, 360)
    var menu = ui.Ui()
    var volume = 0.8
    var music = true

    while w.next_frame() {
        w.clear(window.rgb(20, 16, 26))
        menu.begin(w)
        menu.panel(geometry.Rect(x: 220, y: 60, width: 200, height: 240), "Pause")
        volume = menu.slider("Volume", volume, 0, 1)
        music = menu.toggle("Music", music)
        if menu.button("Quit") { break }
    }
}
```

Menus work with mouse, touch, keyboard and gamepad. There are also text fields, tables, trees, tabs, dialogs, color pickers and themes. `hud` has health bars, minimaps and damage numbers.

## Saving

`savegame` stores any value of yours, in the right folder for each system.

```vampire
---
use files
import savegame
---

struct Progress {
    level: int = 1
    coins: int = 0
    items: list[text] = []
}

molly {
    let shelf = savegame.new("My game")
    var p: Progress = shelf.load_value("slot 1") ?? Progress()
    p.coins += 10
    p.items.push("key")
    try shelf.save_value("slot 1", p)
    print(p)
}
```

If a later version of your game adds fields, old saves still open. `settings` does the same for the player's preferences, and `savegame.AutoSave` saves every so often.

## 3D

`render3d` paints a scene with lights, shadows and fog into an image. You can draw text, menus and anything in 2D on top.

```vampire
---
import geometry, mesh, physics3d, render3d, sky, window
---

molly {
    var w = try render3d.open("Boxes", 960, 540)
    let view = try render3d.view(960, 540)
    let box = try render3d.upload(mesh.box(geometry.vec3(1, 1, 1)))
    let floor = try render3d.upload(mesh.plane(30, 30, 1))

    var world = physics3d.World()
    world.add(physics3d.wall(geometry.vec3(0, -0.5, 0), geometry.vec3(30, 1, 30)))
    for i in 0..5 {
        world.add(physics3d.Body(position: geometry.vec3(float(i) * 0.3, 1.0 + float(i) * 1.5, 0), shape: physics3d.box(1, 1, 1)))
    }

    while w.next_frame() {
        world.step(w.dt)
        let eye = render3d.Camera(at: geometry.vec3(4, 4, 9), target: geometry.vec3(0, 1, 0))
        var frame = render3d.Frame(camera: eye, world: sky.at_hour(17))
        frame.draw(floor, geometry.Transform3D(), render3d.Material(color: window.rgb(90, 120, 80)))
        for b in world.bodies.skip(1) {
            frame.draw(box, b.transform(), render3d.Material(color: window.rgb(180, 60, 70), roughness: 0.4))
        }
        view.show(w, frame)
        w.text(20, 20, "Five boxes", 18, window.WHITE)
    }
}
```

Distances are in meters, `y` goes up, and what is in front of you has a negative `z`.

| | |
|---|---|
| Models | `model3d.load("fox.glb")` opens glTF, with its skeleton and animations; also OBJ, and FBX with `fbx` |
| Materials | Color, roughness, metal, glass, relief, textures, glow, and your own GLSL code with `render3d.look` |
| Lights | Sun, lamps, spotlights, panels, reflections, and light baked in advance |
| World | `terrain` `sky` `water` `foliage` `voxel` `particles3d` `softbody` for cloth and ropes |
| Cinema look | `post`: glow, focus, reflections, light shafts, color, smooth edges |
| Camera | `camera3d`: follow, orbit and film |

3D uses OpenGL 2.1, or OpenGL ES 3 on phones and browsers.

![A crypt in 3D with torches, columns and glowing souls](../img/cripta3d.png)

_[`examples/cripta3d.vamp`](../../examples/cripta3d.vamp): a small 3D game with physics, lights and shadows, in about 200 lines._

## Characters with personality

With `npc`, each character has a personality, emotions, needs, opinions and memory. The same blow angers a brave one and scares away a coward.

```vampire
---
import npc
---

molly {
    var ana = npc.create("Ana", npc.Archetype.Guardian, true)
    ana.live(npc.Event.Gift(60), "Luna")        // Luna gave her a present
    ana.live(npc.Event.Insult, "Bruno")
    print("{ana.mood()} {ana.relation("Luna")} {ana.relation("Bruno")}")
    print(ana.decide("Bruno", ""))              // what she wants to do now
    ana.pass(48)                                // two days go by
    print(ana.relation("Bruno"))
}
```

Their built-in phrases are in Spanish; with `phrases` you give them your own. To move and decide in the world there are `behavior`, `behavior_tree`, `crowd`, `tactics`, `schedule`, and `navigation` to find the way.

![A village with people talking; a card shows the personality and mood of a gravedigger](../img/aldea.png)

_[`examples/aldea.vamp`](../../examples/aldea.vamp): every villager has a personality and remembers what you do to them._

## Online

One program waits for players and the others connect to it.

```vampire
---
use net, time
import network
---

molly {
    var server = try network.serve_local(0)
    var client = try network.connect("127.0.0.1", server.port())
    client.send("hello")
    let limit = time.now() + 2
    while time.now() < limit {
        for e in server.poll() {
            match e {
                Message(id, content): server.send(id, "you said {content}")
                else: { }
            }
        }
        for m in client.poll() {
            print(m)
            return
        }
        time.wait(0.01)
    }
}
```

On top of this there are libraries for everything an online game needs: `serve_secure` to encrypt it, `state_sync` to copy the state of the match, `replication` for smooth movement, `rollback` for fighting games, `lag_compensation`, `lobby`, `voice_chat`, and `online` for your own server with accounts, leaderboards and chat. In a browser, use `websocket`.

## Changing the game while it runs

```bash
vampire live
```

Every time you save the file, the open game takes the new code and continues where it was, with the same enemies, the same score and the same level.

```text
Cambio aplicado en 42 ms: Jugador.saltar
```

If the new code has an error, it shows it and the previous version goes on. The game starts again only when the change touches `molly`, the fields of a struct or C code. That is why it is best to keep the main loop short and call other functions from it.

Next: [share your game](publish.md).
