# Guía de Vampire

Todo lo que el lenguaje tiene en la versión 0.10. También se ve con `vampire guide`.

## Un archivo

```vampire
---
use files, args
import tienda
---

// Un comentario.
molly {
    print("Hola")
}
```

- La cabecera, entre dos líneas `---`, lleva los permisos (`use`) y los archivos importados (`import`). Si no hay ninguno, se omite.
- `molly { ... }` es donde empieza el programa.
- Cada instrucción termina con la línea. Dentro de `( )` y `[ ]`, y después de un operador, la línea continúa.

## Variables y tipos

```vampire
molly {
    let nombre = "Luna"       // no cambia
    var vida = 100            // puede cambiar
    let velocidad: float = 2  // con el tipo escrito
    vida -= 10
    print("{nombre}: {vida}, {velocidad}")
}
```

| Tipo | Ejemplo |
|---|---|
| `int` | `42`, `1_000_000`, `0xFF`, `0b1010` |
| `float` | `3.14`, `1e-3` |
| `text` | `"hola {nombre}"` |
| `bool` | `true`, `false` |
| `list[int]` | `[1, 2, 3]` |
| `dict[text, int]` | `["Ana": 30, "Luna": 25]` |
| `(int, text)` | `(1, "uno")`; se leen con `.0` y `.1` |
| `int?` | un `int`, o `none` si falta |
| `float32`, `byte` | ocupan 4 bytes y 1 byte, para listas enormes |
| `array[float, 16]` | siempre 16 valores, guardados en el lugar: `[0.0; 16]` |

Fuera de las funciones, `let` crea un valor fijo que se puede usar en todo el archivo. Ahí no existe `var`: lo que cambia se crea en `molly` y se pasa a las funciones.

```vampire
let GRAVEDAD = 9.8
let ENEMIGOS = ["murciélago", "lobo"]
```

Los tipos se deducen, salvo en los parámetros y resultados de las funciones y en los campos. No se mezclan solos: para sumar un `int` y un `float` se usa `float(n)`. Un número entero escrito directamente sí sirve como `float`.

`type` le pone otro nombre a un tipo: `type Mapa = list[list[int]]`.

Una tupla junta valores sin darles nombre, y se puede separar de una vez:

```vampire
fn dividir(a: int, b: int) -> (int, int) {
    return (a / b, a % b)
}

struct Punto {
    x: int
    y: int
}

molly {
    let (veces, resto) = dividir(17, 5)
    print("{veces} y sobran {resto}")
    let {x, y} = Punto(x: 3, y: 4)       // con los nombres de los campos
    var (a, b) = (x, y)
    (a, b) = (b, a)                      // los intercambia
    print("{a} {b}")
}
```

Un texto entre `"""` ocupa varias líneas. El margen de la última no cuenta:

```vampire
let CARTA = """
    Querida Luna:
      nos vemos en el castillo.
    """
```

Copiar una lista, un diccionario o un `struct` siempre da un valor independiente. Cambiar la copia no cambia el original.

## Operadores

| | |
|---|---|
| Cálculo | `+` `-` `*` `/` `%` |
| Comparación | `==` `!=` `<` `<=` `>` `>=` |
| Lógica | `and` `or` `not` |
| Alternativa si falta el valor | `??` |
| Bits de un `int` | `&` `\|` `^` `~` `<<` `>>` |
| Cambiar una variable | `=` `+=` `-=` `*=` `/=` `%=` `&=` `\|=` `^=` `<<=` `>>=`, y `??=` solo si no tenía valor |

Entre dos `int`, `/` descarta los decimales: `7 / 2` es `3`. `+` también une textos y listas.

## Decisiones y ciclos

```vampire
molly {
    let vida = 40
    if vida > 50 {
        print("bien")
    } elif vida > 0 {
        print("en peligro")
    } else {
        print("fin")
    }

    for i in 0..3 { print(i) }              // 0, 1 y 2
    for color in ["rojo", "azul"] { print(color) }

    var n = 3
    while n > 0 {
        n -= 1
        if n == 1 { continue }
        if n == 0 { break }
    }
}
```

Más formas de recorrer, y de salir:

```vampire
molly {
    for i in 1..=3 { print(i) }                // con el 3 incluido
    for i in 10..0 step -2 { print(i) }        // de a dos, hacia atrás
    for i, color in ["rojo", "azul"] { print("{i}: {color}") }
    for (nombre, vida) in [("Ana", 3), ("Leo", 5)] { print("{nombre} {vida}") }

    filas: for y in 0..5 {
        for x in 0..5 {
            if x == 3 { continue filas }       // sigue con la próxima fila
            if y == 2 { break filas }          // termina los dos ciclos
        }
    }
}
```

`if` y `match` también entregan un valor:

```vampire
molly {
    let vida = 30
    let estado = if vida > 50 { "bien" } elif vida > 0 { "herido" } else { "fuera" }
    print(estado)
}
```

`defer` deja algo para cuando se salga del bloque, sin importar por dónde:

```vampire
fn jugar(rapido: bool) {
    print("abre")
    defer print("cierra")
    if rapido { return }
    print("juega")
}

molly { jugar(true) }
```

## Funciones

```vampire
fn sumar(a: int, b: int) -> int {
    return a + b
}

fn avisar(mensaje: text) {
    print("Aviso: {mensaje}")
}

molly {
    avisar("{sumar(2, 3)}")
}
```

Un parámetro puede tener un valor para cuando se omite, y al llamar se puede decir a cuál corresponde cada valor:

