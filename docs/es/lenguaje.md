# El lenguaje Vampire

[English](../en/language.md) · [Volver al comienzo](../../README.es.md)

Todo lo que tiene el lenguaje, con un ejemplo de cada cosa. Puedes copiar cualquiera a un archivo y ejecutarlo.

**Lo básico:** [Un programa](#un-programa) · [Variables](#variables) · [Tipos](#tipos) · [Textos](#textos) · [Operadores](#operadores) · [Decisiones](#decisiones) · [Ciclos](#ciclos) · [Funciones](#funciones)
**Datos:** [Listas](#listas) · [Diccionarios](#diccionarios) · [Tuplas](#tuplas) · [Structs](#structs) · [Enums y match](#enums-y-match) · [Interfaces](#interfaces) · [Valores que pueden faltar](#valores-que-pueden-faltar) · [Cosas que pueden fallar](#cosas-que-pueden-fallar)
**Más:** [Varios archivos](#varios-archivos) · [Permisos](#permisos) · [Funciones como valores](#funciones-como-valores) · [Funciones para varios tipos](#funciones-para-varios-tipos) · [Funciones que se pausan](#funciones-que-se-pausan) · [Varias cosas a la vez](#varias-cosas-a-la-vez) · [Código para cada sistema](#código-para-cada-sistema) · [Miles de objetos](#miles-de-objetos) · [Usar C](#usar-c) · [Pruebas](#pruebas) · [Resumen](#resumen)

## Un programa

```vampire
---
use time
import random
---

// Esto es un comentario.
molly {
    var dado = random.from_seed(int(time.now()) ?? 1)
    print("Salió un {dado.int(1, 6)}")
}
```

- La **cabecera**, entre dos líneas `---`, dice qué necesita el programa: `use` pide permisos e `import` trae bibliotecas. Si no necesitas nada, no la pongas.
- **`molly { }`** es donde empieza el programa.
- Cada instrucción termina con su línea. No hay punto y coma.

## Variables

```vampire
molly {
    let nombre = "Luna"       // no cambia nunca
    var vida = 100            // puede cambiar
    let velocidad: float = 2  // con su tipo escrito
    vida -= 10
    print("{nombre}: {vida}, {velocidad}")
}
```

`let` es para lo que se queda igual y `var` para lo que cambia. Si intentas cambiar un `let`, el compilador te avisa.

Fuera de las funciones, `let` crea un valor fijo que se puede usar en todo el archivo. Ahí no existe `var`: lo que cambia se crea en `molly` y se le pasa a las funciones que lo necesitan.

```vampire
let GRAVEDAD = 9.8
let ENEMIGOS = ["murciélago", "lobo"]
```

## Tipos

| Tipo | Ejemplo | |
|---|---|---|
| `int` | `42`, `1_000_000`, `0xFF`, `0b1010` | Números enteros |
| `float` | `3.14`, `1e-3` | Números con decimales |
| `text` | `"hola"` | Textos |
| `bool` | `true`, `false` | Verdadero o falso |
| `list[int]` | `[1, 2, 3]` | Muchos valores en orden |
| `dict[text, int]` | `["Ana": 30]` | Valores que se buscan por su clave |
| `(int, text)` | `(1, "uno")` | Unos pocos valores juntos |
| `int?` | `5`, `none` | Un `int`, o nada |
| `int or Error` | | Un `int`, o por qué no se pudo |
| `byte`, `float32` | | Ocupan 1 y 4 bytes, para listas enormes |
| `array[float, 16]` | `[0.0; 16]` | Siempre 16 valores |

Casi nunca hay que escribirlos: el compilador los deduce. Solo son obligatorios en los parámetros y resultados de las funciones, y en los campos de un struct.

Los números no se mezclan solos. Para sumar un `int` y un `float`, escribe `float(n)`. Un número escrito directamente, como `2`, sí sirve como `float`.

`type` le pone otro nombre a un tipo: `type Mapa = list[list[int]]`.

## Textos

```vampire
molly {
    let nombre = "Luna"
    let monedas = 3
    print("{nombre} tiene {monedas} monedas")
    print("Próximo nivel: {monedas * 100}")
    print("{if monedas > 2 { "rica" } else { "pobre" }}")
    print("Llaves: \{ \}, otra línea: \n, un murciélago: \u{1F987}")

    let carta = """
        Querida {nombre}:
          nos vemos en el castillo.
        """
    print(carta)
}
```

Dentro de un texto, `{ }` pone cualquier valor. Entre `"""`, un texto puede ocupar varias líneas, y no se cuenta el margen de la última.

## Operadores

| | |
|---|---|
| Cálculo | `+` `-` `*` `/` `%` |
| Comparación | `==` `!=` `<` `<=` `>` `>=` |
| Lógica | `and` `or` `not` |
| Si falta el valor | `??` |
| Bits | `&` `\|` `^` `~` `<<` `>>` |
| Cambiar una variable | `=` `+=` `-=` `*=` `/=` `%=` `&=` `\|=` `^=` `<<=` `>>=` `??=` |

Entre dos `int`, `/` descarta los decimales: `7 / 2` es `3`. `+` también une textos y listas. Si un resultado no cabe en un `int`, el programa se detiene en vez de dar un número equivocado.

## Decisiones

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

    // `if` también puede entregar un valor.
    let estado = if vida > 50 { "bien" } else { "herido" }
    print(estado)
}
```

## Ciclos

```vampire
molly {
    for i in 0..3 { print(i) }                       // 0, 1 y 2
    for i in 1..=3 { print(i) }                      // 1, 2 y 3
    for i in 10..0 step -2 { print(i) }              // de a dos, hacia atrás
    for color in ["rojo", "azul"] { print(color) }
    for i, color in ["rojo", "azul"] { print("{i}: {color}") }

    var n = 3
    while n > 0 {
        n -= 1
        if n == 1 { continue }                       // pasa a la próxima vuelta
        if n == 0 { break }                          // sale del ciclo
    }

    filas: for y in 0..5 {                           // un ciclo con nombre
        for x in 0..5 {
            if x == 3 { continue filas }
            if y == 2 { break filas }
        }
    }
}
```

## Funciones

```vampire
fn sumar(a: int, b: int) -> int {
    return a + b
}

fn crear(nombre: text, vida: int = 100, jefe: bool = false) -> text {
    return "{nombre} {vida} {jefe}"
}

molly {
    print(sumar(2, 3))
    print(crear("lobo"))                      // usa los valores que ya tiene
    print(crear("vampiro", jefe: true))       // dice cuál es
}
```

`defer` deja algo para cuando termine la función, salga por donde salga:

```vampire
fn jugar(rapido: bool) {
    print("abre")
    defer print("cierra")
    if rapido { return }
    print("juega")
}

molly { jugar(true) }
```

## Listas

```vampire
struct Jugador {
    nombre: text
    puntos: int
}

molly {
    var bolsa = ["linterna", "cuerda"]
    bolsa.push("llave")
    print("{len(bolsa)} cosas, la primera es {bolsa[0]}")

    let todos = [Jugador(nombre: "Ana", puntos: 7), Jugador(nombre: "Leo", puntos: 12)]
    let mejores = todos.sorted_by((j) => -j.puntos)
    print(mejores.map((j) => j.nombre).join(", "))
    print(todos.filter((j) => j.puntos > 10))
}
```

Copiar una lista, un diccionario o un struct siempre da un valor aparte: cambiar la copia no cambia el original. Leer una posición que no existe detiene el programa con un mensaje claro.

[Todo lo que sabe hacer una lista](#resumen).

## Diccionarios

```vampire
molly {
    var edades = ["Ana": 30, "Luna": 25]
    edades["Leo"] = 41                   // agrega o reemplaza
    print(edades["Ana"] ?? 0)            // la clave puede faltar: entrega un `int?`
    edades["Leo"] += 1                   // para cambiarlo, la clave tiene que existir
    edades.remove("Ana")
    for nombre, edad in edades { print("{nombre}: {edad}") }

    var grupos: dict[text, list[text]] = []     // vacío, con su tipo
    grupos["amigos"] = ["Leo"]
    print(grupos)
}
```

Conservan el orden en que se agregaron las claves. Sirven como clave un `int`, un `text`, un `bool`, y los structs, enums y listas hechos con ellos. Un `float` no, porque se redondea.

## Tuplas

```vampire
fn dividir(a: int, b: int) -> (int, int) {
    return (a / b, a % b)
}

molly {
    let (veces, resto) = dividir(17, 5)
    print("{veces}, y sobran {resto}")
    var (a, b) = (1, 2)
    (a, b) = (b, a)                      // los intercambia
    print("{a} {b}")
}
```

Sus partes también se leen con `.0` y `.1`.

## Structs

Un struct junta datos que van juntos, y las funciones que trabajan con ellos.

```vampire
struct Jugador {
    nombre: text
    x: float = 0                  // lo que vale si no se dice
    bolsa: list[text] = []

    // `self` lee el objeto.
    fn describir(self) -> text {
        return "{self.nombre} en {self.x}"
    }

    // `var self` lo puede cambiar.
    fn mover(var self, paso: float) {
        self.x += paso
    }

    // Sin `self` es del tipo.
    fn heroina() -> Jugador { return Jugador(nombre: "Luna") }
}

molly {
    var j = Jugador.heroina()
    j.mover(2.5)
    j.bolsa.push("linterna")
    print(j.describir())
    let {nombre, x} = j           // saca dos campos
    print("{nombre} {x}")
}
```

`private` delante de un campo o de una función lo esconde de los demás archivos.

Si un struct tiene una función llamada `add`, funciona con `+`. Lo mismo `sub`, `mul`, `div`, `rem` y `neg`. Con `get` y `set` funciona con `[ ]`.

```vampire
struct Dinero {
    pesos: int
    fn add(self, otro: Dinero) -> Dinero { return Dinero(pesos: self.pesos + otro.pesos) }
}

molly { print(Dinero(pesos: 100) + Dinero(pesos: 50)) }
```

## Enums y match

Un enum es un valor que puede ser una de varias opciones. Cada opción puede llevar sus propios datos.

```vampire
enum Estado {
    Quieto
    Caminando(velocidad: float)
}

fn describir(e: Estado) -> text {
    match e {
        Quieto: return "espera"
        Caminando(v): return "camina a {v}"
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
    print(describir(Estado.Caminando(1.5)))
    print(premio(20, true))
}
```

`match` obliga a cubrir todos los casos. Si agregas una opción al enum, el compilador te muestra cada lugar donde falta. Un enum también puede tener funciones, como un struct.

## Interfaces

Una interface dice qué sabe hacer un valor, y así una misma lista puede llevar tipos distintos. Sirve cualquier struct o enum que tenga esas funciones, sin avisarlo.

```vampire
interface Enemigo {
    fn grito(self) -> text
    fn golpear(var self, golpe: int)
}

struct Lobo {
    vida: int = 10
    fn grito(self) -> text { return "auuu {self.vida}" }
    fn golpear(var self, golpe: int) { self.vida -= golpe }
}

struct Piedra {
    fn grito(self) -> text { return "..." }
    fn golpear(var self, golpe: int) { }
}

molly {
    var todos: list[Enemigo] = [Lobo(), Piedra()]
    todos[0].golpear(3)
    for e in todos { print(e.grito()) }
    if let lobo = Lobo.from(todos[0]) { print(lobo.vida) }
}
```

`Lobo.from(valor)` recupera lo que hay adentro, o `none` si es otra cosa.

## Valores que pueden faltar

No hay valores nulos por sorpresa. Un tipo con `?` puede estar vacío, y Vampire te pide revisarlo antes de usarlo.

```vampire
fn buscar(nombres: list[text], letra: text) -> text? {
    for n in nombres {
        if n.starts_with(letra) { return n }
    }
    return none
}

molly {
    let nombres = ["Ana", "Luna"]
    if let n = buscar(nombres, "L") { print("Encontré a {n}") }
    print(buscar(nombres, "Z") ?? "nadie")
    print(buscar(nombres, "A")?.upper())     // sigue solo si hay un valor
}
```

## Cosas que pueden fallar

Una función que puede fallar lo dice en su tipo, con `or Error`.

```vampire
fn dividir(a: int, b: int) -> int or Error {
    if b == 0 { return Error("no se puede dividir por cero") }
    return a / b
}

fn mitad_de(a: int, b: int) -> int or Error {
    return try dividir(a, b) / 2          // si falla, le pasa el error a quien llamó
}

molly {
    print(dividir(1, 0) ?? -1)            // otro valor si falla
    if let e = mitad_de(1, 0).error() { print("Falló: {e.message}") }
    print(try mitad_de(8, 2))             // en `molly`, un error cierra el programa
}
```

Vampire no deja ignorar un resultado que puede ser un error. Si no hay nada que entregar, se escribe `-> none or Error`. `panic("mensaje")` detiene el programa ahí mismo, para lo que nunca debería pasar.

Un error puede llevar tus propios datos:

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
        if let s = SinMana.from(e) { print(s.falta) }
    }
}
```

## Varios archivos

`import tienda` carga `tienda.vamp`, de la misma carpeta. Se puede usar lo que ese archivo marca con `pub`: `tienda.precio(3)`, `tienda.Producto(...)`.

```vampire
pub struct Producto {
    nombre: text
    precio: int
}

pub fn precio(cantidad: int) -> int { return cantidad * base() }

fn base() -> int { return 100 }          // solo para este archivo
```

`import tienda as t` le pone otro nombre. Dentro de un archivo, `module` agrupa código de la misma forma:

```vampire
module fisica {
    pub let GRAVEDAD = 10
    pub fn caer(segundos: int) -> int { return GRAVEDAD * segundos }
}

molly { print(fisica.caer(3)) }
```

## Permisos

La cabecera muestra qué puede hacer un programa. Sin `use files` no puede tocar un archivo, y el compilador lo rechaza. Si una biblioteca necesita un permiso, quien la importa también lo tiene que declarar.

| Permiso | Qué permite |
|---|---|
| `files` | `files.read(ruta)` `files.write(ruta, contenido)` `files.exists(ruta)`, y `append` `delete` `copy` `move` `list` `make_folder` `is_folder` `size` `modified` `read_bytes` `write_bytes` |
| `time` | `time.now()`, en segundos; `time.wait(segundos)`; `time.zone()` |
| `net` | Usar internet |
| `args` | `args.list()`: lo que se escribió después del nombre del programa |
| `programs` | Abrir otros programas |
| `c` | Usar código escrito en C |

```vampire
---
use files
---

molly {
    try files.write("puntaje.txt", "120")
    print(try files.read("puntaje.txt"))
}
```

Los permisos los revisa el compilador; el sistema operativo no los vigila mientras el programa corre.

## Funciones como valores

Una función se puede guardar, pasar a otra, o escribir ahí mismo con `(x) => ...`.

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
    let clasificar = (puntos: int) => {
        if puntos == 0 { return "fuera" }
        return "en juego"
    }
    print([30, 0].map(clasificar))
}
```

Guarda una copia de las variables de afuera que usa, así que no las puede cambiar.

## Funciones para varios tipos

`[T]` deja un tipo por elegir. Vampire lo averigua en cada llamada.

```vampire
fn ultimo[T](xs: list[T]) -> T? {
    if len(xs) == 0 { return none }
    return xs[len(xs) - 1]
}

fn mayor[T: order](a: T, b: T) -> T {
    return if a > b { a } else { b }
}

struct Pila[T] {
    cosas: list[T] = []
    fn poner(var self, x: T) { self.cosas.push(x) }
}

molly {
    print(ultimo(["a", "b"]))
    print(mayor(3, 8))
    var numeros: Pila[int] = Pila()
    numeros.poner(4)
    print(numeros)
}
```

Un `T` se puede copiar, mostrar y comparar con `==`. Para algo más hay que pedirlo: `[T: order]` para ordenar, `[T: number]` para calcular, `[T: key]` para usarlo como clave de un diccionario.

## Funciones que se pausan

Con `yield`, una función entrega sus valores de a uno y espera hasta que le pidan el siguiente. Sirve para escenas y para lo que pasa de a poco.

```vampire
fn escena(nombre: text) -> fn() -> text? {
    yield "{nombre} abre la puerta"
    for i in 0..2 { yield "..." }
    yield "sale un murciélago"
}

molly {
    let sigue = escena("Luna")
    print(sigue() ?? "fin")            // uno
    for paso in sigue { print(paso) }  // o todos los que quedan
}
```

La biblioteca `coroutine` maneja muchas a la vez y sabe esperar segundos.

## Varias cosas a la vez

`parallel` trabaja en otros núcleos del procesador mientras el programa sigue.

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
    print(parallel.map([1, 2, 3], (n) => n * n))   // reparte una lista entre los núcleos
}
```

Cada tarea trabaja con su propia copia de los datos, así que dos tareas nunca se estorban. La ventana, los dibujos y el sonido son del programa principal y no se pueden usar dentro de una tarea.

## Código para cada sistema

`when` elige código al compilar, dentro o fuera de las funciones. Sirven `windows`, `linux`, `macos`, `web`, `android`, `ios`, `debug`, `release` y `test`.

```vampire
molly {
    when debug { print("solo mientras lo desarrollas") }
    when android or ios { print("en un teléfono") } else { print("en otro lado") }
}
```

## Miles de objetos

`struct Balas columns Bala` guarda cada campo de `Bala` en su propia lista. Así, recorrer un campo de miles de objetos es mucho más rápido.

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

También tiene `.remove(i)`, `.clear()`, y `.swap_remove(i)`, que es más rápido pero cambia el orden.

## Usar C

`extern` declara funciones de una biblioteca en C, o de un archivo `.c` junto al tuyo.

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
- Esas funciones solo se llaman dentro de `unsafe { }`, porque ahí Vampire no puede evitar errores de memoria. Conviene envolverlas en una función normal, como en el ejemplo.
- `extern "mio.c", "m" { }` usa varios a la vez. Vampire compila el `.c` por ti.

| En `extern` | En C |
|---|---|
| `int`, `i8` a `i64`, `u8` a `u64` | `int64_t`, `int8_t`... |
| `float`, `f32` | `double`, `float` |
| `bool` | `bool` |
| `text`, `text?` | `const char *`; C recibe una copia que dura esa llamada |
| `pointer`, `pointer?` | `void *`; un puntero nulo llega como `none` |
| `list[int]`, `list[float]`, `list[float32]`, `list[byte]` | Los datos y su largo: `const int64_t *, int64_t`... |
| `fn(int) -> bool` | `bool (*)(void *, int64_t), void *`; solo durante esa llamada |

## Pruebas

```vampire
fn doble(n: int) -> int { return n * 2 }

test "doble de un número" {
    assert doble(4) == 8
}
```

Se corren con `vampire test`. Si un `assert` falla, muestra los dos valores.

## Resumen

**Siempre disponible**

| | |
|---|---|
| `print(x)` | Muestra cualquier valor |
| `input("Nombre: ")` | Lee una línea. Entrega `none` si no hay más |
| `len(x)` | Letras de un texto, o cosas de una lista o diccionario |
| `max(a, b)` `min(a, b)` `abs(n)` | El mayor, el menor y el valor sin signo |
| `int(x)` `float(x)` | Convierten. Desde un `text`, o de `float` a `int`, pueden entregar `none` |
| `byte(n)` `float32(x)` | A esos tipos |

**Textos:** `.contains(t)` `.starts_with(t)` `.ends_with(t)` `.trim()` `.trim_start()` `.trim_end()` `.replace(a, b)` `.split(sep)` `.chars()` `.slice(desde, hasta)` `.index_of(t)` `.upper()` `.lower()` `.repeat(n)` `.lines()` `.words()` `.before(t)` `.after(t)` `.pad_left(n, letra)` `.pad_right(n, letra)` `.capitalized()` `.without_accents()` `.codes()` `.bytes()` `.byte_at(i)` `.byte_slice(desde, hasta)` `.byte_count()` `.byte_index_of(t)`

**Listas:** `.push(x)` `.pop()` `.insert(i, x)` `.remove(i)` `.contains(x)` `.index_of(x)` `.slice(desde, hasta)` `.first()` `.last()` `.take(n)` `.skip(n)` `.sorted()` `.reversed()` `.distinct()` `.sum()` `.join(sep)` `.chunks(n)` `.windows(n)`

**Listas, con una función:** `.map(f)` `.filter(f)` `.each(f)` `.reduce(inicio, f)` `.find(f)` `.any(f)` `.all(f)` `.count(f)` `.sorted_by(f)` `.min_by(f)` `.max_by(f)` `.group_by(f)` `.partition(f)` `.flat_map(f)` `.take_while(f)` `.skip_while(f)` `.zip_with(ys, f)` `.average(f)`

**Diccionarios:** `d[clave]` `.contains(clave)` `.remove(clave)` `.keys()` `.values()`

**Si vienes de otro lenguaje**

| Vampire | En vez de |
|---|---|
| `molly { }` | `fn main()` |
| `elif` | `else if` |
| `and`, `or`, `not` | `&&`, `\|\|`, `!` |
| `none` | `null`, `nil`, `None` |
| `"total: {n}"` | `"total: " + n` |
| `len(xs)` | `xs.length` |
| `xs.push(x)` | `xs.append(x)` |
| `(x) => x * 2` | `lambda x: x * 2` |
| `for i in 0..10` | `for (i = 0; i < 10; i++)` |
| `Jugador(nombre: "Luna")` | `new Jugador("Luna")` |
| `texto.chars()[0]` | `texto[0]` |

**Palabras que no sirven como nombre:** `molly` `let` `var` `fn` `return` `true` `false` `none` `import` `pub` `use` `test` `assert` `if` `elif` `else` `match` `for` `in` `while` `break` `continue` `struct` `enum` `self` `and` `or` `not` `try` `extern` `unsafe` `interface` `module` `defer` `yield` `sisi` `noir` `rex` `vampire`
