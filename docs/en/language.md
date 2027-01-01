# The Vampire language

[Español](../es/lenguaje.md) · [Back to the start](../../README.md)

Everything the language has, with an example of each thing. You can copy any example into a file and run it. The compiler writes its messages in Spanish.

**Basics:** [A program](#a-program) · [Variables](#variables) · [Types](#types) · [Text](#text) · [Operators](#operators) · [Decisions](#decisions) · [Loops](#loops) · [Functions](#functions)
**Data:** [Lists](#lists) · [Dictionaries](#dictionaries) · [Tuples](#tuples) · [Structs](#structs) · [Enums and match](#enums-and-match) · [Interfaces](#interfaces) · [Values that may be missing](#values-that-may-be-missing) · [Things that can fail](#things-that-can-fail)
**More:** [Several files](#several-files) · [Permissions](#permissions) · [Functions as values](#functions-as-values) · [Generic functions](#generic-functions) · [Functions that pause](#functions-that-pause) · [Several things at once](#several-things-at-once) · [Code for each system](#code-for-each-system) · [Thousands of objects](#thousands-of-objects) · [Using C](#using-c) · [Tests](#tests) · [Quick reference](#quick-reference)

## A program

```vampire
---
use time
import random
---

// This is a comment.
molly {
    var dice = random.from_seed(int(time.now()) ?? 1)
    print("You rolled {dice.int(1, 6)}")
}
```

- The **header**, between two `---` lines, says what the program needs: `use` asks for permissions and `import` brings libraries. If you need neither, leave the header out.
- **`molly { }`** is where the program starts.
- Each instruction ends with its line. There are no semicolons.

## Variables

```vampire
molly {
    let name = "Luna"        // never changes
    var health = 100         // can change
    let speed: float = 2     // with its type written down
    health -= 10
    print("{name}: {health}, {speed}")
}
```

`let` is for values that stay the same and `var` for values that change. If you try to change a `let`, the compiler tells you.

Outside functions, `let` creates a constant that the whole file can use. There is no `var` there: what changes is created in `molly` and handed to the functions that need it.

```vampire
let GRAVITY = 9.8
let ENEMIES = ["bat", "wolf"]
```

## Types

| Type | Example | |
|---|---|---|
| `int` | `42`, `1_000_000`, `0xFF`, `0b1010` | Whole numbers |
| `float` | `3.14`, `1e-3` | Numbers with decimals |
| `text` | `"hello"` | |
| `bool` | `true`, `false` | |
| `list[int]` | `[1, 2, 3]` | Many values in order |
| `dict[text, int]` | `["Ana": 30]` | Values found by a key |
| `(int, text)` | `(1, "one")` | A few values together |
| `int?` | `5`, `none` | An `int`, or nothing |
| `int or Error` | | An `int`, or why it could not be made |
| `byte`, `float32` | | Take 1 and 4 bytes, for huge lists |
| `array[float, 16]` | `[0.0; 16]` | Always 16 values |

You rarely write types: the compiler works them out. They are required in the parameters and results of functions, and in the fields of a struct.

Numbers never mix by themselves. To add an `int` and a `float`, write `float(n)`. A number written directly, like `2`, does work as a `float`.

`type` gives a type another name: `type Map = list[list[int]]`.

## Text

```vampire
molly {
    let name = "Luna"
    let coins = 3
    print("{name} has {coins} coins")
    print("Next level: {coins * 100}")
    print("{if coins > 2 { "rich" } else { "poor" }}")
    print("Braces: \{ \}, a new line: \n, a bat: \u{1F987}")

    let letter = """
        Dear {name}:
          see you at the castle.
        """
    print(letter)
}
```

Inside a text, `{ }` inserts any value. Between `"""`, a text can take several lines, and the indentation of the last one is not counted.

## Operators

| | |
|---|---|
| Arithmetic | `+` `-` `*` `/` `%` |
| Comparison | `==` `!=` `<` `<=` `>` `>=` |
| Logic | `and` `or` `not` |
| If the value is missing | `??` |
| Bits | `&` `\|` `^` `~` `<<` `>>` |
| Change a variable | `=` `+=` `-=` `*=` `/=` `%=` `&=` `\|=` `^=` `<<=` `>>=` `??=` |

Between two `int`, `/` drops the decimals: `7 / 2` is `3`. `+` also joins texts and lists. A result that does not fit in an `int` stops the program instead of giving a wrong number.

## Decisions

```vampire
molly {
    let health = 40
    if health > 50 {
        print("fine")
    } elif health > 0 {
        print("in danger")
    } else {
        print("game over")
    }

    // `if` can also give a value.
    let state = if health > 50 { "fine" } else { "hurt" }
    print(state)
}
```

## Loops

```vampire
molly {
    for i in 0..3 { print(i) }                     // 0, 1 and 2
    for i in 1..=3 { print(i) }                    // 1, 2 and 3
    for i in 10..0 step -2 { print(i) }            // by twos, backwards
    for color in ["red", "blue"] { print(color) }
    for i, color in ["red", "blue"] { print("{i}: {color}") }

    var n = 3
    while n > 0 {
        n -= 1
        if n == 1 { continue }                     // go to the next turn
        if n == 0 { break }                        // leave the loop
    }

    rows: for y in 0..5 {                          // a loop with a name
        for x in 0..5 {
            if x == 3 { continue rows }
            if y == 2 { break rows }
        }
    }
}
```

## Functions

```vampire
fn add(a: int, b: int) -> int {
    return a + b
}

fn create(name: text, health: int = 100, boss: bool = false) -> text {
    return "{name} {health} {boss}"
}

molly {
    print(add(2, 3))
    print(create("wolf"))                     // uses the default values
    print(create("vampire", boss: true))      // says which value it is
}
```

`defer` leaves something for when the function ends, no matter where it ends:

```vampire
fn play(quick: bool) {
    print("open")
    defer print("close")
    if quick { return }
    print("play")
}

molly { play(true) }
```

## Lists

```vampire
struct Player {
    name: text
    score: int
}

molly {
    var bag = ["lamp", "rope"]
    bag.push("key")
    print("{len(bag)} things, the first is {bag[0]}")

    let players = [Player(name: "Ana", score: 7), Player(name: "Leo", score: 12)]
    let best = players.sorted_by((p) => -p.score)
    print(best.map((p) => p.name).join(", "))
    print(players.filter((p) => p.score > 10))
}
```

Copying a list, a dictionary or a struct always gives an independent value: changing the copy never changes the original. Reading a position that does not exist stops the program with a clear message.

[Everything a list can do](#quick-reference).

## Dictionaries

```vampire
molly {
    var ages = ["Ana": 30, "Luna": 25]
    ages["Leo"] = 41                     // adds or replaces
    print(ages["Ana"] ?? 0)              // the key may be missing, so it gives `int?`
    ages["Leo"] += 1                     // to change it, the key has to exist
    ages.remove("Ana")
    for name, age in ages { print("{name}: {age}") }

    var groups: dict[text, list[text]] = []     // empty, with its type
    groups["friends"] = ["Leo"]
    print(groups)
}
```

They keep the order in which the keys were added. A key can be an `int`, a `text`, a `bool`, or a struct, enum or list made of them. A `float` cannot, because it gets rounded.

## Tuples

```vampire
fn divide(a: int, b: int) -> (int, int) {
    return (a / b, a % b)
}

molly {
    let (times, rest) = divide(17, 5)
    print("{times}, and {rest} left")
    var (a, b) = (1, 2)
    (a, b) = (b, a)                      // swaps them
    print("{a} {b}")
}
```

Its parts can also be read with `.0` and `.1`.

## Structs

A struct groups data that belongs together, and the functions that work with it.

```vampire
struct Player {
    name: text
    x: float = 0                  // its value if none is given
    bag: list[text] = []

    // `self` reads the object.
    fn describe(self) -> text {
        return "{self.name} at {self.x}"
    }

    // `var self` can change it.
    fn move(var self, step: float) {
        self.x += step
    }

    // Without `self` it belongs to the type.
    fn hero() -> Player { return Player(name: "Luna") }
}

molly {
    var p = Player.hero()
    p.move(2.5)
    p.bag.push("lamp")
    print(p.describe())
    let {name, x} = p             // takes out two fields
    print("{name} {x}")
}
```

`private` before a field or a function hides it from other files.

If a struct has a function called `add`, it works with `+`. The same goes for `sub`, `mul`, `div`, `rem` and `neg`. With `get` and `set` it works with `[ ]`.

```vampire
struct Money {
    coins: int
    fn add(self, other: Money) -> Money { return Money(coins: self.coins + other.coins) }
}

molly { print(Money(coins: 100) + Money(coins: 50)) }
```

## Enums and match

An enum is a value that can be one of several options. Each option can carry its own data.

```vampire
enum State {
    Idle
    Walking(speed: float)
}

fn describe(s: State) -> text {
    match s {
        Idle: return "waits"
        Walking(v): return "walks at {v}"
    }
}

fn prize(points: int, extra: bool) -> text {
    return match points {
        0, 1: "nothing"
        2..=9: "bronze"
        10..100 if extra: "gold"
        10..100: "silver"
        else: "everything"
    }
}

molly {
    print(describe(State.Walking(1.5)))
    print(prize(20, true))
}
```

`match` makes you cover every case. If you add an option to the enum, the compiler shows every place where it is missing. An enum can also have functions, like a struct.

## Interfaces

An interface says what a value knows how to do, so one list can hold different types. Any struct or enum that has those functions fits, without announcing it.

```vampire
interface Enemy {
    fn shout(self) -> text
    fn hit(var self, damage: int)
}

struct Wolf {
    health: int = 10
    fn shout(self) -> text { return "awoo {self.health}" }
    fn hit(var self, damage: int) { self.health -= damage }
}

struct Rock {
    fn shout(self) -> text { return "..." }
    fn hit(var self, damage: int) { }
}

molly {
    var all: list[Enemy] = [Wolf(), Rock()]
    all[0].hit(3)
    for e in all { print(e.shout()) }
    if let wolf = Wolf.from(all[0]) { print(wolf.health) }
}
```

`Wolf.from(value)` gives back what is inside, or `none` if it is something else.

## Values that may be missing

There are no surprise null values. A type with `?` may be empty, and Vampire asks you to check before using it.

```vampire
fn find(names: list[text], letter: text) -> text? {
    for n in names {
        if n.starts_with(letter) { return n }
    }
    return none
}

molly {
    let names = ["Ana", "Luna"]
    if let n = find(names, "L") { print("Found {n}") }
    print(find(names, "Z") ?? "nobody")
    print(find(names, "A")?.upper())       // goes on only if there is a value
}
```

## Things that can fail

A function that can fail says so in its type, with `or Error`.

```vampire
fn divide(a: int, b: int) -> int or Error {
    if b == 0 { return Error("cannot divide by zero") }
    return a / b
}

fn half(a: int, b: int) -> int or Error {
    return try divide(a, b) / 2           // if it fails, hands the error to its caller
}

molly {
    print(divide(1, 0) ?? -1)             // another value if it fails
    if let e = half(1, 0).error() { print("Failed: {e.message}") }
    print(try half(8, 2))                 // in `molly`, an error closes the program
}
```

Vampire does not let you ignore a result that may be an error. If there is nothing to return, write `-> none or Error`. `panic("message")` stops the program right away, for things that should never happen.

An error can carry your own data:

```vampire
struct NoMana {
    missing: int
    fn message(self) -> text { return "{self.missing} mana missing" }
}

fn cast(mana: int) -> int or Error {
    if mana < 5 { return Error(NoMana(missing: 5 - mana)) }
    return mana - 5
}

molly {
    if let e = cast(2).error() {
        if let n = NoMana.from(e) { print(n.missing) }
    }
}
```

## Several files

`import shop` loads `shop.vamp`, from the same folder. You can use what that file marks with `pub`: `shop.price(3)`, `shop.Product(...)`.

```vampire
pub struct Product {
    name: text
    price: int
}

pub fn price(amount: int) -> int { return amount * base() }

fn base() -> int { return 100 }          // only for this file
```

`import shop as s` gives it another name. Inside one file, `module` groups code the same way:

```vampire
module physics {
    pub let GRAVITY = 10
    pub fn fall(seconds: int) -> int { return GRAVITY * seconds }
}

molly { print(physics.fall(3)) }
```

## Permissions

The header shows what a program can do. Without `use files`, it cannot touch a file, and the compiler rejects it. If a library needs a permission, whoever imports it must declare it too.

| Permission | What it allows |
|---|---|
| `files` | `files.read(path)` `files.write(path, content)` `files.exists(path)`, and `append` `delete` `copy` `move` `list` `make_folder` `is_folder` `size` `modified` `read_bytes` `write_bytes` |
| `time` | `time.now()`, in seconds; `time.wait(seconds)`; `time.zone()` |
| `net` | Use the internet |
| `args` | `args.list()`: what was written after the name of the program |
| `programs` | Open other programs |
| `c` | Use code written in C |

```vampire
---
use files
---

molly {
    try files.write("score.txt", "120")
    print(try files.read("score.txt"))
}
```

The compiler checks the permissions; the operating system does not enforce them while the program runs.

## Functions as values

A function can be stored, passed to another one, or written in place with `(x) => ...`.

```vampire
fn repeat(times: int, action: fn(int)) {
    for i in 0..times { action(i) }
}

fn adder(n: int) -> fn(int) -> int {
    return (x) => x + n
}

molly {
    repeat(3, (i) => print("turn {i}"))
    print(adder(10)(5))
    let rank = (points: int) => {
        if points == 0 { return "out" }
        return "in"
    }
    print([30, 0].map(rank))
}
```

It keeps a copy of the outside variables it uses, so it cannot change them.

## Generic functions

`[T]` leaves a type to be chosen. Vampire works it out in each call.

```vampire
fn last[T](xs: list[T]) -> T? {
    if len(xs) == 0 { return none }
    return xs[len(xs) - 1]
}

fn larger[T: order](a: T, b: T) -> T {
    return if a > b { a } else { b }
}

struct Stack[T] {
    items: list[T] = []
    fn put(var self, x: T) { self.items.push(x) }
}

molly {
    print(last(["a", "b"]))
    print(larger(3, 8))
    var numbers: Stack[int] = Stack()
    numbers.put(4)
    print(numbers)
}
```

A `T` can be copied, shown and compared with `==`. For more, ask for it: `[T: order]` to sort, `[T: number]` to calculate, `[T: key]` to use it as a dictionary key.

## Functions that pause

With `yield`, a function gives its values one at a time and waits until the next one is asked for. It is handy for cutscenes and for things that happen over time.

```vampire
fn scene(name: text) -> fn() -> text? {
    yield "{name} opens the door"
    for i in 0..2 { yield "..." }
    yield "a bat flies out"
}

molly {
    let next = scene("Luna")
    print(next() ?? "end")            // one
    for step in next { print(step) }  // or all that are left
}
```

The `coroutine` library runs many of them and knows how to wait seconds.

## Several things at once

`parallel` does work on other processor cores while the program goes on.

```vampire
---
import parallel
---

fn build_world(size: int) -> list[int] {
    var world: list[int] = []
    for i in 0..size { world.push(i % 7) }
    return world
}

molly {
    let world = parallel.start(() => build_world(100_000))
    // The game can keep drawing here.
    if let w = world.get() { print("ready: {len(w)}") }
    print(len(world.wait()))                       // waits until it is done
    print(parallel.map([1, 2, 3], (n) => n * n))   // splits a list between cores
}
```

Each task works on its own copy of the data, so two tasks can never get in each other's way. The window, the drawings and the sound belong to the main program and cannot be used inside a task.

## Code for each system

`when` chooses code while compiling, inside or outside functions. You can use `windows`, `linux`, `macos`, `web`, `android`, `ios`, `debug`, `release` and `test`.

```vampire
molly {
    when debug { print("only while developing") }
    when android or ios { print("on a phone") } else { print("somewhere else") }
}
```

## Thousands of objects

`struct Bullets columns Bullet` stores each field of `Bullet` in its own list. Going through one field of thousands of objects is much faster this way.

```vampire
struct Bullet {
    x: float
    y: float
}

struct Bullets columns Bullet

molly {
    var bullets = Bullets()
    bullets.push(Bullet(x: 1, y: 2))
    for i in 0..bullets.count() { bullets.x[i] += 0.5 }
    print(bullets[0])
}
```

It also has `.remove(i)`, `.clear()`, and `.swap_remove(i)`, which is faster but changes the order.

## Using C

`extern` declares functions from a C library, or from a `.c` file next to yours.

```vampire
---
use c
---

extern "m" {
    fn cbrt(x: float) -> float
}

fn cube_root(x: float) -> float {
    unsafe { return cbrt(x) }
}

molly { print(cube_root(27)) }
```

- `use c` warns that the program uses C, which can do anything.
- Those functions are only called inside `unsafe { }`, because Vampire cannot prevent memory errors there. It is best to wrap them in a normal function, as above.
- `extern "mine.c", "m" { }` uses several at once. Vampire compiles the `.c` for you.

| In `extern` | In C |
|---|---|
| `int`, `i8` to `i64`, `u8` to `u64` | `int64_t`, `int8_t`... |
| `float`, `f32` | `double`, `float` |
| `bool` | `bool` |
| `text`, `text?` | `const char *`; C gets a copy that lasts for that call |
| `pointer`, `pointer?` | `void *`; a null pointer arrives as `none` |
| `list[int]`, `list[float]`, `list[float32]`, `list[byte]` | The data and its length: `const int64_t *, int64_t`... |
| `fn(int) -> bool` | `bool (*)(void *, int64_t), void *`; only during that call |

## Tests

```vampire
fn double(n: int) -> int { return n * 2 }

test "double of a number" {
    assert double(4) == 8
}
```

`vampire test` runs them. If an `assert` fails, it shows both values.

## Quick reference

**Always available**

| | |
|---|---|
| `print(x)` | Shows any value |
| `input("Name: ")` | Reads a line. Gives `none` if there are no more |
| `len(x)` | Letters of a text, or items of a list or dictionary |
| `max(a, b)` `min(a, b)` `abs(n)` | |
| `int(x)` `float(x)` | Convert. From `text`, or from `float` to `int`, they may give `none` |
| `byte(n)` `float32(x)` | To those types |

**Text:** `.contains(t)` `.starts_with(t)` `.ends_with(t)` `.trim()` `.trim_start()` `.trim_end()` `.replace(a, b)` `.split(sep)` `.chars()` `.slice(from, to)` `.index_of(t)` `.upper()` `.lower()` `.repeat(n)` `.lines()` `.words()` `.before(t)` `.after(t)` `.pad_left(n, letter)` `.pad_right(n, letter)` `.capitalized()` `.without_accents()` `.codes()` `.bytes()` `.byte_at(i)` `.byte_slice(from, to)` `.byte_count()` `.byte_index_of(t)`

**Lists:** `.push(x)` `.pop()` `.insert(i, x)` `.remove(i)` `.contains(x)` `.index_of(x)` `.slice(from, to)` `.first()` `.last()` `.take(n)` `.skip(n)` `.sorted()` `.reversed()` `.distinct()` `.sum()` `.join(sep)` `.chunks(n)` `.windows(n)`

**Lists, with a function:** `.map(f)` `.filter(f)` `.each(f)` `.reduce(start, f)` `.find(f)` `.any(f)` `.all(f)` `.count(f)` `.sorted_by(f)` `.min_by(f)` `.max_by(f)` `.group_by(f)` `.partition(f)` `.flat_map(f)` `.take_while(f)` `.skip_while(f)` `.zip_with(ys, f)` `.average(f)`

**Dictionaries:** `d[key]` `.contains(key)` `.remove(key)` `.keys()` `.values()`

**If you come from another language**

| Vampire | Instead of |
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
| `Player(name: "Luna")` | `new Player("Luna")` |
| `text.chars()[0]` | `text[0]` |

**Words you cannot use as names:** `molly` `let` `var` `fn` `return` `true` `false` `none` `import` `pub` `use` `test` `assert` `if` `elif` `else` `match` `for` `in` `while` `break` `continue` `struct` `enum` `self` `and` `or` `not` `try` `extern` `unsafe` `interface` `module` `defer` `yield` `sisi` `noir` `rex` `vampire`
