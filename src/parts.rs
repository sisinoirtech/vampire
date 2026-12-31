//! Divide el código C de un programa en partes que se compilan por separado.
//!
//! Para probar un programa importa que un cambio se vea al instante. Cada parte
//! lleva solo las declaraciones que usa, y los nombres no dependen del orden ni
//! de la línea en que está cada cosa: así, cambiar una función deja iguales
//! todas las partes menos la suya.
//!
//! Las funciones se llaman a través de una variable que dice dónde están, y por
//! eso se pueden reemplazar con el programa abierto.

use crate::arena::{HashMap, HashSet};
use crate::codegen::Output;
use std::collections::BTreeSet;
use std::fmt::Write;
use std::ops::Range;
use std::sync::OnceLock;

const LIVE: &str = concat!(
    include_str!("../runtime/live.c"),
    "#ifdef VP_MEASURE\n",
    include_str!("../runtime/measure.c"),
    "#endif\n"
);

/// Lo que las partes usan de C, sin leer sus encabezados completos.
const PRELUDE: &str = "\
#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>
void *memcpy(void *, const void *, size_t);
void *memmove(void *, const void *, size_t);
void *memset(void *, int, size_t);
int memcmp(const void *, const void *, size_t);
void *memchr(const void *, int, size_t);
size_t strlen(const char *);
void free(void *);
int atoi(const char *);
void qsort(void *, size_t, size_t, int (*)(const void *, const void *));
double fabs(double), fmod(double, double), sqrt(double), sin(double), cos(double), floor(double);
double atan2(double, double), pow(double, double), log(double);
extern volatile int vp_live_ready$;
void vp_live_apply$(void);
";

/// Un programa listo para dividirse.
pub struct Parts {
    items: Vec<Item>,
    /// Dónde está cada nombre en `items`.
    index: HashMap<String, Vec<usize>>,
    pub funcs: Vec<Func>,
    /// La definición de cada tipo. Si una cambia, los valores que ya existen
    /// dejan de servir.
    pub types: HashMap<String, String>,
    pub bridge: String,
    /// Usa tareas en paralelo.
    pub tasks: bool,
}

/// Un código C que se compila por separado, y los nombres que otros pueden usar.
pub struct Unit {
    pub code: String,
    pub defines: Vec<String>,
}

/// Una función o constante que se puede reemplazar.
pub struct Func {
    pub name: String,
    /// Todo lo que hace, sin los números de línea.
    pub text: String,
    /// Posición en `funcs` de las que usa.
    pub uses: Vec<usize>,
    /// El archivo donde está, si no va a cambiar.
    fixed: Option<usize>,
    item: usize,
}

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    /// Algo que cada parte puede repetir: tipos, funciones de tipos y textos.
    Copy,
    /// El encabezado de una función que se escribe más adelante.
    Proto,
    /// Una función del programa.
    Func,
    /// Una función escrita como valor y lo que copia, que van con la suya.
    Inner,
    /// El valor que apunta a una función con nombre.
    Wrap,
    Main,
}

struct Item {
    kind: Kind,
    name: String,
    text: String,
    /// Dónde termina el encabezado, en las funciones.
    head: usize,
    /// Nombres que menciona.
    words: Vec<String>,
    /// Lugares de `text` donde va una posición, y cuál es: archivo y línea.
    places: Vec<(usize, u32, u32)>,
    /// Cómo se llaman esos lugares: la huella de su función y el primer número.
    mark: (u64, usize),
}

/// Lo que ofrece la biblioteca de ejecución.
struct Base {
    items: Vec<(Vec<String>, String, Vec<String>)>,
    index: HashMap<String, usize>,
    /// Su código, con sus funciones a la vista de las demás partes.
    code: String,
    /// Esas funciones. Llevan un `$` al final para no chocar con el código en C
    /// de quien programa.
    public: HashSet<&'static str>,
}

