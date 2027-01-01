<div align="center">

<img src="docs/logo/vampire.svg" width="96" alt="">

# Vampire

### El lenguaje para hacer videojuegos

Escribe un juego como lo pensarías.<br>Míralo cambiar mientras lo juegas. Publícalo en todos lados.

[**Instalar**](#instalar-en-un-minuto) · [**Aprender**](docs/es/juegos.md) · [**Ejemplos**](examples) · [English](README.md)

<img src="docs/img/molly.gif" alt="Molly, una vampira de capa roja, corre y vuela por un bosque de noche mientras amanece detrás de ella" width="100%">

**Molly.** Junta sangre, vuélvete murciélago y llega a casa antes de que salga el sol.<br>
Un juego completo en 2.300 líneas de Vampire. Ningún motor debajo. [Mira el código →](examples/molly)

</div>

## Quince líneas y ya se mueve

```vampire
---
import window
---

molly {
    var w = try window.open("Mi juego", 640, 360)
    var x = 320.0
    while w.next_frame() {
        if w.is_down("right") { x += 200 * w.dt }
        if w.is_down("left") { x -= 200 * w.dt }
        w.clear(window.BLACK)
        w.rect(x, 280, 40, 40, window.rgb(214, 19, 44))
    }
}
```

Sin proyecto que configurar, sin clases que heredar, sin punto y coma. Se lee de arriba abajo y hace lo que dice.

## También en 3D

<img src="docs/img/solsticio.jpg" alt="El círculo de piedra terminado al amanecer, con la tribu alrededor" width="100%">

**Solsticio.** Estrategia en tiempo real en la Edad de Piedra: economía, construcción, combate y transporte de megalitos. 2.400 líneas. [Mira el código →](examples/solsticio)

<img src="docs/img/cripta.gif" alt="Un caballero pelea contra el Rey de Hueso en una cripta iluminada por antorchas azules" width="100%">

**La última cripta.** Combate con combos, enemigos que piensan, física, luces y sombras. El mismo lenguaje, 1.500 líneas. [Mira el código →](examples/cripta)

## Cambias el código. El juego no se detiene.

```bash
vampire live
```

¿El salto queda corto? Cambia el número y guarda. El enemigo sigue ahí, tu vida sigue ahí, y el salto ya es otro. Todo en menos de lo que dura un parpadeo.

Probar una idea deja de costar. Por eso pruebas más, y por eso el juego sale mejor.

## Trae todo. De verdad.

**203 bibliotecas** vienen adentro. No buscas, no comparas, no instalas: escribes `import` y sigues.

- **Mundos** — 3D con luces y sombras, 2D, terrenos, mares, bosques, clima
- **Acción** — física, animación, partículas, combate, vehículos, plataformas
- **Vida** — enemigos que deciden, multitudes, personajes con carácter y memoria
- **Lo que nadie quiere hacer** — menús, mandos, partidas guardadas, idiomas, sonido
- **Con amigos** — partidas en línea, salas, chat de voz, tu propio servidor

[Ver las 203 →](docs/es/bibliotecas.md)

## Personajes que se acuerdan de ti

```vampire
---
import npc
---

molly {
    var ana = npc.create("Ana", npc.Archetype.Guardian, true)
    ana.live(npc.Event.Gift(60), "Luna")
    ana.live(npc.Event.Insult, "Bruno")

    print(ana.relation("Luna"))     // le cae bien
    print(ana.relation("Bruno"))    // no se le olvida
    print(ana.decide("Bruno", ""))  // y actúa según eso
}
```

Emociones, opiniones, recuerdos. El mismo golpe enoja a un valiente y espanta a un cobarde. No lo programas caso por caso: viene en el lenguaje.

## Un juego. Seis plataformas. Un comando.

```bash
vampire export --target windows,linux,macos,web
```

Recibes un ZIP listo para subir a itch.io o Steam, con su ícono y sus archivos. Android y iPhone salen del mismo código. [Cómo publicar →](docs/es/publicar.md)

## Rápido donde importa

- **Tu juego** se convierte en código nativo. Nada se detiene a limpiar la memoria en medio de una pelea.
- **Tus errores** aparecen al instante: cien mil líneas se revisan en poco más de una décima de segundo.
- **Los mensajes** te dicen qué pasó, dónde y cómo arreglarlo:

```text
error: `luna` no puede cambiar
  --> main.vamp:12:5
   |
12 |     luna.herir(30)
   |     ^^^^
   = ayuda: créalo con `var luna` en vez de `let luna`
```

## Instalar en un minuto

**Windows**, en PowerShell:

```powershell
irm https://raw.githubusercontent.com/sisinoirtech/vampire/main/install.ps1 | iex
```

**macOS y Linux:**

```bash
curl -fsSL https://raw.githubusercontent.com/sisinoirtech/vampire/main/install.sh | sh
```

Y tu primer juego:

```bash
vampire new mi_juego
cd mi_juego
vampire live
```

## Sigue por aquí

- [**Haz tu primer juego**](docs/es/juegos.md), de una ventana vacía a una escena en 3D
- [**El lenguaje completo**](docs/es/lenguaje.md), con un ejemplo de cada cosa
- [**Las herramientas**](docs/es/herramientas.md): depurador, medidor y extensión para VS Code
- [**Ayuda a construirlo**](CONTRIBUTING.es.md)

<div align="center">
<br>

**¿Qué juego vas a hacer?**

Libre y gratis, con licencia [MIT](LICENSE) · Versión 0.12, beta · [Créditos](THIRD_PARTY.md)

</div>