```vampire
fn crear(nombre: text, vida: int = 100, jefe: bool = false) -> text {
    return "{nombre} {vida} {jefe}"
}

molly {
    print(crear("lobo"))
    print(crear("vampiro", jefe: true))
}
```

## Funciones que se pausan

Con `yield`, una función entrega sus valores de a uno y se queda esperando hasta que le pidan el siguiente. Sirve para escenas, esperas y listas que se calculan a medida que se usan.

```vampire
fn escena(nombre: text) -> fn() -> text? {
    yield "{nombre} abre la puerta"
    for i in 0..2 { yield "..." }
    yield "sale un murciélago"
}

molly {
    let sigue = escena("Luna")
    print(sigue() ?? "fin")            // de a uno
    for paso in sigue { print(paso) }  // o todos los que quedan
}
```

Lo que entrega es una función sin parámetros que da `none` al terminar. La biblioteca `coroutine` maneja muchas a la vez y sabe esperar segundos.

## Funciones como valores

Una función se puede guardar, pasar a otra y escribir en el lugar con `(x) => ...`.

```vampire
fn repetir(veces: int, accion: fn(int)) {
    for i in 0..veces { accion(i) }
}

fn sumador(n: int) -> fn(int) -> int {
    return (x) => x + n
}

molly {
    repetir(3, (i) => print("vuelta {i}"))
    print(sumador(10)(5))

    let vidas = [30, 80, 0]
    print(vidas.filter((v) => v > 0).map((v) => v * 2))
    let clasificar = (v: int) => {
        if v == 0 { return "fuera" }
        return "en juego"
    }
    print(vidas.map(clasificar))
}
```

Guarda una copia de las variables de afuera que usa, así que no puede cambiarlas. Una función de un objeto también se puede guardar sin llamarla: `let area = cuadro.area`.

## Funciones para varios tipos

`[T]` deja un tipo por elegir. Se averigua solo en cada llamada.

```vampire
fn ultimo[T](xs: list[T]) -> T? {
    if len(xs) == 0 { return none }
    return xs[len(xs) - 1]
}

fn mayor[T: order](a: T, b: T) -> T {
    if a > b { return a }
    return b
}

struct Pila[T] {
    items: list[T] = []

    fn poner(var self, x: T) { self.items.push(x) }
}

molly {
    print(ultimo(["a", "b"]))
    print(mayor(3, 8))
    var numeros: Pila[int] = Pila()
    numeros.poner(4)
    print(numeros)
}
```

Con un `T` se puede copiar, mostrar y comparar con `==`. Para algo más hay que pedirlo: `[T: order]` permite ordenar, `[T: number]` calcular y `[T: key]` usarlo como clave de un diccionario.

## Fichas de datos: `struct`

```vampire
struct Jugador {
    nombre: text
    x: float = 0          // valor inicial
    bolsa: list[text] = []

    fn describir(self) -> text {
        return "{self.nombre} en {self.x}"
    }

    fn mover(var self, paso: float) {
        self.x += paso
    }
}

molly {
    var j = Jugador(nombre: "Luna")
    j.mover(2.5)
    j.bolsa.push("linterna")
    print(j.describir())
}
```

`self` lee el objeto y `var self` puede cambiarlo. Una función sin `self` es del tipo, y lo mismo un `let`; `private` esconde algo de los demás archivos:

```vampire
struct Punto {
    x: float
    y: float
    private visto: bool = false

    let ORIGEN = Punto(x: 0, y: 0)
    fn en(n: float) -> Punto { return Punto(x: n, y: n) }
}

molly {
    print(Punto.en(3))
    print(Punto.ORIGEN)
}
```

Un `struct` puede llevar otro del mismo tipo si es opcional, como `sigue: Nodo?`. Los casos de un `enum` pueden llevar el mismo `enum`.

Si un `struct` define `add`, `sub`, `mul`, `div`, `rem` o `neg`, funciona con `+`, `-`, `*`, `/`, `%` o el `-` de adelante. Con `get(self, ...)` y `set(var self, ..., valor)` funciona con `[ ]`: `mapa[x, y] += 1`.

```vampire
struct Dinero {
    pesos: int

    fn add(self, otro: Dinero) -> Dinero {
        return Dinero(pesos: self.pesos + otro.pesos)
    }
}

molly {
    var total = Dinero(pesos: 100) + Dinero(pesos: 50)
    total += Dinero(pesos: 1)
    print(total)
}
```

## Tipos distintos en una misma lista: `interface`

Una `interface` dice qué sabe hacer un valor. Sirve cualquier `struct` o `enum` que tenga esas funciones, sin avisarlo.

```vampire
interface Enemigo {
    fn grito(self) -> text
    fn golpear(var self, daño: int)
}

struct Lobo {
    vida: int = 10
    fn grito(self) -> text { return "auuu {self.vida}" }
    fn golpear(var self, daño: int) { self.vida -= daño }
}

struct Piedra {
    fn grito(self) -> text { return "..." }
    fn golpear(var self, daño: int) { }
}

molly {
    var todos: list[Enemigo] = [Lobo(), Piedra()]
    todos[0].golpear(3)
    for e in todos { print(e.grito()) }
    if let lobo = Lobo.from(todos[0]) { print(lobo.vida) }
}
```

`Tipo.from(valor)` recupera lo que hay adentro, o `none` si es de otro tipo.

## Opciones: `enum` y `match`

```vampire
enum Estado {
    Quieto
    Caminando(velocidad: float)
}

fn describir(e: Estado) -> text {
    match e {
        Quieto: return "espera"
        Caminando(v): {
            let rapido = v > 3
            return "camina a {v}, rápido: {rapido}"
        }
    }
}

molly {
    print(describir(Estado.Caminando(1.5)))
    match 7 {
        1: print("uno")
        else: print("otro")
    }
}
```