fn runtime(tasks: bool) -> &'static Base {
    static RUNTIME: [OnceLock<Base>; 2] = [OnceLock::new(), OnceLock::new()];
    RUNTIME[tasks as usize].get_or_init(|| base(tasks))
}

/// `fixed` dice qué archivos no van a cambiar: sus funciones van juntas.
pub fn split(out: &Output, fixed: impl Fn(usize) -> bool) -> Parts {
    let names = Names::new(out);
    let ranges = split_items(&out.code).into_iter();
    let items: Vec<Item> = ranges.map(|r| item(&out.code[r], &names, &runtime(out.tasks).public)).collect();
    let mut index: HashMap<String, Vec<usize>> = HashMap::default();
    for (i, t) in items.iter().enumerate() {
        match index.get_mut(&t.name) {
            Some(v) => v.push(i),
            None => drop(index.insert(t.name.clone(), vec![i])),
        }
    }
    let mut p = Parts {
        items,
        index,
        funcs: vec![],
        types: HashMap::default(),
        bridge: names.rename_all(&out.bridge),
        tasks: out.tasks,
    };

    let mut file: HashMap<&str, usize> = HashMap::default();
    // Las copias con tipos elegidos dependen del resto del programa.
    let funcs = names.funcs.iter().zip(&out.modules).filter(|f| f.0.ends_with('$'));
    for (name, m) in funcs.chain(names.consts.iter().zip(&out.const_modules)).filter(|f| fixed(*f.1)) {
        file.insert(name, *m);
    }
    let mut order: Vec<usize> = (0..p.items.len()).filter(|i| p.items[*i].kind == Kind::Func).collect();
    order.sort_by(|a, b| p.items[*a].name.cmp(&p.items[*b].name));
    let mut uses = vec![];
    for i in order {
        let (inside, used) = p.own(i);
        let text: String = inside.iter().map(|i| p.items[*i].text.as_str()).collect();
        let id = text
            .bytes()
            .fold(0xcbf2_9ce4_8422_2325, |h: u64, b| (h ^ b as u64).wrapping_mul(0x0100_0000_01b3));
        let mut count = 0;
        for i in inside {
            p.items[i].mark = (id, count);
            count += p.items[i].places.len();
        }
        let name = p.items[i].name.clone();
        let fixed = file.get(name.as_str()).copied();
        p.funcs.push(Func { name, text, uses: vec![], fixed, item: i });
        uses.push(used);
    }
    let place: HashMap<String, usize> =
        p.funcs.iter().enumerate().map(|(i, f)| (f.name.clone(), i)).collect();
    for (f, used) in p.funcs.iter_mut().zip(uses) {
        f.uses = used.iter().filter_map(|w| place.get(w).copied()).collect();
    }
    for t in &p.items {
        if t.kind == Kind::Copy && t.text.starts_with("struct ") && t.text.ends_with("};") {
            p.types.insert(t.name.clone(), t.text.clone());
        }
    }
    p
}

/// El código que dice dónde está cada función. `new` son las que todavía no
/// tienen su variable. Puede ir al final de una parte, que ya las declara con
/// sus tipos: por eso aquí se llaman de otra forma.
fn table(name: &str, funcs: &[&str], is_new: impl Fn(&str) -> bool) -> String {
    let mut out = String::from(
        "#define VP_STRING(a) #a\n#define VP_JOIN(a, b) VP_STRING(a) b\n\
         #define VP_NAME(name) __asm__(VP_JOIN(__USER_LABEL_PREFIX__, name))\n\
         typedef void VpCode(void);\ntypedef struct { const char *name; VpCode *code; VpCode **slot; } VpEntry;\n",
    );
    for (i, f) in funcs.iter().enumerate() {
        writeln!(out, "extern VpCode code{i} VP_NAME(\"impl${f}\");").unwrap();
        match is_new(f) {
            true => writeln!(out, "VpCode *slot{i} VP_NAME(\"{f}\") = code{i};").unwrap(),
            false => writeln!(out, "extern VpCode *slot{i} VP_NAME(\"{f}\");").unwrap(),
        }
    }
    writeln!(out, "VpEntry {name}[] = {{").unwrap();
    funcs.iter().enumerate().for_each(|(i, f)| writeln!(out, "{{\"{f}\", code{i}, &slot{i}}},").unwrap());
    out + "{0}};\n"
}

