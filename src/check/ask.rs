//! Lo que responde el editor de código: qué se puede escribir en un lugar, y qué
//! es algo ya escrito.
//!
//! Se agrega una marca a la palabra donde está el cursor. Como nadie tiene un
//! nombre así, quien la busca no la encuentra, y en ese momento anota lo que sí
//! había. Revisar código normal no cuesta nada más.

use super::builtins::{guarded, method, FUNCTIONS, PERMISSIONS, TYPE_NAMES};
use super::{Decls, Item, SelfKind};
use crate::parser::{LIST_FUNCTIONS, TEXT_FUNCTIONS};
use crate::typed::{Bound, Ty};
use std::sync::Mutex;

/// Una letra que nadie usa en un nombre, dos veces.
pub const MARK: &str = "ʘʘ";

pub struct Hint {
    pub name: String,
    /// `field`, `function`, `variable`, `module`, `struct`, `enum`, `case`,
    /// `const`, `type` o `keyword`.
    pub kind: &'static str,
    /// Su tipo, o cómo se llama.
    pub detail: String,
    /// El nombre donde se declaró: apunta al texto de su archivo.
    pub at: Option<&'static str>,
}

static FOUND: Mutex<Vec<Hint>> = Mutex::new(vec![]);

pub fn is_asked(name: &str) -> bool {
    name.ends_with(MARK)
}

pub fn take() -> Vec<Hint> {
    std::mem::take(&mut FOUND.lock().unwrap())
}

pub(super) fn found(hints: Vec<Hint>) {
    FOUND.lock().unwrap().extend(hints);
}

const KEYWORDS: &[&str] = &[
    "let",
    "var",
    "if",
    "elif",
    "else",
    "for",
    "in",
    "while",
    "match",
    "return",
    "break",
    "continue",
    "fn",
    "struct",
    "enum",
    "interface",
    "type",
    "pub",
    "private",
    "and",
    "or",
    "not",
    "true",
    "false",
    "none",
    "try",
    "defer",
    "yield",
    "unsafe",
    "import",
    "use",
    "test",
    "molly",
    "as",
    "step",
    "when",
    "module",
    "extern",
];

/// Las funciones del lenguaje, y cómo se llaman.
const SIGNATURES: &[(&str, &str)] = &[
    ("print", "fn print(value)"),
    ("input", "fn input(question: text) -> text?"),
    ("len", "fn len(list, dict or text) -> int"),
    ("max", "fn max(a: number, b: number)"),
    ("min", "fn min(a: number, b: number)"),
    ("abs", "fn abs(x: number)"),
    ("panic", "fn panic(message: text)"),
    ("int", "fn int(value) -> int?"),
    ("float", "fn float(value) -> float"),
    ("byte", "fn byte(value: int) -> byte"),
    ("Error", "Error(message: text)"),
];

const TEXT_METHODS: &[&str] = &[
    "contains",
    "starts_with",
    "ends_with",
    "trim",
    "replace",
    "split",
    "chars",
    "codes",
    "byte_at",
    "byte_count",
    "byte_index_of",
    "byte_slice",
    "bytes",
    "slice",
    "index_of",
    "upper",
    "lower",
];
const LIST_METHODS: &[&str] =
    &["to_text", "contains", "slice", "join", "sorted", "push", "insert", "pop", "remove"];