`match` obliga a cubrir todos los casos. `_` descarta un dato que no se necesita. También sirve con `int`, `text` y `bool`. Un caso puede juntar varios, ser un rango o llevar una condición, y un `enum` puede tener funciones:

```vampire
enum Rumbo {
    Norte
    Sur
    fn opuesto(self) -> Rumbo {
        return match self {
            Norte: Rumbo.Sur
            Sur: Rumbo.Norte
        }
    }
}

fn premio(puntos: int, extra: bool) -> text {
    return match puntos {
        0, 1: "nada"
        2..=9: "bronce"
        10..100 if extra: "oro"
        10..100: "plata"
        else: "todo"
    }
}

molly {
    print(Rumbo.Norte.opuesto())
    print(premio(20, true))
}
```

## Valores que pueden faltar

```vampire
fn buscar(nombres: list[text], letra: text) -> text? {
    for n in nombres {
        if n.starts_with(letra) { return n }
    }
    return none
}

molly {
    let nombres = ["Ana", "Luna"]
    if let n = buscar(nombres, "L") {
        print("Encontré a {n}")
    }
    print(buscar(nombres, "Z") ?? "nadie")
}
```

`?.` sigue solo si hay valor: `jugador?.arma?.nombre` es un `text?`.

## Diccionarios

Guardan valores que se buscan por su clave.

```vampire
molly {
    var edades = ["Ana": 30, "Luna": 25]
    edades["Leo"] = 41                 // agrega o reemplaza
    print(edades["Ana"] ?? 0)          // leer entrega `int?`: la clave puede faltar
    if let e = edades["Luna"] {
        print("Luna tiene {e}")
    }
    edades["Leo"] += 1                 // para cambiarlo, la clave tiene que existir
    edades.remove("Ana")
    for nombre, edad in edades {
        print("{nombre}: {edad}")
    }

    var grupos: dict[text, list[text]] = []   // vacío, con el tipo escrito
    if not grupos.contains("amigos") { grupos["amigos"] = [] }
    grupos["amigos"].push("Leo")
}
```

Conservan el orden en que se agregaron las claves. Dos son iguales si tienen los mismos pares, en cualquier orden.

Sirven como clave `int`, `text`, `bool`, y los `struct`, `enum` y listas hechos con ellos, por ejemplo `dict[Casilla, text]` para un mapa. Un `float` no, porque se redondea.

## Cosas que pueden fallar

```vampire
fn dividir(a: int, b: int) -> int or Error {
    if b == 0 { return Error("no se puede dividir por cero") }
    return a / b
}

fn mitad_de(a: int, b: int) -> int or Error {
    return try dividir(a, b) / 2     // si falla, pasa el error a quien llamó
}

molly {
    print(dividir(1, 0) ?? -1)       // una alternativa
    if let e = mitad_de(1, 0).error() {
        print("Falló: {e.message}")
    }
    print(try mitad_de(8, 2))        // en `molly`, un error cierra el programa
}
```

Una función que no entrega nada pero puede fallar termina en `-> none or Error`. Vampire no deja ignorar un resultado que puede ser un error.

Un error puede llevar un valor propio, para saber qué pasó sin leer el mensaje:

```vampire
struct SinMana {
    falta: int
    fn message(self) -> text { return "faltan {self.falta} de maná" }
}

fn lanzar(mana: int) -> int or Error {
    if mana < 5 { return Error(SinMana(falta: 5 - mana)) }
    return mana - 5
}

molly {
    if let e = lanzar(2).error() {
        print(e.message)
        if let s = SinMana.from(e) { print(s.falta) }
    }
}
```

`panic("mensaje")` detiene el programa de inmediato.

## Permisos

| Permiso | Funciones |
|---|---|
| `files` | `files.read(ruta) -> text or Error`, `files.write(ruta, contenido) -> none or Error`, `files.exists(ruta) -> bool`. También `append` `delete` `copy` `move` `list` `make_folder` `is_folder` `size` `modified` `read_bytes` `write_bytes` |
| `args` | `args.list() -> list[text]` |
| `c` | Permite declarar funciones con `extern` |
| `time` | `time.now() -> float`, en segundos; `time.wait(segundos)`; `time.zone() -> int`, minutos de diferencia con la hora universal |
| `net` | Conectarse a internet, con `http` |
| `programs` | Abrir otros programas, con `process` |

Quien importa un archivo que usa un permiso también tiene que declararlo. Así, la cabecera del archivo principal muestra todo lo que el programa puede hacer.

Los permisos los revisa el compilador. El sistema operativo todavía no los vigila mientras el programa corre.

## Varios archivos

`import tienda` carga `tienda.vamp`, que debe estar en la misma carpeta. Se puede usar lo que ese archivo marca con `pub`: `tienda.precio(3)`, `tienda.Producto(...)`.

```vampire
pub struct Producto {
    nombre: text
    precio: int
}

pub fn precio(cantidad: int) -> int {
    return cantidad * precio_base()
}

fn precio_base() -> int { return 100 }   // privada de este archivo
```

`import tienda as t` le pone otro nombre. Dentro de un archivo, `module` agrupa código como si fuera otro archivo: solo se ve lo que lleva `pub`.

```vampire
module fisica {
    pub let GRAVEDAD = 10
    pub fn caer(segundos: int) -> int { return GRAVEDAD * segundos }
}

molly { print(fisica.caer(3)) }
```