/// Una función que guarda o lee valores de un tipo.
fn is_data(name: &str) -> bool {
    ["rd_", "wr_", "vd_"].iter().any(|p| name.starts_with(p))
}

impl Parts {
    /// Todas las partes del programa. La primera es la biblioteca de ejecución y
    /// la última, la tabla que dice dónde está cada función.
    pub fn units(&self) -> Vec<Unit> {
        // Con muchas funciones, varias comparten parte. Dónde se corta depende
        // solo de los nombres, para que agregar una no mueva a las demás.
        let share = (self.funcs.len() / 32).next_power_of_two().clamp(1, 8) as u32;
        let main = (0..self.items.len()).filter(|i| self.items[*i].kind == Kind::Main).collect();
        let mut groups: Vec<(Option<usize>, Vec<usize>)> = vec![(None, main)];
        let mut open = None;
        for f in &self.funcs {
            if f.fixed.is_some() {
                match groups.iter_mut().find(|g| g.0 == f.fixed) {
                    Some(g) => g.1.push(f.item),
                    None => groups.push((f.fixed, vec![f.item])),
                }
                continue;
            }
            let at = open.unwrap_or_else(|| {
                groups.push((None, vec![]));
                groups.len() - 1
            });
            groups[at].1.push(f.item);
            let sum = f.name.bytes().fold(7u32, |h, b| (h ^ b as u32).wrapping_mul(0x0100_0193));
            open = if (sum >> 8) % share != 0 { Some(at) } else { None };
        }
        let funcs: Vec<&str> = self.funcs.iter().map(|f| f.name.as_str()).collect();
        let library = Unit { code: runtime(self.tasks).code.clone(), defines: vec![] };
        // `main` marca hasta dónde llegan las funciones del programa.
        let mut code = table("vp_table", &funcs, |_| true);
        let end = code.rfind("{0}").unwrap();
        code.insert_str(end, "{\"main\", (VpCode *)main, 0},\n");
        let table = Unit { code: format!("int main(int, char **);\n{code}"), defines: vec![] };
        let units = groups.iter().map(|g| self.unit(&g.1));
        [library].into_iter().chain(units).chain([table]).collect()
    }

    /// Un solo código con algunas funciones, para reemplazarlas en un programa
    /// abierto. `known` son los nombres que ese programa ya tiene.
    pub fn patch(&self, funcs: &[usize], known: &HashSet<String>) -> Unit {
        let mut items: Vec<usize> = funcs.iter().map(|f| self.funcs[*f].item).collect();
        loop {
            let mut unit = self.unit(&items);
            // Una función que ahora se usa como valor necesita el suyo.
            let lacks = |f: &&Func| {
                let value = format!("value_wrap${}", f.name);
                !items.contains(&f.item)
                    && !known.contains(&value)
                    && unit.code.contains(&format!(" {value};"))
            };
            let more: Vec<usize> = self.funcs.iter().filter(lacks).map(|f| f.item).collect();
            if more.is_empty() {
                let names: Vec<&str> = funcs.iter().map(|f| self.funcs[*f].name.as_str()).collect();
                unit.code += &table("vp_patch", &names, |f| !known.contains(f));
                return unit;
            }
            items.extend(more);
        }
    }

