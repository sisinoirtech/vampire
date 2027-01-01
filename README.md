<div align="center">

<img src="docs/logo/vampire.svg" width="96" alt="">

# Vampire

### The language for making games

Write a game the way you think about it.<br>Watch it change while you play. Ship it everywhere.

[**Install**](#install-in-a-minute) · [**Learn**](docs/en/games.md) · [**Examples**](examples) · [Español](README.es.md)

<img src="docs/img/molly.gif" alt="Molly, a vampire in a red cape, runs and flies through a night forest as the sun rises behind her" width="100%">

**Molly.** Collect a hundred drops, turn into a bat and get home before the sun comes up.<br>
A complete game in 2,300 lines of Vampire. No engine underneath. [Read the code →](examples/molly)

</div>

## Fifteen lines and it moves

```vampire
---
import window
---

molly {
    var w = try window.open("My game", 640, 360)
    var x = 320.0
    while w.next_frame() {
        if w.is_down("right") { x += 200 * w.dt }
        if w.is_down("left") { x -= 200 * w.dt }
        w.clear(window.BLACK)
        w.rect(x, 280, 40, 40, window.rgb(214, 19, 44))
    }
}
```

No project to configure, no classes to inherit, no semicolons. It reads top to bottom and does what it says.

## In 3D too

<img src="docs/img/solsticio.jpg" alt="The finished stone circle at dawn, with the tribe around it" width="100%">

**Solstice.** Real-time strategy set in the Stone Age: economy, building, combat and megalith hauling. 2,400 lines. [Read the code →](examples/solsticio)

<img src="docs/img/cripta.gif" alt="A knight fights the Bone King in a crypt lit by blue torches" width="100%">

**The Last Crypt.** Combo combat, enemies that think, physics, lights and shadows. The same language, 1,500 lines. [Read the code →](examples/cripta)

## Change the code. The game keeps going.

```bash
vampire live
```

Jump too short? Change the number and save. The enemy is still there, your health is still there, and the jump is already different. All in less than the blink of an eye.

Trying an idea stops being expensive. So you try more of them, and the game gets better.

## It comes with everything. Really.

**203 libraries** are built in. No searching, no comparing, no installing: write `import` and keep going.

- **Worlds** — 3D with lights and shadows, 2D, terrain, oceans, forests, weather
- **Action** — physics, animation, particles, combat, vehicles, platformers
- **Life** — enemies that decide, crowds, characters with personality and memory
- **The parts nobody wants to write** — menus, gamepads, saved games, languages, sound
- **With friends** — online matches, lobbies, voice chat, your own server

[See all 203 →](docs/en/libraries.md)

## Characters that remember you

```vampire
---
import npc
---

molly {
    var ana = npc.create("Ana", npc.Archetype.Guardian, true)
    ana.live(npc.Event.Gift(60), "Luna")
    ana.live(npc.Event.Insult, "Bruno")

    print(ana.relation("Luna"))     // she likes her
    print(ana.relation("Bruno"))    // she won't forget
    print(ana.decide("Bruno", ""))  // and acts on it
}
```

Emotions, opinions, memories. The same blow angers a brave one and scares off a coward. You don't script it case by case: it's part of the language.

## One game. Six platforms. One command.

```bash
vampire export --target windows,linux,macos,web
```

You get a ZIP ready for itch.io or Steam, icon and files included. Android and iPhone come from the same code. [How to publish →](docs/en/publish.md)

## Fast where it counts

- **Your game** becomes native code. Nothing stops to clean up memory in the middle of a fight.
- **Your mistakes** show up instantly: a hundred thousand lines are checked in little more than a tenth of a second.
- **You decide** what a program may touch. If the first lines don't say `use files`, it can't open one.

## Install in a minute

**Windows**, in PowerShell:

```powershell
irm https://raw.githubusercontent.com/sisinoirtech/vampire/main/install.ps1 | iex
```

**macOS and Linux:**

```bash
curl -fsSL https://raw.githubusercontent.com/sisinoirtech/vampire/main/install.sh | sh
```

And your first game:

```bash
vampire new my_game
cd my_game
vampire live
```

## Where to next

- [**Make your first game**](docs/en/games.md), from an empty window to a 3D scene
- [**The whole language**](docs/en/language.md), with an example of each thing
- [**The tools**](docs/en/tools.md): debugger, profiler and VS Code extension
- [**Help build it**](CONTRIBUTING.md)

<div align="center">
<br>

**What game are you going to make?**

Free and open, [MIT](LICENSE) licensed · Version 0.12, beta · Compiler messages are in Spanish for now · [Credits](THIRD_PARTY.md)

</div>