`when` elige código al compilar, dentro o fuera de las funciones. Sirven `windows`, `linux`, `macos`, `web`, `android`, `ios`, `debug`, `release` y `test`:

```vampire
molly {
    when debug { print("solo al probar") }
    when windows or macos { print("en casa") } else { print("en otro lado") }
}
```

## Miles de objetos: `columns`

`struct Balas columns Bala` guarda cada campo de `Bala` en su propia lista. Recorrer un solo campo de miles de objetos es mucho más rápido, porque la memoria que se lee está junta.

```vampire
struct Bala {
    x: float
    y: float
}

struct Balas columns Bala

molly {
    var balas = Balas()
    balas.push(Bala(x: 1, y: 2))
    for i in 0..balas.count() { balas.x[i] += 0.5 }
    print(balas[0])
}
```

También tiene `.remove(i)`, `.swap_remove(i)`, que es más rápido pero cambia el orden, y `.clear()`.

## Bibliotecas incluidas

Vienen con Vampire, están escritas en Vampire y se usan con `import`. El programa solo lleva las funciones que usa.

| Biblioteca | Qué trae |
|---|---|
| **Ventana y dibujo** | |
| `window` | Ventana, dibujo, teclado, ratón, pantalla táctil, portapapeles y lienzos |
| `video` | `load(ruta)` abre películas MPEG-1, con `.play()` `.update(dt)` `.draw(w, rect)`; `webcam(0)` usa la cámara |
| `image` | PNG, JPG, BMP, TGA y GIF: `load` para dibujar; `read`, `blank` y `screenshot` entregan un `Bitmap` que se edita punto por punto |
| `sprite` | Láminas y animaciones por cuadros |
| `font` | `load(ruta, tamaño)`, con `.draw` `.draw_box` `.draw_outlined` `.measure` `.wrap` |
| `camera` | `Camera`, la parte del mundo que se ve |
| `lighting2d` | `Lighting` y `Light`: oscuridad, luces de color, linternas y sombras |
| `particles` | `fire` `smoke` `sparks` `rain`, o un `Emitter` propio |
| `color` | `hsv` `lerp` `from_hex` y `Gradient` |
| `ui` | `Ui`, con `.button` `.toggle` `.slider` `.text_field` `.dropdown` `.tabs` `.table` `.tree` `.color_picker` `.menu_bar` `.dialog` `.begin_scroll` `.tooltip` `.drag_from` `.bar` `.bubble` |
| `richtext` | Texto con marcas: `[color=red]`, `[wave]`, `[shake]`, `[img=...]`, `[link=...]`; aparece de a poco con `.restart(velocidad)` |
| `text_editor` | Un campo de varias líneas, con selección, deshacer, búsqueda y colores para código |
| **3D** | |
| `render3d` | `open` y `view`; un `Frame` con `.draw(modelo, lugar, material)` `.light(luz)` y `.draw_batch` para miles de copias; `probe` para reflejos; `Camera` `Material` `World` `Light` |
| `mesh` | `box` `sphere` `capsule` `cylinder` `cone` `torus` `terrain` `lathe` `extrude` `tube` `join` `parse_obj` |
| `model3d` | `load("zorro.glb")` abre modelos glTF; `Animator` mueve su esqueleto; `.reach` y `.look_at` lo adaptan al lugar |
| `terrain` | `new(lado, partes)`, con `.shape` `.raise` `.flatten` `.erode` `.paint` `.scatter` `.to_mesh` |
| `particles3d` | `fire` `smoke` `sparks` `rain` `snow`, o un `Emitter` con fuerzas y choques |
| `softbody` | `cloth` `rope` `jelly`: telas con viento, cuerdas que se cortan, cuerpos blandos |
| `csg` | `union` `subtract` `intersect` `split` |
| `light_baker` | Luz y sombras calculadas de antemano, con `from_mesh(m).bake(...)` |
| `physics3d` | Lo mismo que `physics2d`, en 3D: `sphere` `box` `capsule` `hull` `triangles` `wall`; `Car`, `add_ragdoll` y `Zone` para viento y agua |
| `shader` | Efectos sobre una imagen: `bloom` `blur` `vignette` `crt` `pixelate` `outline` `dissolve`, o los tuyos con `compile` |
| **Sonido** | |
| `music` | `layers` que entran y salen, `Playlist`, `Variations` y `Beat` para seguir el ritmo |
| `audio` | WAV, OGG y MP3; `microphone` y `start_recording`; `Playback` para volumen, tono y lado; `bus` con eco, sala y filtros; `Listener` para la distancia; `synth` inventa sonidos |
| **Mundo y movimiento** | |
| `scene` | `Scene`: un árbol de objetos, con `.add` `.move_to` `.global` `.find` `.group` `.drawn` |
| `physics2d` | `World` con `.add(cuerpo)` `.link(unión)` `.step(dt)` `.ray` `.overlap` `.cast` `.move_and_slide`; `circle` `box` `capsule` `polygon` `wall` |
| `navigation` | `from_walls` y `from_polygons` entregan un `NavMesh` con `.path(a, b)`; `flow_field` guía multitudes |
| `animation` | `Clip` y `Track` con momentos clave, `Player` que mezcla, `Skeleton`, `two_bone` y `reach` |
| `tween` | Transiciones: `Tween` `Spring` `Curve` y `ease` |
| `geometry` | `Vec2` `Vec3` `Rect` `Transform2D` `Transform3D` `Quaternion` `Matrix` `Box3` `Plane` `Ray` `Path2D`, y funciones de polígonos |
| `grid` | `Cell` y `Grid` para mapas de casillas: `.get(c)` `.set(c, x)` `.where(f)` `.path(a, b, f)`; `filled` `from_text` `from_iso` |
| `tilemap` | Mapas de Tiled: `load(ruta)`, con `.draw(w, camara)` `.is_solid(c)` `.mark(nombre)` `.walls()` |
| `noise` | Ruido para mundos: `from_seed(n)`, con `.at(x, y)` `.layers(x, y, n)` |
| **Juego** | |
| `input` | `Controls`: acciones con teclado, ratón y mandos: `.bind(acción, entradas)` `.down(w, a)` `.pressed(w, a)` `.direction(...)` |
| `timer` | `Clock`, que avisa con `.after(s, x)` y `.every(s, x)`; `Cooldown` |
| `state_machine` | Estados: `new(estado)`, con `.allow(de, a)` `.go(e)` `.just_entered()` |
| `random` | `from_seed(n)`, que entrega un `Random` con `.int(a, b)` `.float()` `.chance(p)` `.pick(xs)` `.weighted(pesos)` `.shuffled(xs)` |
| `savegame` | Partidas guardadas: `new(juego)`, con `.save(nombre, json)` `.load(nombre)` `.list()` |
| `localization` | Varios idiomas: `load(ruta)`, con `.get(clave)` `.with(clave, valores)` `.count(clave, n)` |
| `network` | Partidas en línea: `serve(puerto)` y `connect(equipo, puerto)`, con `.poll()` y `.send(...)`; `udp` para lo que cambia todo el tiempo; `serve_secure` y `connect_secure` van cifradas |
| `replication` | `Snapshots` y `Prediction`: que las partidas en línea se vean suaves |
| `websocket` | `connect("wss://...")` y `serve(puerto)`, para hablar con navegadores |
| `port_mapping` | `find(segundos)` busca el router y le pide abrir un puerto |
| **Personajes** | |
| `npc` | Personalidad, emociones, recuerdos y diálogo |
| `behavior` | Moverse con `Mover`, percibir con `Senses` y decidir con `choose`, `first` o `plan` |
| **Datos** | |
| `json` | JSON: `parse(t)`, y sobre el resultado `.get(campo)` `.at(i)` `.text()` `.int()` `.list()` `.write()` `.pretty()` |
| `csv` | CSV: `parse(t, ",")` `records(t, ",")` `write(filas, ",")` |
| `xml` | XML: `parse(t)`, con `.child(nombre)` `.all(nombre)` `.get(atributo)` `.text()` |
| `config` | Archivos de configuración: `parse(t)`, con `.get("seccion.nombre")` `.int(...)` `.bool(...)` |
| `compression` | `compress` `expand`, y archivos ZIP con `read` y `create` |
| `encoding` | `base64` `hex` `url` `query` `html` `utf8`, y sus contrarios `from_...` |
| `set` | `Set`: `.add(x)` `.contains(x)` `.union(s)` `.common(s)` `.without(s)` |
| `deque` | `Deque`: `.push_first(x)` `.push_last(x)` `.pop_first()` `.pop_last()` |
| `priority_queue` | `Queue`, que entrega primero lo de menor prioridad: `.push(x, prioridad)` `.pop()` |
| `cache` | `Cache`, que recuerda lo más usado: `.get(k)` `.set(k, v)` `.get_or(k, f)` |
| **Textos y números** | |
| `regex` | Expresiones regulares: `compile(p)`, con `.find(t)` `.find_all(t)` `.replace(t, con)` `.split(t)` |
| `format` | `decimals(x, 2)` `thousands(n, ".")` `percent` `size` `clock` `base` |
| `math` | `PI` `TAU` `sqrt` `sin` `cos` `atan2` `pow` `floor` `ceil` `round` `clamp` `lerp` `approach` |
| `decimal` | `Decimal`, con decimales exactos para dinero: `parse("19.90")` `.divided(x, 2)` `.round(2)` |
| `bigint` | `BigInt`, enteros de cualquier tamaño |
| `complex` | `Complex` |
| **Sistema** | |
| `datetime` | `now()` `parse(t)`, y `Date` con `.add_days(n)` `.days_until(d)` `.format("dd/MM/yyyy")`; `timer()` |
| `path` | Rutas: `join` `name` `folder` `extension` `matches` |
| `filesystem` | Carpetas completas: `walk` `find` `copy` |
| `arguments` | Las opciones del programa: `parse(args.list())` |
| `logging` | `Log`, con `.info(t)` `.warning(t)` `.problem(t)` |
| `parallel` | Tareas en paralelo: `start` `map` `channel` |
| `process` | Abre otros programas: `run("git", ["status"])` |
| `http` | Internet: `get(url)` `post_json(url, datos)` `Request` |
| `hashing` | Huellas: `sha256` `crc32` `sign` |
| `encryption` | `seal` y `open` con una clave o contraseña; `signer` para firmar; `key_pair` para acordar claves |
| `secrets` | Lo que nadie puede adivinar: `token(n)` `uuid()` `hash_password(t)` `check_password(t, h)` |