    /// Archivo y línea de cada lugar donde el programa puede fallar.
    pub fn lines(&self) -> impl Iterator<Item = (String, u32, u32)> + '_ {
        self.items
            .iter()
            .flat_map(|t| t.places.iter().enumerate().map(|(k, (_, file, line))| (place(t, k), *file, *line)))
    }

    /// El contenido propio de una función y los nombres que usa.
    fn own(&self, func: usize) -> (BTreeSet<usize>, BTreeSet<String>) {
        let (mut done, mut names) = (BTreeSet::new(), BTreeSet::new());
        let mut todo = vec![func];
        while let Some(i) = todo.pop() {
            if !done.insert(i) {
                continue;
            }
            for w in &self.items[i].words {
                for &j in self.index.get(w.as_str()).into_iter().flatten() {
                    match self.items[j].kind {
                        Kind::Inner => todo.push(j),
                        Kind::Copy if w.starts_with("text$") || is_data(w) => todo.push(j),
                        Kind::Func => drop(names.insert(w.clone())),
                        // `wrap$f` también usa `f`.
                        Kind::Wrap => drop(names.insert(w[w.find('$').unwrap() + 1..].to_string())),
                        _ => {}
                    }
                }
            }
        }
        (done, names)
    }

    fn unit(&self, group: &[usize]) -> Unit {
        let mut defines = vec![];
        let mut base = BTreeSet::new();
        let mut copies = BTreeSet::new();
        let mut inner = BTreeSet::new();
        let mut decls = BTreeSet::new();
        let mut own: BTreeSet<usize> = group.iter().copied().collect();
        // Los valores que apuntan a estas funciones se definen aquí.
        for &i in group {
            for prefix in ["wrap$", "value_wrap$"] {
                let name = format!("{prefix}{}", self.items[i].name);
                own.extend(self.index.get(name.as_str()).into_iter().flatten());
            }
        }
        let mut todo: Vec<&str> =
            own.iter().flat_map(|i| &self.items[*i].words).map(String::as_str).collect();
        todo.push("VpFn");
        let mut seen: BTreeSet<&str> = BTreeSet::new();
        while let Some(w) = todo.pop() {
            if !seen.insert(w) {
                continue;
            }
            if let Some(&b) = runtime(self.tasks).index.get(w) {
                base.insert(b);
                todo.extend(runtime(self.tasks).items[b].2.iter().map(String::as_str));
                continue;
            }
            for &i in self.index.get(w).into_iter().flatten() {
                let t = &self.items[i];
                match t.kind {
                    Kind::Copy => drop(copies.insert(i)),
                    Kind::Inner => drop(inner.insert(i)),
                    Kind::Func => {
                        // Solo hace falta su encabezado.
                        decls.insert(i);
                        todo.extend(words(&t.text[..t.head]));
                        continue;
                    }
                    Kind::Wrap => {
                        decls.insert(i);
                        continue;
                    }
                    Kind::Proto | Kind::Main => continue,
                }
                todo.extend(t.words.iter().map(String::as_str));
            }
        }

        let mut code = String::from(PRELUDE);
        let put = |code: &mut String, t: &Item| {
            let mut from = 0;
            for (k, &(at, ..)) in t.places.iter().enumerate() {
                code.push_str(&t.text[from..at]);
                write!(code, "\"{}\"", place(t, k)).unwrap();
                from = at;
            }
            code.push_str(&t.text[from..]);
            code.push('\n');
        };
        // Primero los tipos, después lo que se declara y al final lo que ya trae su
        // contenido, que puede llamar a cualquiera de esas funciones.
        let order = |t: &str| match t.starts_with("static") {
            true => 2,
            false => i32::from(t.starts_with("extern") && t.contains('(')),
        };
        let mut base: Vec<&String> = base.iter().map(|b| &runtime(self.tasks).items[*b].1).collect();
        base.sort_by_key(|t| order(t));
        for t in base {
            code += t;
            code.push('\n');
        }
        // Las que leen valores llaman a funciones del programa: van después de
        // declararlas.
        let (late, early): (Vec<usize>, Vec<usize>) =
            copies.iter().partition(|i| is_data(&self.items[**i].name));
        early.iter().for_each(|i| put(&mut code, &self.items[*i]));
        for &i in &decls {
            let t = &self.items[i];
            if t.kind == Kind::Func {
                let head = &t.text[..t.head];
                let at = head.find(&t.name).unwrap();
                writeln!(code, "extern {}(*{}){};", &head[..at], t.name, &head[at + t.name.len()..]).unwrap();
            } else if t.name.starts_with("value_") {
                writeln!(code, "extern VpFn {};", t.name).unwrap();
            }
        }
        late.iter().for_each(|i| put(&mut code, &self.items[*i]));
        // Las funciones guardadas como valor van después de la que las crea.
        for &i in &inner {
            let t = &self.items[i];
            if t.head > 0 {
                writeln!(code, "static {};", t.text["static ".len()..t.head].trim_end()).unwrap();
            } else {
                put(&mut code, t);
            }
        }
        for &i in &own {
            let t = &self.items[i];
            match t.kind {
                Kind::Func => {
                    let head = &t.text[..t.head];
                    let at = head.find(&t.name).unwrap();
                    let mut moved = Item {
                        kind: t.kind,
                        name: String::new(),
                        text: format!("{}impl${}", &head[..at], &t.text[at..]),
                        head: 0,
                        words: vec![],
                        places: t.places.clone(),
                        mark: t.mark,
                    };
                    moved.places.iter_mut().for_each(|p| p.0 += "impl$".len());
                    put(&mut code, &moved);
                    defines.push(t.name.clone());
                }
                Kind::Wrap if t.name.starts_with("value_") => {
                    code += t.text.strip_prefix("static ").unwrap();
                    code.push('\n');
                    defines.push(t.name.clone());
                }
                _ => put(&mut code, t),
            }
        }
        inner.iter().filter(|i| self.items[**i].head > 0).for_each(|i| put(&mut code, &self.items[*i]));
        Unit { code, defines }
    }
}