impl Decls<'_> {
    pub(super) fn brackets(&self, gs: &[Ty]) -> String {
        let show = |g: &Ty| match g {
            Ty::Param(_, Bound::Key, n) => format!("{n}: key"),
            Ty::Param(_, Bound::Order, n) => format!("{n}: order"),
            Ty::Param(_, Bound::Number, n) => format!("{n}: number"),
            g => self.show(g),
        };
        let names: Vec<_> = gs.iter().map(show).collect();
        if names.is_empty() {
            String::new()
        } else {
            format!("[{}]", names.join(", "))
        }
    }

    /// Cómo se escribe una función. `outer` son los tipos que elige su `struct`, y
    /// `skip` cuántos parámetros ya están puestos.
    pub(super) fn signature(&self, i: usize, outer: usize, skip: usize) -> String {
        let s = &self.sigs[i];
        let mut params = vec![];
        for (j, (n, t)) in s.params.iter().enumerate().skip(skip) {
            params.push(match s.this {
                SelfKind::Read if j == 0 => "self".to_string(),
                SelfKind::Change if j == 0 => "var self".to_string(),
                _ if s.defaults[j].is_some() => format!("{n}: {} = ...", self.show(t)),
                _ => format!("{n}: {}", self.show(t)),
            });
        }
        let ret = match &s.ret {
            Ty::Unit => String::new(),
            t => format!(" -> {}", self.show(t)),
        };
        format!("fn {}{}({}){ret}", s.name, self.brackets(&s.generics[outer..]), params.join(", "))
    }

    fn hint(&self, name: &'static str, item: Item) -> Hint {
        let (kind, detail, at) = match item {
            Item::Func(i) => ("function", self.signature(i, 0, 0), self.sigs[i].name),
            Item::Struct(i) => (
                "struct",
                format!("struct {}{}", name, self.brackets(&self.structs[i].generics)),
                self.structs[i].name,
            ),
            Item::Enum(i) => (
                "enum",
                format!("enum {}{}", name, self.brackets(&self.enums[i].generics)),
                self.enums[i].name,
            ),
            Item::Const(i) => (
                "const",
                format!("let {name}: {}", self.consts[i].ty.get().map_or("?".into(), |t| self.show(t))),
                name,
            ),
            Item::Module(_) => ("module", format!("import {name}"), name),
            Item::Interface(i) => ("type", format!("interface {name}"), self.interfaces[i].name),
            Item::Alias(_) => ("type", format!("type {name}"), name),
        };
        Hint { name: name.into(), kind, detail, at: Some(at) }
    }

    /// Lo que ofrece un archivo a los demás.
    pub(super) fn module_hints(&self, m: usize) -> Vec<Hint> {
        let names = self.scopes[m].names.iter();
        names
            .filter(|(_, (i, p))| *p && !matches!(i, Item::Module(_)))
            .map(|(n, (i, _))| self.hint(n, *i))
            .collect()
    }

    pub(super) fn permission_hints(&self, name: &str) -> Vec<Hint> {
        const ALL: &[&str] = &[
            "read",
            "write",
            "exists",
            "append",
            "delete",
            "copy",
            "move",
            "list",
            "make_folder",
            "is_folder",
            "size",
            "modified",
            "read_bytes",
            "write_bytes",
            "now",
            "zone",
            "wait",
        ];
        let mut out = vec![];
        for n in ALL {
            if let Some((_, params, ret)) = guarded(name, n) {
                out.push(Hint {
                    name: (*n).into(),
                    kind: "function",
                    detail: self.call(n, &params, &ret),
                    at: None,
                });
            }
        }
        out
    }

    fn call(&self, name: &str, params: &[Ty], ret: &Ty) -> String {
        let params: Vec<_> = params.iter().map(|t| self.show(t)).collect();
        let ret = if *ret == Ty::Unit { String::new() } else { format!(" -> {}", self.show(ret)) };
        format!("fn {name}({}){ret}", params.join(", "))
    }

    pub(super) fn case_hints(&self, e: usize) -> Vec<Hint> {
        let show = |(name, data): &(&'static str, Vec<(&'static str, Ty)>)| {
            let data: Vec<_> = data.iter().map(|(n, t)| format!("{n}: {}", self.show(t))).collect();
            let data = if data.is_empty() { String::new() } else { format!("({})", data.join(", ")) };
            Hint {
                name: name.to_string(),
                kind: "case",
                detail: format!("{}.{name}{data}", self.enums[e].name),
                at: Some(name),
            }
        };
        self.enums[e].cases.iter().map(show).collect()
    }

    /// Los campos que faltan por escribir en `Punto(...)`.
    pub(super) fn field_hints(&self, s: usize) -> Vec<Hint> {
        let def = &self.structs[s];
        let show = |t: &Ty| self.show(t);
        def.fields
            .iter()
            .filter(|f| !f.private)
            .map(|f| Hint {
                name: f.name.into(),
                kind: "field",
                detail: format!("{}: {}", f.name, show(&f.ty)),
                at: Some(f.name),
            })
            .collect()
    }

    /// Lo que va después de un punto. `from` es el archivo que pregunta.
    pub(super) fn member_hints(&self, ty: &Ty, from: usize) -> Vec<Hint> {
        let mut out = vec![];
        let (methods, module, outer) = match ty {
            Ty::Struct(i, args) => {
                let s = &self.structs[*i];
                for f in s.fields.iter().filter(|f| !f.private || s.module == from) {
                    let detail = format!("{}: {}", f.name, self.show(&f.ty.with(args)));
                    out.push(Hint {
                        name: f.name.into(),
                        kind: "field",
                        detail,
                        at: (!s.tuple).then_some(f.name),
                    });
                }
                (Some(&s.methods), s.module, s.generics.len())
            }
            Ty::Enum(i, _) => (Some(&self.enums[*i].methods), usize::MAX, self.enums[*i].generics.len()),
            Ty::Interface(i) => {
                for m in &self.interfaces[*i].methods {
                    let params: Vec<_> = m.params.iter().map(|p| p.1.clone()).collect();
                    out.push(Hint {
                        name: m.name.into(),
                        kind: "function",
                        detail: self.call(m.name, &params, &m.ret),
                        at: Some(m.name),
                    });
                }
                (None, 0, 0)
            }
            _ => (None, 0, 0),
        };
        for (name, i) in methods.into_iter().flatten() {
            let s = &self.sigs[*i];
            if s.this != SelfKind::None && (!s.private || module == from) {
                out.push(Hint {
                    name: name.to_string(),
                    kind: "function",
                    detail: self.signature(*i, outer, 1),
                    at: Some(s.name),
                });
            }
        }
        let builtin: &[&str] = match ty {
            Ty::Text => TEXT_METHODS,
            Ty::List(_) => LIST_METHODS,
            Ty::Array(..) => &["to_list"],
            Ty::Dict(..) => &["contains", "keys", "values", "remove"],
            Ty::Result(_) => &["error"],
            _ => &[],
        };
        for n in builtin {
            if let Some(m) = method(ty, n) {
                out.push(Hint {
                    name: (*n).into(),
                    kind: "function",
                    detail: self.call(n, &m.params, &m.ret),
                    at: None,
                });
            }
        }
        // Las que están escritas en Vampire.
        let auto = match ty {
            Ty::List(_) => Some((self.auto[0], LIST_FUNCTIONS)),
            Ty::Text => Some((self.auto[1], TEXT_FUNCTIONS)),
            _ => None,
        };
        if let Some((Some(m), names)) = auto {
            for n in names {
                if let Some((Item::Func(i), _)) = self.scopes[m].names.get(n) {
                    out.push(Hint {
                        name: (*n).into(),
                        kind: "function",
                        detail: self.signature(*i, 0, 1),
                        at: Some(self.sigs[*i].name),
                    });
                }
            }
        }
        out
    }

    pub(super) fn type_hints(&self, from: usize) -> Vec<Hint> {
        let names = self.scopes[from].names.iter();
        let mut out: Vec<Hint> = names
            .filter(|(_, (i, _))| !matches!(i, Item::Func(_) | Item::Const(_)))
            .map(|(n, (i, _))| self.hint(n, *i))
            .collect();
        out.extend(TYPE_NAMES.iter().map(|n| Hint {
            name: (*n).into(),
            kind: "type",
            detail: String::new(),
            at: None,
        }));
        out
    }

    /// Lo que se puede nombrar en cualquier parte de un archivo.
    pub(super) fn name_hints(&self, from: usize) -> Vec<Hint> {
        let mut out: Vec<Hint> = self.scopes[from].names.iter().map(|(n, (i, _))| self.hint(n, *i)).collect();
        for n in FUNCTIONS.iter().chain(&["int", "float", "byte", "Error"]) {
            let detail = SIGNATURES.iter().find(|s| s.0 == *n).map_or("", |s| s.1);
            out.push(Hint { name: (*n).into(), kind: "function", detail: detail.into(), at: None });
        }
        for (n, about) in PERMISSIONS.iter().filter(|p| self.scopes[from].uses.iter().any(|u| u.0 == p.0)) {
            out.push(Hint {
                name: (*n).into(),
                kind: "module",
                detail: format!("use {n}: {about}"),
                at: None,
            });
        }
        out.extend(KEYWORDS.iter().map(|k| Hint {
            name: (*k).into(),
            kind: "keyword",
            detail: String::new(),
            at: None,
        }));
        out
    }
}