`vampire libs` muestra la lista. [De C# a Vampire](bibliotecas.md), [De Unity y Godot a Vampire](motores.md) y el [catálogo](catalogo.md) dicen cuál corresponde a cada cosa.

```vampire
---
use net, time
import http, datetime
---

molly {
    let r = try http.get("https://ejemplo.com/puntajes.json")
    let datos = try r.json()
    for fila in datos.list() {
        if let nombre = fila.get("nombre") { print(nombre.text() ?? "sin nombre") }
    }
    print(datetime.now().format("d 'de' MMMM"))
}
```

```vampire
---
import grid, random, geometry
---

molly {
    let mapa = try grid.from_text(["....", ".##.", "...."])
    let inicio = grid.Cell(x: 0, y: 1)
    let meta = grid.Cell(x: 3, y: 1)
    if let camino = mapa.path(inicio, meta, (casilla) => casilla == ".") {
        print("{len(camino) - 1} pasos")
        print(meta.to_iso(64, 32))
    }

    var dado = random.from_seed(42)
    print(dado.int(1, 6))

    var lugar = geometry.Vec2(x: 1, y: 2)
    lugar += geometry.Vec2(x: 3) * 0.5
    print(lugar.length())
}
```

`vampire map lib/grid.vamp`, desde el repositorio, muestra todo lo que trae una biblioteca.

## Varias cosas a la vez

`parallel` hace cálculos en otros núcleos mientras el programa sigue.

```vampire
---
import parallel
---

fn crear_mundo(tamaño: int) -> list[int] {
    var mundo: list[int] = []
    for i in 0..tamaño { mundo.push(i % 7) }
    return mundo
}

molly {
    let mundo = parallel.start(() => crear_mundo(100_000))
    // Aquí el juego puede seguir dibujando.
    if let m = mundo.get() { print("ya está: {len(m)}") }
    print(len(mundo.wait()))                       // espera hasta que termine

    print(parallel.map([1, 2, 3], (n) => n * n))     // reparte una lista
}
```

Cada tarea trabaja con una copia de lo que usa. Lo que haga no cambia tus variables, y dos tareas nunca pueden estorbarse. Para ir recibiendo resultados de a poco está `parallel.channel()`, una fila en la que unas envían y otras reciben.

La ventana, los dibujos y el sonido son solo del programa principal: usarlos dentro de una tarea lo detiene con un mensaje.

## Personajes con personalidad

Con `npc` cada personaje tiene carácter, emociones, necesidades, opiniones y memoria. Lo que le pasa le afecta según cómo es: el mismo golpe enoja a un valiente y espanta a un cobarde.

```vampire
---
import npc, random
---

molly {
    var ana = npc.create("Ana", npc.Archetype.Guardian, true)   // de un molde
    var alguien = npc.invent(random.from_seed(7))      // al azar
    print(alguien.describe())

    ana.live(npc.Event.Gift(60), "Luna")       // Luna le hizo un regalo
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
| Preguntarle | `.mood()` `.relation(quién)` `.decide(quién, actual)` `.agrees(quién, costo)` `.price(quién)` `.best_memory(quién)` |
| Hablar | `.say(tema, quién)`: `greeting` `farewell` `help` `trade` `threat` `thanks` `joke` `memory` `dream` `fear` `secret`. Con `phrases` se le dan frases propias |
| Guardarlo | `.to_json()` y `npc.from_json(j)` |

[`examples/aldea.vamp`](../examples/aldea.vamp) es un pueblo completo hecho con esto.

## Una ventana

`import window` abre una ventana, dibuja y lee el teclado y el ratón.

```vampire
---
import window, geometry
---

molly {
    var w = try window.open("Mi juego", 640, 360)
    var lugar = geometry.Vec2(x: 320, y: 180)
    while w.next_frame() {
        var paso = geometry.Vec2()
        if w.is_down("left") { paso.x -= 1 }
        if w.is_down("right") { paso.x += 1 }
        lugar += paso * 200 * w.dt

        w.clear(window.rgb(28, 20, 32))
        w.circle(lugar, 20, window.rgb(200, 40, 66))
        w.text(10, 10, "Usa las flechas", 16, window.WHITE)
    }
}
```

`next_frame` muestra lo dibujado, lee el teclado y entrega `false` cuando se cierra la ventana. `w.dt` son los segundos desde el cuadro anterior: al multiplicar por él, el juego va a la misma velocidad en cualquier equipo.

| | |
|---|---|
| Dibujar | `.clear(color)` `.rect(x, y, ancho, alto, color)` `.line(a, b, color)` `.circle(centro, radio, color)` `.polygon(puntos, color)` `.text(x, y, texto, tamaño, color)` |
| Teclado | `.is_down(tecla)` `.was_pressed(tecla)`, con nombres como `"left"`, `"space"`, `"return"` o `"a"` |
| Ratón | `.mouse()` `.mouse_down(botón)` `.mouse_pressed(botón)`, con `"left"`, `"middle"` o `"right"` |
| Colores | `window.rgb(r, g, b)`, `WHITE`, `BLACK`, `.shade(k)` para aclarar u oscurecer, `.fade(a)` para transparentar |
| Más figuras | `.polyline` `.outline` `.ring` `.arc` `.gradient` `.nine_patch` `.mesh`, y `.clip(rect)` para dibujar solo adentro |
| Pantalla táctil y texto | `.touches()`; `.type_text(true)` y luego `.typed()`; `.dropped_files()` `.copy(t)` `.paste()` |
| La ventana | `.fullscreen(true)` `.set_title` `.set_size` `.set_cursor` `.capture_mouse` `.is_focused()` `.maximize()` |
| Lienzos | `.canvas(ancho, alto)` crea una imagen; entre `.draw_on(lienzo)` y `.draw_on_window()` se dibuja en ella |
| Otros | `.width` `.height` `.dt` `.time` `.pixel(x, y)` `.close()` |

`polygon` dibuja figuras sin entradas, como un triángulo o un rombo. `text` usa letras simples, con tildes y signos del español; para otras está `font`.

### Imágenes y animaciones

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
        w.image(fondo, geometry.Vec2())
        luna.draw(w, caminar.frame(), geometry.Vec2(x: 320, y: 300))
    }
}
```

`image.load` abre archivos PNG y pide el permiso `files`, porque los lee. Una ruta como `"dibujos/luna.png"` parte de la carpeta de tu programa: la del `.vamp` mientras lo desarrollas, y la del ejecutable cuando lo compartes. También se puede dibujar con letras, usando `image.from_text(filas, colores)`.

| | |
|---|---|
| `sprite.Sheet` | Una lámina con varios cuadros: `.draw(w, cuadro, pie)` `.draw_with(w, cuadro, lugar, look)` `.size()` |
| `sprite.Animation` | `.update(dt)` `.frame()` `.is_done()` `.restart()`; con `repeat: false` se muestra una vez |
| `window.Look` | Cómo se dibuja: `scale`, `flip`, `angle`, `color` y `pivot`, el punto del dibujo que queda en el lugar pedido |
| `w.image_part` | Dibuja un rectángulo de una imagen, `window.Part`, con un `Look` |
| `camera.Camera` | `.follow(punto, velocidad, dt)` `.to_screen(p)` `.to_world(p)` `.keep_inside(a, b)`, y `zoom` |

### Sonido

```vampire
---
use files
import audio
---

molly {
    let moneda = try audio.load("sonidos/moneda.wav")
    let musica = (try audio.load("sonidos/tema.ogg")).loop(0.5)
    moneda.play()
    moneda.play_with(audio.Playback(volume: 0.8, pitch: 1.2, pan: -0.5))   // más a la izquierda
    audio.bus(audio.MUSIC).reverb(0.8, 0.4)                                // como en una catedral
    musica.set_volume(0.2)
    musica.fade_out(2)
}
```

Los archivos son WAV, OGG o MP3; los dos últimos pesan unas diez veces menos. Todo pasa por un mezclador propio con 16 canales: `EFFECTS`, `MUSIC` y `VOICES` ya tienen nombre, y a cada uno se le puede poner eco, sala, filtros o distorsión. `audio.tone(440, 0.2)`, `audio.synth(...)` y `audio.from_samples(valores, 44100)` crean sonidos sin archivos. Si el equipo no tiene salida de audio, el juego sigue en silencio.

### 3D

`render3d` pinta una escena con luces, sombras y niebla, y el resultado es una imagen de la ventana. Por eso encima se pueden poner letras, menús y figuras como siempre.

```vampire
---
import geometry, mesh, physics3d, render3d, window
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
        var cuadro = render3d.Frame(camera: render3d.Camera(at: geometry.vec3(4, 4, 9), target: geometry.vec3(0, 1, 0)))
        cuadro.draw(piso, geometry.Transform3D(), render3d.Material(color: window.rgb(90, 120, 80)))
        for b in mundo.bodies.skip(1) {
            cuadro.draw(caja, b.transform(), render3d.Material(color: window.rgb(180, 60, 70), roughness: 0.4))
        }
        vista.show(w, cuadro)
        w.text(20, 20, "Cinco cajas", 18, window.WHITE)
    }
}
```

Las medidas son en metros, `y` crece hacia arriba y lo que está adelante tiene `z` negativo. Si `render3d.view` se pide más grande que la ventana, los bordes quedan más suaves. [`examples/cripta3d.vamp`](../examples/cripta3d.vamp) es un juego completo, y [`examples/bosque.vamp`](../examples/bosque.vamp), un paisaje con decenas de miles de pastos.

El 3D usa OpenGL 2.1, que funciona en casi cualquier equipo con SDL 3.

### SDL

Para ejecutar un programa con ventana o sonido hace falta SDL 3. En macOS, `brew install sdl3`; en Linux, el paquete `libsdl3` o `sdl3` de tu sistema; en Windows, `SDL3.dll` de [sus descargas](https://github.com/libsdl-org/SDL/releases) en la carpeta de tu proyecto. Si compartes tu juego, pon junto al ejecutable ese archivo y las carpetas de dibujos y sonidos.

## Código en C

`extern` declara funciones que están en una biblioteca de C, o en un archivo `.c` junto al tuyo.

```vampire
---
use c
---

extern "m" {
    fn cbrt(x: float) -> float
}

fn raiz_cubica(x: float) -> float {
    unsafe { return cbrt(x) }
}

molly { print(raiz_cubica(27)) }
```

- `use c` avisa que el programa usa C, que puede hacer cualquier cosa.
- Esas funciones solo se llaman dentro de `unsafe { }`, porque ahí Vampire no puede evitar errores de memoria. Lo recomendable es envolverlas en una función normal, como en el ejemplo.
- `extern "mio.c", "m" { ... }` usa varios a la vez. Vampire compila el `.c` por su cuenta.

| En `extern` | En C | En Vampire |
|---|---|---|
| `int`, `i8` a `i64`, `u8` a `u64` | `int64_t`, `int8_t`... | `int`; si no cabe, el programa se detiene |
| `float`, `f32` | `double`, `float` | `float` |
| `bool` | `bool` | `bool` |
| `text`, `text?` | `const char *` | `text`; C recibe una copia que dura solo esa llamada |
| `pointer`, `pointer?` | `void *` | `pointer`, que se puede guardar y pasar de vuelta |
| `list[int]`, `list[float]`, `list[float32]`, `list[byte]` | `const int64_t *, int64_t`... | Solo como parámetro: los datos y el largo |
| `fn(int) -> bool` | `bool (*)(void *, int64_t), void *` | Solo como parámetro, y solo mientras dura esa llamada. C le pasa el segundo como primer valor. Lleva `int`, `float`, `bool` y `pointer` |

Si C entrega un puntero nulo, llega como `none` cuando el tipo lleva `?`, y si no lo lleva el programa se detiene.

## Pruebas

```vampire
fn doble(n: int) -> int { return n * 2 }

test "doble de un número" {
    assert doble(4) == 8
}
```

Se corren con `vampire test`. Si un `assert` falla, muestra los dos valores.

## Cambiar el programa mientras corre

`vampire live` abre el programa y mira sus archivos. Cuando guardas un cambio, reemplaza las funciones y las constantes que cambiaron; las variables conservan sus valores, así que el juego sigue donde estaba.

```text
Cambio aplicado en 42 ms: Jugador.saltar
```

El programa toma los cambios cada vez que un `while` da una vuelta. Si el código nuevo tiene un error, lo muestra y sigue abierta la versión anterior.

Algunos cambios no se pueden hacer así, y el programa se abre de nuevo: los de `molly` o de otra función que está a medio ejecutar, los que agregan o quitan campos de un `struct`, y los del código en C. Por eso conviene que el ciclo del juego sea corto y llame a otras funciones.

## Funciones incluidas

| Función | Resultado |
|---|---|
| `print(x)` | Muestra cualquier valor |
| `input()`, `input("Nombre: ")` | Lee una línea: `text?`, `none` si no hay más |
| `len(x)` | Letras de un texto, o elementos de una lista o diccionario |
| `max(a, b)`, `min(a, b)`, `abs(n)` | Con `int` o `float` |
| `int(x)` | De `text` o `float` a `int?`, o de `byte` a `int` |
| `float(x)` | De `int` o `float32` a `float`, o de `text` a `float?` |
| `float32(x)`, `byte(n)` | A esos tipos; `byte` detiene el programa si no cabe |

**Textos:** `.contains(t)` `.starts_with(t)` `.ends_with(t)` `.trim()` `.replace(a, b)` `.split(sep)` `.chars()` `.slice(desde, hasta)` `.index_of(t)` `.upper()` `.lower()` `.repeat(n)` `.lines()` `.words()` `.before(t)` `.after(t)` `.pad_left(n, letra)` `.pad_right(n, letra)` `.capitalized()` `.without_accents()`

`.codes()` entrega el número de cada letra y `.to_text()`, en una `list[int]`, hace lo contrario. `.bytes()` son sus bytes en UTF-8.

**Listas:** `.push(x)` `.pop()` `.remove(i)` `.contains(x)` `.slice(desde, hasta)` `.sorted()` `.join(sep)` `.insert(i, x)`

**Listas, con una función:** `.map(f)` `.filter(f)` `.each(f)` `.reduce(inicio, f)` `.find(f)` `.any(f)` `.all(f)` `.count(f)` `.sorted_by(f)` `.min_by(f)` `.max_by(f)`

**Más de listas:** `.first()` `.last()` `.index_of(x)` `.reversed()` `.sum()` `.take(n)` `.skip(n)` `.take_while(f)` `.skip_while(f)` `.distinct()` `.group_by(f)` `.partition(f)` `.flat_map(f)` `.zip_with(ys, f)` `.chunks(n)` `.windows(n)` `.average(f)`

`.sorted_by` ordena por lo que entrega la función: `jugadores.sorted_by((j) => j.vida)`.

**Diccionarios:** `d[clave]` `.contains(clave)` `.remove(clave)` `.keys()` `.values()`

`.pop()` y el `.remove()` de un diccionario entregan `none` si no había nada que quitar. `.sorted()` funciona con `int`, `float` y `text`, y `.join()` con `list[text]`.

En un texto, `{ }` inserta un valor. Las combinaciones especiales son `\n` `\t` `\r` `\"` `\\` `\{` `\}` y `\u{1F987}`.

## Escribe esto, no esto

| Vampire | No existe |
|---|---|
| `molly { }` | `fn main()` |
| `elif` | `else if` |
| `and`, `or`, `not` | `&&`, `\|\|`, `!` |
| `"total: {n}"` | `"total: " + n` |
| `len(xs)` | `xs.len()`, `xs.length` |
| `xs.push(x)` | `xs.append(x)` |
| `d[clave] ?? 0` | `d.get(clave, 0)` |
| `for k, v in d` | `for k in d`, `d.items()` |
| `(x) => x * 2` | `x => x * 2`, `lambda x: x * 2` |
| `xs.sorted_by((j) => j.vida)` | `xs.sort((a, b) => ...)` |
| `none` | `null`, `nil`, `None` |
| `for i in 0..10` | `for (i = 0; ...)`, `range(10)` |
| `Jugador(nombre: "Luna")` | `new Jugador("Luna")` |
| `Estado.Quieto` | `Quieto`, fuera de un `match` |
| `texto.chars()[0]` | `texto[0]` |
| `// comentario` | `# comentario` |

## Palabras reservadas

`molly` `let` `var` `fn` `return` `true` `false` `none` `import` `pub` `use` `test` `assert` `if` `elif` `else` `match` `for` `in` `while` `break` `continue` `struct` `enum` `self` `and` `or` `not` `try` `extern` `unsafe` `interface` `module` `defer` `yield`

`type`, `when`, `step`, `as`, `private` y `columns` solo significan algo en su lugar: también sirven como nombre.

`sisi`, `noir`, `rex` y `vampire` están guardadas para el futuro: todavía no hacen nada y no se pueden usar como nombre.