/// Un programa abierto puede tener funciones de varias versiones: cada lugar se
/// reconoce por el contenido de su función.
fn place(t: &Item, k: usize) -> String {
    format!("@{:016x}:{}", t.mark.0, t.mark.1 + k)
}

/// Nombres que no cambian al agregar o quitar otras cosas del programa.
struct Names {
    funcs: Vec<String>,
    consts: Vec<String>,
    structs: Vec<String>,
    enums: Vec<String>,
    interfaces: Vec<String>,
}

impl Names {
    fn new(out: &Output) -> Names {
        fn number<'a>(prefix: &str, names: impl Iterator<Item = &'a String>) -> Vec<String> {
            let mut seen: HashMap<&str, usize> = HashMap::default();
            names
                .map(|n| {
                    let k = seen.entry(n).or_default();
                    *k += 1;
                    format!("{prefix}${n}${k}$")
                })
                .collect()
        }
        let mut names = Names {
            funcs: vec![],
            consts: number("const", out.consts.iter()),
            structs: number("S", out.structs.iter()),
            enums: number("E", out.enums.iter()),
            interfaces: number("I", out.interfaces.iter()),
        };
        let func = |f: &String| {
            // Los tipos van después del nombre y su número.
            let end = f.match_indices('$').nth(1).map_or(0, |m| m.0 + 1);
            format!("fn${}{}", &f[..end], names.types(&f[end..]))
        };
        names.funcs = out.funcs.iter().map(func).collect();
        names
    }

    /// Cambia el número de cada tipo, como `S3$`, por su nombre.
    fn types(&self, word: &str) -> String {
        let mut out = String::new();
        let mut rest = word;
        while let Some(i) = rest.find('$') {
            let start = rest[..i].trim_end_matches(|c: char| c.is_ascii_digit()).len();
            let n: usize = rest[start..i].parse().unwrap();
            out += &rest[..start - 1];
            out += match rest.as_bytes()[start - 1] {
                b'S' => &self.structs[n],
                b'I' => &self.interfaces[n],
                _ => &self.enums[n],
            };
            rest = &rest[i + 1..];
        }
        out + rest
    }

    fn word(&self, w: &str) -> Option<String> {
        // El número que sigue a un prefijo, y lo que queda.
        let after = |prefix: &str| -> Option<(usize, String)> {
            let rest = w.strip_prefix(prefix)?;
            let end = rest.find(|c: char| !c.is_ascii_digit()).unwrap_or(rest.len());
            Some((rest[..end].parse().ok()?, rest[end..].to_string()))
        };
        match w.as_bytes()[0] {
            b'f' | b'l' | b'e' | b't' | b'v' | b'w' | b'c' | b'r' => {
                if let Some((n, _)) = after("fn") {
                    return Some(self.funcs[n].clone());
                }
                if let Some((n, _)) = after("const") {
                    return Some(self.consts[n].clone());
                }
                for p in ["wrap", "value_wrap"] {
                    if let Some((n, _)) = after(p) {
                        return Some(format!("{p}${}", self.funcs[n]));
                    }
                }
                for p in ["vampire_c", "real"] {
                    if let Some((n, _)) = after(p) {
                        return Some(format!("{p}${}", self.funcs[n]));
                    }
                }
                for p in ["lam", "value_lam", "env", "free_env", "copy_env", "text"] {
                    if let Some((n, rest)) = after(p) {
                        return Some(format!("{p}${}{rest}", self.funcs[n]));
                    }
                }
            }
            _ => {}
        }
        w.contains('$').then(|| self.types(w))
    }

    fn rename_all(&self, code: &str) -> String {
        let mut out = String::new();
        scan(code, |piece, is_word| match is_word.then(|| self.word(piece)).flatten() {
            Some(w) => out += &w,
            None => out += piece,
        });
        out
    }
}

/// Recorre un código C separando las palabras de lo demás.
fn scan<'a>(code: &'a str, mut f: impl FnMut(&'a str, bool)) {
    let b = code.as_bytes();
    let is_word = |c: u8| c.is_ascii_alphanumeric() || c == b'_' || c == b'$';
    let (mut i, mut start) = (0, 0);
    while i < b.len() {
        let c = b[i];
        if c == b'"' || c == b'\'' {
            i = after_quote(b, i);
        } else if c == b'/' && b.get(i + 1) == Some(&b'*') {
            i = code[i..].find("*/").map_or(b.len(), |n| i + n + 2);
        } else if c.is_ascii_digit() {
            while i < b.len() && is_word(b[i]) {
                i += 1;
            }
        } else if is_word(c) {
            if start < i {
                f(&code[start..i], false);
            }
            start = i;
            while i < b.len() && is_word(b[i]) {
                i += 1;
            }
            f(&code[start..i], true);
            start = i;
        } else {
            i += 1;
        }
    }
    if start < b.len() {
        f(&code[start..], false);
    }
}

fn after_quote(b: &[u8], mut i: usize) -> usize {
    let quote = b[i];
    i += 1;
    while b[i] != quote {
        i += 1 + (b[i] == b'\\') as usize;
    }
    i + 1
}

fn words(code: &str) -> Vec<&str> {
    let mut out = vec![];
    scan(code, |w, is_word| {
        if is_word {
            out.push(w);
        }
    });
    out
}

/// Las declaraciones de un código C, cada una completa. Un grupo `#if` cuenta
/// como una.
fn split_items(code: &str) -> Vec<Range<usize>> {
    let b = code.as_bytes();
    let mut out = vec![];
    let mut i = 0;
    let line_end = |i: usize| code[i..].find('\n').map_or(b.len(), |n| i + n);
    while i < b.len() {
        if b[i].is_ascii_whitespace() {
            i += 1;
            continue;
        }
        if b[i] == b'/' {
            i += code[i..].find("*/").unwrap() + 2;
            continue;
        }
        let start = i;
        if b[i] == b'#' {
            let mut depth = 0;
            loop {
                let line = &code[i..line_end(i)];
                depth += line.starts_with("#if") as i32 - line.starts_with("#endif") as i32;
                i += line.len();
                if depth == 0 {
                    break;
                }
                i += 1;
            }
            out.push(start..i);
            continue;
        }
        let (mut depth, mut is_value, mut has_params) = (0, false, false);
        loop {
            match b[i] {
                b'"' | b'\'' => {
                    i = after_quote(b, i);
                    continue;
                }
                b'/' if b[i + 1] == b'*' => {
                    i += code[i..].find("*/").unwrap() + 2;
                    continue;
                }
                b'=' if depth == 0 => is_value = true,
                b'(' if depth == 0 => has_params = true,
                b'{' => depth += 1,
                b'}' => {
                    depth -= 1;
                    if depth == 0 && has_params && !is_value {
                        break;
                    }
                }
                b';' if depth == 0 => break,
                _ => {}
            }
            i += 1;
        }
        i += 1;
        out.push(start..i);
    }
    out
}

/// Dónde termina el encabezado de una función, si lo es, y su nombre.
fn function(text: &str) -> Option<(usize, &str)> {
    let mut from = 0;
    if let Some(rest) = text.strip_prefix("__attribute__") {
        from = text.len() - rest.len() + rest.find("))").unwrap() + 2;
    }
    let paren = from + text[from..].find('(')?;
    let stop = text[from..].find(['{', '=', ';']).map_or(text.len(), |n| from + n);
    if paren > stop {
        return None;
    }
    Some((stop, words(&text[from..paren]).pop()?))
}

fn item(source: &str, names: &Names, public: &HashSet<&str>) -> Item {
    let mut t = Item {
        kind: Kind::Copy,
        name: String::new(),
        text: String::with_capacity(source.len() + 64),
        head: 0,
        words: vec![],
        places: vec![],
        mark: (0, 0),
    };
    scan(source, |piece, is_word| {
        if !is_word {
            t.text += piece;
            return;
        }
        if let Some((file, line)) = piece.strip_prefix("AT$").and_then(|p| p.split_once('$')) {
            t.places.push((t.text.len(), file.parse().unwrap(), line.parse().unwrap()));
            return;
        }
        let w = names.word(piece).unwrap_or_else(|| exposed(piece, public));
        t.text += &w;
        if w.len() > 1 {
            t.words.push(w);
        }
    });
    t.words.sort();
    t.words.dedup();

    let is_body = t.text.ends_with('}');
    if let Some((stop, name)) = function(&t.text) {
        t.name = name.into();
        if is_body {
            t.head = stop;
        } else {
            t.kind = Kind::Proto;
        }
    } else {
        // Un tipo se llama como dice su segunda palabra; un valor, como la
        // última antes de su contenido.
        let end = t.text.find(" = ").unwrap_or(t.text.len());
        let all = words(&t.text[..end]);
        t.name = if t.text.starts_with("struct ") { all[1] } else { all[all.len() - 1] }.to_string();
    }
    let starts = |p: &str| t.name.starts_with(p);
    let kind = if t.name == "main" {
        Kind::Main
    } else if starts("wrap$") || starts("value_wrap$") {
        Kind::Wrap
    } else if starts("lam$")
        || starts("value_lam$")
        || starts("env$")
        || starts("free_env$")
        || starts("copy_env$")
        // Las funciones de una `interface` llaman a las del programa.
        || (t.name.contains('$') && (starts("table") || starts("call") && t.name.contains("_table")))
    {
        Kind::Inner
    } else if is_body && (starts("fn$") || starts("const$")) {
        Kind::Func
    } else if t.kind == Kind::Proto && !starts("fn$") {
        // Se declaran antes de escribirse, o están en otro archivo.
        Kind::Copy
    } else {
        t.kind
    };
    t.kind = kind;
    if kind == Kind::Func {
        t.text.drain(.."static ".len());
        t.head -= "static ".len();
        t.places.iter_mut().for_each(|p| p.0 -= "static ".len());
    }
    t
}

/// Prepara la biblioteca de ejecución: sus funciones quedan a la vista de las
/// demás partes, y las que conviene insertar donde se usan van enteras.
fn base(tasks: bool) -> Base {
    // Se usa hasta que la herramienta termina.
    let source: &'static str = crate::codegen::runtime(tasks).leak();
    let ranges = split_items(source);
    let mut public: HashSet<&str> = HashSet::default();
    public.extend(["vp_live_ready", "vp_live_apply"]);
    for text in ranges.iter().map(|r| &source[r.clone()]) {
        if let Some(rest) = text.find("static ").filter(|_| !text.starts_with('#')).map(|i| &text[i..]) {
            match function(rest) {
                _ if rest.starts_with("static inline") => {}
                Some((_, name)) => drop(public.insert(name)),
                None => public.extend(
                    words(&rest[..rest.find([';', '=']).unwrap()])
                        .into_iter()
                        .filter(|w| w.starts_with("vp_")),
                ),
            }
        }
    }
    let expose = |code: &str| {
        let mut out = String::with_capacity(code.len() * 2);
        scan(code, |piece, is_word| match is_word {
            true => out += &exposed(piece, &public),
            false => out += piece,
        });
        out
    };
    let start = "#define VP_PARTS 1\n";
    let mut out =
        Base { items: vec![], index: HashMap::default(), code: start.into(), public: HashSet::default() };
    let mut last = 0;
    for r in ranges {
        let text = &*expose(&source[r.clone()]);
        out.code += &source[last..r.start];
        last = r.end;
        if text.starts_with('#') {
            out.code += text;
            // Un ajuste puede tomar más de un grupo, como `VP_POOL`.
            let name = words(text).into_iter().find(|w| w.starts_with("VP_") && *w != "VP_PARTS");
            if let Some(name) = name {
                match out.items.iter_mut().find(|i| i.0 == [name]) {
                    Some(i) => i.1 += &format!("\n{text}"),
                    None => out.items.push((vec![name.into()], text.into(), vec![])),
                }
            }
            continue;
        }
        let own = |v: Vec<&str>| v.into_iter().map(String::from).collect::<Vec<_>>();
        if text.starts_with("typedef") {
            out.code += text;
            let name = words(text).pop().unwrap();
            out.items.push((own(vec![name]), text.into(), own(words(text))));
            continue;
        }
        if text.starts_with("static inline") {
            out.code += text;
            let name = function(text).unwrap().1;
            out.items.push((own(vec![name]), text.into(), own(words(text))));
            continue;
        }
        let public = text.replacen("static ", "", 1);
        out.code += &public;
        if let Some((stop, name)) = function(&public) {
            let head = public[..stop].trim_end();
            out.items.push((own(vec![name]), format!("extern {head};"), own(words(head))));
        } else {
            let end = public.find([';', '=']).unwrap();
            let names = words(&public[..end]).into_iter().filter(|w| w.starts_with("vp_")).collect();
            let names = own(names);
            out.items.push((names, format!("extern {};", &public[..end]), own(words(&public[..end]))));
        }
    }
    out.code += &source[last..];
    out.code += &expose(LIVE);
    for (i, b) in out.items.iter().enumerate() {
        out.index.extend(b.0.iter().map(|n| (n.clone(), i)));
    }
    out.public = public;
    out
}

fn exposed(word: &str, public: &HashSet<&str>) -> String {
    format!("{word}{}", if public.contains(word) { "$" } else { "" })
}
