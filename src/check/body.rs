//! Revisa el contenido de cada función, constante, prueba y bloque `molly`.

use super::builtins::*;
use super::*;
use crate::ast::{BinOp, ClosureBody, ExprKind, Iter, StmtKind, StrPart};

/// Un tipo que todavía no se sabe.
pub const HOLE: Ty = Ty::Param(usize::MAX, Bound::None, &"?");

fn has_hole(t: &Ty) -> bool {
    t.any(&|t| *t == HOLE)
}

/// Lo que queda de revisar una función.
#[derive(Default)]
pub struct Out {
    pub func: Func,
    pub diags: Vec<Diag>,
    /// Permisos que usa.
    pub used: HashSet<&'static str>,
}

#[derive(Clone, Copy)]
struct Var {
    name: &'static str,
    id: usize,
    mutable: bool,
    /// Se creó con `let`, así que se arregla cambiándolo por `var`.
    by_let: bool,
    /// Es la copia que guarda una función de una variable de afuera.
    captured: bool,
}

/// Una función en revisión. Las que se escriben dentro de otra, como
/// `(x) => x * 2`, tienen la suya.
struct Frame {
    locals: Vec<(&'static str, Ty)>,
    scopes: Vec<Vec<Var>>,
    ret: Ty,
    top: bool,
    loops: usize,
    /// Está dentro de un bloque `unsafe`.
    in_unsafe: bool,
    captures: Vec<(usize, usize)>,
}

impl Frame {
    fn new(ret: Ty, top: bool) -> Frame {
        Frame { locals: vec![], scopes: vec![vec![]], ret, top, loops: 0, in_unsafe: false, captures: vec![] }
    }
}

pub struct Body<'d> {
    d: &'d Decls<'d>,
    module: usize,
    /// Los tipos por elegir de esta función.
    generics: &'d [Ty],
    /// Constantes que se están revisando, para detectar las que dependen de sí mismas.
    visiting: Vec<usize>,
    diags: Vec<Diag>,
    used: HashSet<&'static str>,
    /// Llamadas a funciones de C, para avisar si un `unsafe` sobra.
    c_calls: usize,
    f: Frame,
    /// Las funciones que rodean a `f`, de afuera hacia adentro.
    outer: Vec<Frame>,
}

impl<'d> Body<'d> {
    pub fn check(d: &'d Decls<'d>, module: usize, index: usize, code: &Code, visiting: &[usize]) -> Out {
        let sig = &d.sigs[index];
        let mut b = Body {
            d,
            module,
            generics: &sig.generics,
            visiting: visiting.to_vec(),
            diags: vec![],
            used: HashSet::default(),
            c_calls: 0,
            f: Frame::new(sig.ret.clone(), matches!(code, Code::Top(_) | Code::Const(_))),
            outer: vec![],
        };
        let body = match code {
            // Lo que está en C no se puede revisar.
            Code::Func(f) if f.external => {
                for (name, ty) in &sig.params {
                    b.f.locals.push((name, ty.clone()));
                }
                vec![]
            }
            Code::Func(f) => {
                let skip = (sig.this != SelfKind::None) as usize;
                for (i, (name, ty)) in sig.params.iter().enumerate() {
                    let span = if i < skip { f.name.span } else { f.params[i - skip].name.span };
                    let mutable = i < skip && sig.this == SelfKind::Change;
                    b.add_var(&Name { text: name, span }, ty.clone(), mutable, false);
                }
                let (body, ends) = b.block(&f.body);
                b.must_end(ends, &format!("`{}`", f.name.text), f.name.span);
                body
            }
            Code::Default(e) => {
                let v = b.want(e, &sig.ret);
                vec![Stmt::Return(Some(v))]
            }
            Code::Const(i) => {
                let c = &d.consts[*i];
                let v = match c.ty.get() {
                    Some(t) => b.want(c.value, t),
                    None => b.value(c.value, None),
                };
                b.f.ret = c.ty.get().unwrap_or(&v.ty).clone();
                vec![Stmt::Return(Some(v))]
            }
            Code::Top(body) => b.block(body).0,
        };
        let func = Func {
            name: sig.name,
            module,
            params: sig.params.len(),
            changes_self: sig.this == SelfKind::Change,
            locals: b.f.locals,
            captures: vec![],
            ret: b.f.ret,
            body,
            external: sig.external.clone(),
        };
        Out { func, diags: b.diags, used: b.used }
    }

    /// Una función que entrega algo no puede llegar al final sin entregarlo.
    fn must_end(&mut self, ends: bool, name: &str, span: Span) {
        let ret = self.f.ret.clone();
        if !ends && !matches!(ret, Ty::Unit | Ty::Bad) && ret != result(Ty::Unit) {
            let msg = format!("{name} debe entregar {} en todos los caminos", self.show(&ret));
            self.error_help(msg, span, "falta un `return`");
        }
    }

    fn error(&mut self, msg: impl Into<String>, span: Span) {
        self.diags.push(Diag::error(msg, span));
    }

    fn error_help(&mut self, msg: impl Into<String>, span: Span, help: impl Into<String>) {
        self.diags.push(Diag::error(msg, span).help(help));
    }

    fn show(&self, t: &Ty) -> String {
        format!("`{}`", self.d.show(t))
    }

    /// Informa un tipo que no sirve, con la ayuda que corresponda si es
    /// opcional o puede fallar.
    fn wrong_type(&mut self, msg: String, ty: &Ty, span: Span) {
        match ty {
            Ty::Opt(_) => self.error_help(msg, span, MAYBE_NONE),
            Ty::Result(_) => self.error_help(msg, span, MAYBE_ERROR),
            _ => self.error(msg, span),
        }
    }

    fn add_var(&mut self, name: &Name, ty: Ty, mutable: bool, by_let: bool) -> usize {
        let id = self.f.locals.len();
        if name.text != "_" && self.f.scopes.last().unwrap().iter().any(|v| v.name == name.text) {
            self.error(format!("`{}` ya existe en este bloque", name.text), name.span);
        }
        self.f.locals.push((name.text, ty));
        let var = Var { name: name.text, id, mutable, by_let, captured: false };
        self.f.scopes.last_mut().unwrap().push(var);
        id
    }

    /// Busca una variable. Si es de una función de afuera, guarda una copia en
    /// cada función que hay entre medio.
    fn find(&mut self, name: &str) -> Option<Var> {
        if name == "_" {
            None
        } else {
            self.find_in(name, self.outer.len())
        }
    }

    fn frame(&mut self, i: usize) -> &mut Frame {
        if i == self.outer.len() {
            &mut self.f
        } else {
            &mut self.outer[i]
        }
    }

    fn find_in(&mut self, name: &str, i: usize) -> Option<Var> {
        let scopes = &self.frame(i).scopes;
        if let Some(v) = scopes.iter().rev().flat_map(|s| s.iter().rev()).find(|v| v.name == name) {
            return Some(*v);
        }
        let v = self.find_in(name, i.checked_sub(1)?)?;
        let local = self.frame(i - 1).locals[v.id].clone();
        let f = self.frame(i);
        let id = f.locals.len();
        f.locals.push(local);
        f.captures.push((v.id, id));
        let var = Var { id, mutable: false, by_let: false, captured: true, ..v };
        f.scopes[0].push(var);
        Some(var)
    }

    /// El tipo escrito en una variable o parámetro.
    fn written_type(&mut self, t: &ast::Type) -> Ty {
        self.d.check_type(self.module, t, self.generics, &mut self.diags);
        self.d.ty(self.module, t, self.generics, &mut self.diags)
    }

    // ---- Instrucciones ----

    /// El segundo valor dice si la ejecución nunca pasa de este bloque.
    fn block(&mut self, b: &ast::Block) -> (Vec<Stmt>, bool) {
        self.f.scopes.push(vec![]);
        let mut ends = false;
        let mut out = vec![];
        for s in b {
            let (s, e) = self.stmt(s);
            out.extend(s);
            ends |= e;
        }
        self.f.scopes.pop();
        (out, ends)
    }

    fn looped(&mut self, body: &ast::Block) -> Vec<Stmt> {
        self.f.loops += 1;
        let (body, _) = self.block(body);
        self.f.loops -= 1;
        body
    }

    fn cond(&mut self, c: &ast::Cond) -> Cond {
        match c {
            ast::Cond::Expr(e) => Cond::Bool(self.want(e, &Ty::Bool)),
            ast::Cond::Let(name, e) => {
                let v = self.expr(e, None);
                let ty = match &v.ty {
                    Ty::Opt(t) | Ty::Result(t) if **t != Ty::Unit => (**t).clone(),
                    Ty::Bad => Ty::Bad,
                    Ty::Result(_) => {
                        self.error_help(
                            "esto no entrega ningún valor que guardar",
                            e.span,
                            "para saber si falló usa `if let e = valor.error() { ... }`",
                        );
                        Ty::Bad
                    }
                    t => {
                        let msg = format!("esto siempre es {}, no hay nada que revisar", self.show(t));
                        self.error_help(
                            msg,
                            e.span,
                            "`let` en una condición es para valores opcionales, como `int?`",
                        );
                        Ty::Bad
                    }
                };
                Cond::Let(self.add_var(name, ty, false, false), v)
            }
        }
    }

    fn stmt(&mut self, s: &ast::Stmt) -> (Option<Stmt>, bool) {
        let mut ends = false;
        let out = match &s.kind {
            StmtKind::Let { name, mutable, ty, value } => {
                let ty = ty.as_ref().map(|t| self.written_type(t));
                let v = match &ty {
                    Some(t) => self.want(value, t),
                    None => self.value(value, None),
                };
                // Si el valor tiene un error, el tipo escrito sigue valiendo.
                let ty = ty.unwrap_or_else(|| v.ty.clone());
                Stmt::Let(self.add_var(name, ty, *mutable, !*mutable), v)
            }
            StmtKind::Assign { target, op, value } => {
                let Some(place) = self.place(target) else {
                    self.expr(value, None);
                    return (None, false);
                };
                if let (Some(op), Ty::Struct(..)) = (op, &place.ty) {
                    return (self.assign_call(place, *op, value, s.span), false);
                }
                let value = self.want(value, &place.ty);
                if let Some(op) = op {
                    if !has_bad(&value.ty) && !supports(*op, &place.ty) {
                        let msg = format!("`{}=` no funciona con {}", op.symbol(), self.show(&place.ty));
                        self.wrong_type(msg, &place.ty, s.span);
                    }
                }
                Stmt::Assign { place, op: *op, value, span: s.span }
            }
            StmtKind::If { cond, then, other } => {
                self.f.scopes.push(vec![]);
                let cond = self.cond(cond);
                let (then, a) = self.block(then);
                self.f.scopes.pop();
                let (other, b) = other.as_ref().map_or((vec![], false), |o| self.block(o));
                ends = a && b;
                Stmt::If { cond, then, other }
            }
            StmtKind::While { cond, body } => {
                self.f.scopes.push(vec![]);
                let cond = self.cond(cond);
                let body = self.looped(body);
                self.f.scopes.pop();
                let forever = matches!(&cond, Cond::Bool(Expr { kind: Kind::Bool(true), .. }));
                ends = forever && !has_break(&body);
                Stmt::While { cond, body }
            }
            StmtKind::For { name, second: Some(value), iter, body } => {
                self.for_pairs(name, value, iter, body)
            }
            StmtKind::For { name, second: None, iter, body } => {
                let iter = match iter {
                    Iter::Range(from, to) => {
                        let from = self.want(from, &Ty::Int);
                        (Ty::Int, from, Some(self.want(to, &Ty::Int)))
                    }
                    Iter::Each(e) => {
                        let l = self.value(e, None);
                        let ty = match &l.ty {
                            Ty::List(t) => (**t).clone(),
                            Ty::Bad => Ty::Bad,
                            t => {
                                let msg = format!("`for` no puede recorrer {}", self.show(t));
                                match t {
                                    Ty::Text => self.error_help(
                                        msg,
                                        e.span,
                                        "usa `.chars()` para recorrer sus letras",
                                    ),
                                    Ty::Int => {
                                        self.error_help(msg, e.span, "para contar usa un rango: `0..10`")
                                    }
                                    _ => self.wrong_type(msg, t, e.span),
                                }
                                Ty::Bad
                            }
                        };
                        (ty, l, None)
                    }
                };
                self.f.scopes.push(vec![]);
                let var = self.add_var(name, iter.0, false, false);
                let body = self.looped(body);
                self.f.scopes.pop();
                match iter.2 {
                    Some(to) => Stmt::Range { var, from: iter.1, to, body },
                    None => Stmt::Each { var, list: iter.1, body },
                }
            }
            StmtKind::Unsafe(body) => {
                let calls = self.c_calls;
                let outside = std::mem::replace(&mut self.f.in_unsafe, true);
                let (body, e) = self.block(body);
                self.f.in_unsafe = outside;
                ends = e;
                if self.c_calls == calls || outside {
                    self.diags.push(
                        Diag::warning("este `unsafe` sobra", s.span)
                            .help("solo hace falta para llamar funciones de `extern`"),
                    );
                }
                Stmt::Block(body)
            }
            StmtKind::Match { value, arms, other } => {
                let (s, e) = self.match_stmt(value, arms, other.as_ref(), s.span);
                ends = e;
                s
            }
            StmtKind::Return(value) => {
                ends = true;
                Stmt::Return(self.ret_value(value.as_ref(), s.span))
            }
            StmtKind::Break | StmtKind::Continue => {
                let (word, out) = match s.kind {
                    StmtKind::Break => ("break", Stmt::Break),
                    _ => ("continue", Stmt::Continue),
                };
                if self.f.loops == 0 {
                    self.error(format!("`{word}` solo funciona dentro de un ciclo"), s.span);
                }
                out
            }
            StmtKind::Assert(e) => Stmt::Assert(self.want(e, &Ty::Bool), s.span),
            StmtKind::Expr(e) => {
                let v = self.discarded(e);
                ends = matches!(v.kind, Kind::Builtin("panic", _));
                Stmt::Expr(v)
            }
        };
        (Some(out), ends)
    }

    /// `a += b` cuando `a` es un `struct` que define la suma.
    fn assign_call(&mut self, place: Place, op: BinOp, value: &ast::Expr, span: Span) -> Option<Stmt> {
        let Some((func, mut types)) = self.operator(op, &place.ty) else {
            let msg = format!("`{}=` no funciona con {}", op.symbol(), self.show(&place.ty));
            self.error_help(msg, span, operator_help(op));
            self.expr(value, None);
            return None;
        };
        let sig = &self.d.sigs[func];
        let mut v = self.infer(&[(sig.params[1].1.clone(), value)], &mut types, &sig.ret, None);
        let types = self.chosen(types, &sig.generics, span)?;
        let ret = sig.ret.with(&types);
        if ret != place.ty && !has_bad(&ret) {
            let msg = format!(
                "esta operación entrega {}, pero la variable es {}",
                self.show(&ret),
                self.show(&place.ty)
            );
            self.error(msg, span);
        }
        Some(Stmt::AssignCall { place, func, types, value: v.pop()? })
    }

    /// `for clave, valor in diccionario`.
    fn for_pairs(&mut self, key: &Name, value: &Name, iter: &Iter, body: &ast::Block) -> Stmt {
        let (dict, span) = match iter {
            Iter::Each(e) => (self.value(e, None), e.span),
            Iter::Range(from, to) => {
                self.want(from, &Ty::Int);
                self.want(to, &Ty::Int);
                let span = from.span.to(to.span);
                self.error("un rango entrega un solo valor: usa un solo nombre", span);
                (Self::bad(span), span)
            }
        };
        let (k, v) = match &dict.ty {
            Ty::Dict(k, v) => ((**k).clone(), (**v).clone()),
            t => {
                if !has_bad(t) {
                    let msg =
                        format!("con dos nombres, `for` recorre un `dict`, pero esto es {}", self.show(t));
                    self.wrong_type(msg, &t.clone(), span);
                }
                (Ty::Bad, Ty::Bad)
            }
        };
        self.f.scopes.push(vec![]);
        let key = self.add_var(key, k, false, false);
        let value = self.add_var(value, v, false, false);
        let body = self.looped(body);
        self.f.scopes.pop();
        Stmt::Pairs { key, value, dict, body }
    }

    /// Una expresión cuyo valor no se usa. Un error, en cambio, no se ignora.
    fn discarded(&mut self, e: &ast::Expr) -> Expr {
        let v = self.expr(e, None);
        if let Ty::Result(_) = v.ty {
            self.error_help(
                "esto puede fallar y nadie revisa el error",
                e.span,
                "escribe `try` delante, o revísalo con `if let e = valor.error() { ... }`",
            );
        }
        v
    }

    fn ret_value(&mut self, value: Option<&ast::Expr>, span: Span) -> Option<Expr> {
        if has_hole(&self.f.ret) {
            // El primer `return` decide qué entrega una función como `(x) => { ... }`.
            let v = value.map(|e| self.value(e, None));
            self.f.ret = v.as_ref().map_or(Ty::Unit, |v| v.ty.clone());
            return v;
        }
        let ret = self.f.ret.clone();
        match value {
            Some(e) if ret == Ty::Unit => {
                self.expr(e, None);
                if self.f.top {
                    self.error("este bloque no entrega ningún valor", e.span);
                } else {
                    self.error_help(
                        "esta función no entrega ningún valor",
                        e.span,
                        "agrega `-> tipo` antes de la `{` de la función",
                    );
                }
                None
            }
            Some(e) => Some(self.want(e, &ret)),
            None => {
                if !matches!(ret, Ty::Unit | Ty::Bad) && ret != result(Ty::Unit) {
                    let msg = format!("este `return` necesita un valor de tipo {}", self.show(&ret));
                    self.error(msg, span);
                }
                None
            }
        }
    }

    fn match_stmt(
        &mut self,
        value: &ast::Expr,
        arms: &[ast::Arm],
        other: Option<&(Span, ast::Block)>,
        span: Span,
    ) -> (Stmt, bool) {
        let v = self.value(value, None);
        let ty = v.ty.clone();
        if !matches!(ty, Ty::Enum(..) | Ty::Int | Ty::Text | Ty::Bool | Ty::Bad) {
            let msg = format!("`match` no funciona con {}", self.show(&ty));
            self.wrong_type(msg, &ty, value.span);
        }
        let mut out = vec![];
        let mut seen: HashSet<String> = HashSet::default();
        let mut all_end = true;
        for arm in arms {
            self.f.scopes.push(vec![]);
            let (key, pattern) = self.pattern(arm, &ty);
            if !seen.insert(key.clone()) {
                self.error(format!("el caso `{key}` está repetido"), arm.span);
            }
            let (body, ends) = self.block(&arm.body);
            self.f.scopes.pop();
            all_end &= ends;
            if let Some(p) = pattern {
                out.push((p, body));
            }
        }
        let missing: Vec<String> = match &ty {
            Ty::Enum(i, _) => {
                let names = self.d.enums[*i].cases.iter().map(|c| c.0);
                names.filter(|n| !seen.contains(*n)).map(|n| format!("`{n}`")).collect()
            }
            Ty::Bool => {
                ["true", "false"].iter().filter(|b| !seen.contains(**b)).map(|b| format!("`{b}`")).collect()
            }
            Ty::Bad => vec![],
            _ => vec!["`else`".into()],
        };
        let other = match other {
            Some((span, block)) => {
                if missing.is_empty() && ty != Ty::Bad {
                    self.error("este `else` sobra: ya están todos los casos", *span);
                }
                let (b, ends) = self.block(block);
                all_end &= ends;
                b
            }
            None => {
                if !missing.is_empty() {
                    let msg = format!("a este `match` le falta {}", missing.join(", "));
                    let start = Span { end: value.span.end, ..span };
                    self.error_help(msg, start, "agrega lo que falta o un `else: ...` para el resto");
                }
                vec![]
            }
        };
        (Stmt::Match { value: v, arms: out, other }, all_end)
    }

    fn pattern(&mut self, arm: &ast::Arm, ty: &Ty) -> (String, Option<Pattern>) {
        let found = match &arm.pattern {
            ast::Pattern::Case(name, data) => {
                let Ty::Enum(i, args) = ty else {
                    for n in data {
                        self.add_var(n, Ty::Bad, false, false);
                    }
                    if *ty != Ty::Bad {
                        let msg = format!("`{}` no es un caso de {}", name.text, self.show(ty));
                        self.error(msg, name.span);
                    }
                    return (name.text.into(), None);
                };
                let e = &self.d.enums[*i];
                let case = e.cases.iter().position(|c| c.0 == name.text);
                let types: Vec<Ty> =
                    case.map_or(vec![], |c| e.cases[c].1.iter().map(|p| p.1.with(args)).collect());
                if case.is_none() {
                    self.error(format!("`{}` no tiene el caso `{}`", e.name, name.text), name.span);
                } else if types.len() != data.len() {
                    let msg = format!(
                        "`{}` tiene {}, pero aquí hay {}",
                        name.text,
                        count(types.len(), "dato"),
                        data.len()
                    );
                    self.error_help(msg, arm.span, "usa `_` para los que no necesites");
                }
                let mut locals = vec![];
                for (j, n) in data.iter().enumerate() {
                    let ty = types.get(j).cloned().unwrap_or(Ty::Bad);
                    locals.push(self.add_var(n, ty, false, false));
                }
                return (name.text.into(), case.map(|c| Pattern::Case(c, locals)));
            }
            ast::Pattern::Int(n) => (Ty::Int, n.to_string(), Pattern::Int(*n)),
            ast::Pattern::Text(s) => (Ty::Text, format!("{s:?}"), Pattern::Text(s.clone())),
            ast::Pattern::Bool(b) => (Ty::Bool, b.to_string(), Pattern::Bool(*b)),
        };
        if *ty != Ty::Bad && *ty != found.0 {
            let msg = format!("se esperaba un caso de {}, pero hay {}", self.show(ty), self.show(&found.0));
            self.error(msg, arm.span);
        }
        (found.1, Some(found.2))
    }

    /// Resuelve algo que se va a cambiar.
    fn place(&mut self, e: &ast::Expr) -> Option<Place> {
        match &e.kind {
            ExprKind::Var(name) => {
                let Some(v) = self.find(name) else {
                    let before = self.diags.len();
                    self.expr(e, None);
                    if self.diags.len() == before {
                        self.error_help(
                            format!("`{name}` no puede cambiar"),
                            e.span,
                            "lo que se define fuera de las funciones es fijo",
                        );
                    }
                    return None;
                };
                let local = v.id;
                if !v.mutable {
                    let help = if *name == "self" {
                        "declara la función con `var self`".to_string()
                    } else if v.captured {
                        format!("una función guarda su propia copia de `{name}`; entrega el valor nuevo con `return`")
                    } else if v.by_let {
                        format!("créalo con `var {name}` en vez de `let {name}`")
                    } else {
                        format!("haz una copia que pueda cambiar: `var copia = {name}`")
                    };
                    self.error_help(format!("`{name}` no puede cambiar"), e.span, help);
                    return None;
                }
                Some(Place { local, steps: vec![], ty: self.f.locals[local].1.clone() })
            }
            ExprKind::Field(recv, name) => {
                let mut p = self.place(recv)?;
                let (i, ty) = self.field(&p.ty, name)?;
                p.steps.push(Step::Field(i));
                p.ty = ty;
                Some(p)
            }
            ExprKind::Index(recv, index) => {
                let mut p = self.place(recv)?;
                if let Ty::Dict(k, v) = p.ty {
                    let key = self.want(index, &k);
                    p.steps.push(Step::Key(key, e.span));
                    p.ty = *v;
                    return Some(p);
                }
                let index = self.want(index, &Ty::Int);
                p.ty = self.element(&p.ty, recv.span)?;
                p.steps.push(Step::Index(index, e.span));
                Some(p)
            }
            _ => {
                self.error("esto no se puede cambiar; solo se puede cambiar una variable", e.span);
                None
            }
        }
    }

    fn field(&mut self, ty: &Ty, name: &Name) -> Option<(usize, Ty)> {
        let mut is_method = method(ty, name.text).is_some();
        if let Ty::Struct(s, args) = ty {
            let s = &self.d.structs[*s];
            if let Some(i) = s.fields.iter().position(|f| f.name == name.text) {
                return Some((i, s.fields[i].ty.with(args)));
            }
            is_method = s.methods.contains_key(name.text);
        }
        if !has_bad(ty) {
            let msg = format!("{} no tiene el campo `{}`", self.show(ty), name.text);
            if is_method {
                self.error_help(msg, name.span, format!("es una función: `.{}(...)`", name.text));
            } else {
                self.wrong_type(msg, ty, name.span);
            }
        }
        None
    }

    fn element(&mut self, ty: &Ty, span: Span) -> Option<Ty> {
        match ty {
            Ty::List(t) => return Some((**t).clone()),
            Ty::Bad => {}
            Ty::Text => self.error_help(
                "un `text` no se lee con `[ ]`",
                span,
                "usa `.chars()` para obtener la lista de sus letras",
            ),
            _ => {
                let msg =
                    format!("{} no se lee con `[ ]`; solo las listas y los diccionarios", self.show(ty));
                self.wrong_type(msg, ty, span);
            }
        }
        None
    }

    // ---- Expresiones ----

    fn bad(span: Span) -> Expr {
        Expr { kind: Kind::None, ty: Ty::Bad, span }
    }

    /// Una expresión que debe ser justo del tipo `ty`.
    fn want(&mut self, e: &ast::Expr, ty: &Ty) -> Expr {
        let v = self.expr(e, Some(ty));
        self.fit(v, ty)
    }

    fn fits(v: Expr, ty: &Ty) -> Result<Expr, Expr> {
        let span = v.span;
        let wrap = |f: fn(Box<Expr>) -> Kind, v| Expr { kind: f(Box::new(v)), ty: ty.clone(), span };
        if has_bad(&v.ty) || has_bad(ty) || v.ty == *ty {
            return Ok(v);
        }
        match ty {
            Ty::Float => match v.kind {
                // Un número entero escrito directamente sirve como `float`.
                Kind::Int(n) if n.unsigned_abs() <= 1 << 53 => {
                    Ok(Expr { kind: Kind::Float(n as f64), ty: Ty::Float, span })
                }
                _ => Err(v),
            },
            Ty::Opt(t) => Self::fits(v, t).map(|v| wrap(Kind::Some, v)),
            Ty::Result(_) if v.ty == Ty::Error => Ok(wrap(Kind::Fail, v)),
            Ty::Result(t) => Self::fits(v, t).map(|v| wrap(Kind::Ok, v)),
            _ => Err(v),
        }
    }

    fn fit(&mut self, v: Expr, ty: &Ty) -> Expr {
        let v = match Self::fits(v, ty) {
            Ok(v) => return v,
            Err(v) => v,
        };
        if let (Ty::Fn(..), Ty::Fn(..)) = (&v.ty, ty) {
            let msg = format!("se esperaba {}, pero esta función es {}", self.show(ty), self.show(&v.ty));
            self.error(msg, v.span);
            return Self::bad(v.span);
        }
        let msg = if v.ty == Ty::Unit {
            format!("se esperaba {}, pero esto no entrega ningún valor", self.show(ty))
        } else {
            format!("se esperaba {}, pero esto es {}", self.show(ty), self.show(&v.ty))
        };
        match (&v.ty, ty) {
            (Ty::Int, Ty::Float) => self.error_help(msg, v.span, "conviértelo con `float(...)`"),
            (Ty::Float, Ty::Int) => {
                self.error_help(msg, v.span, "conviértelo con `int(...)`, que entrega `int?`")
            }
            (Ty::Text, Ty::Int) => {
                self.error_help(msg, v.span, "conviértelo con `int(...)`, que entrega `int?`")
            }
            (Ty::Int | Ty::Float | Ty::Bool, Ty::Text) => {
                self.error_help(msg, v.span, "ponlo dentro de un texto: \"{valor}\"")
            }
            (t, _) => self.wrong_type(msg, &t.clone(), v.span),
        }
        Self::bad(v.span)
    }

    /// Una expresión que debe entregar algún valor.
    fn value(&mut self, e: &ast::Expr, expected: Option<&Ty>) -> Expr {
        let v = self.expr(e, expected);
        if v.ty == Ty::Unit {
            self.error("esto no entrega ningún valor", e.span);
            return Self::bad(e.span);
        }
        v
    }

    /// `expected` solo orienta a los valores sin tipo propio, como `none` y
    /// `[]`; quien llama revisa el resultado.
    fn expr(&mut self, e: &ast::Expr, expected: Option<&Ty>) -> Expr {
        let span = e.span;
        let make = |kind, ty| Expr { kind, ty, span };
        let expected = match expected {
            Some(Ty::Result(t)) => Some(&**t),
            t => t,
        };
        match &e.kind {
            ExprKind::Int(n) => make(Kind::Int(*n), Ty::Int),
            ExprKind::Float(n) => make(Kind::Float(*n), Ty::Float),
            ExprKind::Bool(b) => make(Kind::Bool(*b), Ty::Bool),
            ExprKind::None => {
                match expected {
                    Some(t @ Ty::Opt(_)) => return make(Kind::None, t.clone()),
                    Some(Ty::Bad) => {}
                    Some(Ty::Unit) => self.error("aquí no se puede usar `none`", span),
                    Some(t) => {
                        let msg = format!("se esperaba {}, que nunca es `none`", self.show(t));
                        let help = format!("para permitirlo usa el tipo `{}?`", self.d.show(t));
                        self.error_help(msg, span, help);
                    }
                    None => self.error_help(
                        "no se sabe de qué tipo es este `none`",
                        span,
                        "escribe el tipo, por ejemplo `let x: int? = none`",
                    ),
                }
                Self::bad(span)
            }
            ExprKind::Str(parts) => match parts.as_slice() {
                [] => make(Kind::Text(String::new()), Ty::Text),
                [StrPart::Lit(s)] => make(Kind::Text(s.clone()), Ty::Text),
                _ => {
                    let mut out = vec![];
                    for p in parts {
                        out.push(match p {
                            StrPart::Lit(s) => make(Kind::Text(s.clone()), Ty::Text),
                            StrPart::Code(e) => self.value(e, None),
                        });
                    }
                    make(Kind::Interp(out), Ty::Text)
                }
            },
            ExprKind::Var(name) => self.variable(name, expected, span),
            ExprKind::List(items) => self.list_literal(items, expected, span),
            ExprKind::Dict(pairs) => self.dict_literal(pairs, expected, span),
            ExprKind::Call(name, args) => self.call(name, args, expected, span),
            ExprKind::CallValue(f, args) => {
                let f = self.value(f, None);
                self.call_value(f, "esta función", args, span)
            }
            ExprKind::Closure(params, body) => self.closure(params, body, expected, span),
            ExprKind::Method(recv, name, args) => self.method_call(recv, name, args, expected, span),
            ExprKind::Field(recv, name) => {
                if let Some(e) = self.qualified(recv, name, None, expected, span) {
                    return e;
                }
                let r = self.value(recv, None);
                if r.ty == Ty::Error && name.text == "message" {
                    return make(Kind::Builtin("Error.message", vec![r]), Ty::Text);
                }
                match self.field(&r.ty, name) {
                    Some((i, ty)) => make(Kind::Field(Box::new(r), i), ty),
                    None => Self::bad(span),
                }
            }
            ExprKind::Index(recv, index) => {
                let r = self.value(recv, None);
                if let Ty::Dict(k, v) = &r.ty {
                    let (k, v) = ((**k).clone(), (**v).clone());
                    let key = self.want(index, &k);
                    return make(Kind::Builtin("dict.get", vec![r, key]), opt(v));
                }
                let i = self.want(index, &Ty::Int);
                match self.element(&r.ty, recv.span) {
                    Some(ty) => make(Kind::Index(Box::new(r), Box::new(i)), ty),
                    None => Self::bad(span),
                }
            }
            ExprKind::Neg(e) => {
                let v = self.value(e, None);
                match v.ty {
                    Ty::Int | Ty::Float => {
                        let ty = v.ty.clone();
                        make(Kind::Neg(Box::new(v)), ty)
                    }
                    Ty::Bad => v,
                    _ => {
                        let msg = format!("`-` no funciona con {}", self.show(&v.ty));
                        self.wrong_type(msg, &v.ty, span);
                        Self::bad(span)
                    }
                }
            }
            ExprKind::Not(e) => make(Kind::Not(Box::new(self.want(e, &Ty::Bool))), Ty::Bool),
            ExprKind::Try(e) => self.try_expr(e, span),
            ExprKind::Binary(op, l, r) => self.binary(*op, l, r, expected, span),
        }
    }

    fn variable(&mut self, name: &'static str, expected: Option<&Ty>, span: Span) -> Expr {
        if let Some(v) = self.find(name) {
            return Expr { kind: Kind::Local(v.id), ty: self.f.locals[v.id].1.clone(), span };
        }
        let msg = format!("no existe `{name}`");
        let item = self.d.scopes[self.module].names.get(name).map(|i| i.0);
        match item {
            _ if name == "self" => self.error("`self` solo existe en las funciones de un `struct`", span),
            _ if name == "_" => self.error("`_` descarta un dato; no se puede leer", span),
            Some(item @ (Item::Const(_) | Item::Func(_))) => {
                return self.named_value(item, name, expected, span)
            }
            Some(Item::Struct(_)) => {
                self.error_help(msg, span, format!("es un `struct`; créalo con `{name}(...)`"))
            }
            Some(Item::Enum(_)) => {
                self.error_help(msg, span, format!("es un `enum`; elige un caso con `{name}.caso`"))
            }
            Some(Item::Module(_)) => {
                self.error_help(msg, span, format!("es un archivo; usa algo suyo con `{name}.nombre`"))
            }
            None if FUNCTIONS.contains(&name) => {
                let help = format!("es una función; llámala con `{name}(...)`, o usa `(x) => {name}(x)`");
                self.error_help(msg, span, help)
            }
            None => {
                let lower = name.to_lowercase();
                match lower.as_str() {
                    "true" | "false" | "none" => {
                        self.error_help(msg, span, format!("se escribe `{lower}`, con minúscula"))
                    }
                    "null" | "nil" => self.error_help(msg, span, "un valor ausente es `none`"),
                    _ => self.error(msg, span),
                }
            }
        }
        Self::bad(span)
    }

    /// Una constante, o una función usada como valor.
    fn named_value(&mut self, item: Item, name: &str, expected: Option<&Ty>, span: Span) -> Expr {
        match item {
            Item::Const(i) => {
                let known = self.d.consts[i].ty.get().cloned();
                match known.or_else(|| const_type(self.d, i, &self.visiting)) {
                    Some(ty) => Expr { kind: Kind::Const(i), ty, span },
                    None => {
                        self.error(format!("`{name}` se calcula a partir de sí misma"), span);
                        Self::bad(span)
                    }
                }
            }
            Item::Func(i) if self.d.sigs[i].external.is_some() => {
                self.error_help(
                    format!("`{name}` está en C y no se puede usar como valor"),
                    span,
                    "escribe una función de Vampire que la llame",
                );
                Self::bad(span)
            }
            Item::Func(i) => {
                let sig = &self.d.sigs[i];
                let ty = Ty::Fn(sig.params.iter().map(|p| p.1.clone()).collect(), Box::new(sig.ret.clone()));
                let mut types = vec![HOLE; sig.generics.len()];
                if let Some(t) = expected {
                    unify(&ty, t, &mut types);
                }
                if types.contains(&HOLE) {
                    let args: Vec<_> =
                        (0..sig.params.len()).map(|i| ["a", "b", "c", "d"][i.min(3)]).collect();
                    let args = args.join(", ");
                    self.error_help(
                        format!("no se sabe con qué tipos se usa `{name}` aquí"),
                        span,
                        format!("escribe `({args}) => {name}({args})`, con el tipo de cada parámetro"),
                    );
                    return Self::bad(span);
                }
                Expr { ty: ty.with(&types), kind: Kind::Func(i, types), span }
            }
            _ => Self::bad(span),
        }
    }

    /// `(a, b) => ...`
    fn closure(
        &mut self,
        params: &[(Name, Option<ast::Type>)],
        body: &ClosureBody,
        expected: Option<&Ty>,
        span: Span,
    ) -> Expr {
        let expected = match expected {
            Some(Ty::Opt(t)) => Some(&**t),
            t => t,
        };
        let (known, ret) = match expected {
            Some(Ty::Fn(ps, _)) if ps.len() != params.len() => {
                let msg = format!(
                    "esta función recibe {}, pero se esperaba una que reciba {}",
                    count(params.len(), "valor"),
                    ps.len()
                );
                self.error(msg, span);
                return Self::bad(span);
            }
            Some(Ty::Fn(ps, r)) => (ps.to_vec(), (**r).clone()),
            _ => (vec![HOLE; params.len()], HOLE),
        };
        let mut types = vec![];
        for ((name, written), known) in params.iter().zip(known) {
            types.push(match written {
                Some(t) => self.written_type(t),
                None if has_hole(&known) => {
                    let help = format!("por ejemplo `({}: int) => ...`", name.text);
                    self.error_help(format!("no se sabe de qué tipo es `{}`", name.text), name.span, help);
                    Ty::Bad
                }
                None => known,
            });
        }
        let ret = if has_hole(&ret) { HOLE } else { ret };
        let in_unsafe = self.f.in_unsafe;
        let outer = std::mem::replace(&mut self.f, Frame { in_unsafe, ..Frame::new(ret, false) });
        self.outer.push(outer);
        for ((name, _), ty) in params.iter().zip(&types) {
            self.add_var(name, ty.clone(), false, false);
        }
        let body = match body {
            ClosureBody::Block(b) => {
                let (body, ends) = self.block(b);
                if self.f.ret == HOLE {
                    self.f.ret = Ty::Unit;
                }
                self.must_end(ends, "esta función", span);
                body
            }
            ClosureBody::Expr(e) => {
                let ret = self.f.ret.clone();
                if ret == Ty::Unit {
                    vec![Stmt::Expr(self.discarded(e))]
                } else if ret != HOLE {
                    vec![Stmt::Return(Some(self.want(e, &ret)))]
                } else {
                    let v = self.expr(e, None);
                    self.f.ret = v.ty.clone();
                    if v.ty == Ty::Unit {
                        vec![Stmt::Expr(v)]
                    } else {
                        vec![Stmt::Return(Some(v))]
                    }
                }
            }
        };
        let f = std::mem::replace(&mut self.f, self.outer.pop().unwrap());
        let ty = Ty::Fn(types.into(), Box::new(f.ret.clone()));
        let func = Func {
            name: "fn",
            module: self.module,
            params: params.len(),
            changes_self: false,
            locals: f.locals,
            captures: f.captures,
            ret: f.ret,
            body,
            external: None,
        };
        Expr { kind: Kind::Closure(Arc::new(func)), ty, span }
    }

    fn list_literal(&mut self, items: &[ast::Expr], expected: Option<&Ty>, span: Span) -> Expr {
        let expected = match expected {
            Some(Ty::Opt(t)) => Some(&**t),
            t => t,
        };
        if let (true, Some(t @ Ty::Dict(..))) = (items.is_empty(), expected) {
            return Expr { kind: Kind::Dict(vec![]), ty: t.clone(), span };
        }
        let mut elem = match expected {
            Some(Ty::List(t)) => Some((**t).clone()),
            _ => None,
        };
        let mut out = vec![];
        for i in items {
            let v = match &elem {
                Some(t) => self.want(i, &t.clone()),
                None => self.value(i, None),
            };
            elem.get_or_insert_with(|| v.ty.clone());
            out.push(v);
        }
        match elem {
            Some(t) => Expr { kind: Kind::List(out), ty: list(t), span },
            None => {
                if expected != Some(&Ty::Bad) {
                    self.error_help(
                        "no se sabe qué contiene esta lista vacía",
                        span,
                        "escribe el tipo, por ejemplo `var xs: list[int] = []` o `var d: dict[text, int] = []`",
                    );
                }
                Self::bad(span)
            }
        }
    }

    fn dict_literal(&mut self, pairs: &[(ast::Expr, ast::Expr)], expected: Option<&Ty>, span: Span) -> Expr {
        let expected = match expected {
            Some(Ty::Opt(t)) => Some(&**t),
            t => t,
        };
        let mut types = match expected {
            Some(Ty::Dict(k, v)) => Some(((**k).clone(), (**v).clone())),
            _ => None,
        };
        let known = types.is_some();
        let mut out = vec![];
        let mut seen: HashSet<String> = HashSet::default();
        for (key, value) in pairs {
            let (k, v) = match &types {
                Some((k, v)) => (self.want(key, &k.clone()), self.want(value, &v.clone())),
                None => (self.value(key, None), self.value(value, None)),
            };
            if types.is_none() {
                self.diags.extend(self.d.unmet(Bound::Key, &k.ty, k.span));
                if let Ty::Opt(_) = v.ty {
                    self.diags.push(optional_value(v.span));
                }
                types = Some((k.ty.clone(), v.ty.clone()));
            }
            let text = match &k.kind {
                Kind::Int(n) => Some(n.to_string()),
                Kind::Text(s) => Some(format!("{s:?}")),
                _ => None,
            };
            if let Some(t) = text {
                if !seen.insert(t.clone()) {
                    self.error(format!("la clave {t} está repetida"), k.span);
                }
            }
            out.push((k, v));
        }
        let (k, v) = types.unwrap_or((Ty::Bad, Ty::Bad));
        // Un tipo que no sirve como clave ya se informó; no se sigue con él.
        if !known && self.d.unmet(Bound::Key, &k, span).is_some() {
            return Self::bad(span);
        }
        Expr { kind: Kind::Dict(out), ty: Ty::Dict(Box::new(k), Box::new(v)), span }
    }

    fn try_expr(&mut self, e: &ast::Expr, span: Span) -> Expr {
        let v = self.expr(e, None);
        let ty = match &v.ty {
            Ty::Result(t) => (**t).clone(),
            Ty::Bad => return v,
            _ => {
                self.error("`try` sobra: esto no puede fallar", span);
                return v;
            }
        };
        if !self.f.top && !matches!(self.f.ret, Ty::Result(_) | Ty::Bad) {
            let help = match &self.f.ret {
                Ty::Unit => "agrega `-> none or Error` a la función".to_string(),
                t => format!("cambia lo que entrega la función a `{} or Error`", self.d.show(t)),
            };
            self.error_help("`try` pasa el error a quien llamó, y esta función no puede fallar", span, help);
        }
        Expr { kind: Kind::Try(Box::new(v)), ty, span }
    }

    fn binary(
        &mut self,
        op: BinOp,
        left: &ast::Expr,
        right: &ast::Expr,
        expected: Option<&Ty>,
        span: Span,
    ) -> Expr {
        let make = |l, r, ty| Expr { kind: Kind::Binary(op, Box::new(l), Box::new(r)), ty, span };
        match op {
            BinOp::And | BinOp::Or => {
                let l = self.want(left, &Ty::Bool);
                let r = self.want(right, &Ty::Bool);
                make(l, r, Ty::Bool)
            }
            BinOp::Default => {
                let l = self.value(left, None);
                let ty = match &l.ty {
                    Ty::Opt(t) | Ty::Result(t) if **t != Ty::Unit => (**t).clone(),
                    t => {
                        if *t != Ty::Bad {
                            let msg = format!("esto es {}, que siempre tiene un valor", self.show(t));
                            self.error_help(msg, left.span, "`??` es para valores que pueden faltar");
                        }
                        self.expr(right, expected);
                        return Self::bad(span);
                    }
                };
                let r = self.want(right, &ty);
                make(l, r, ty)
            }
            BinOp::Eq | BinOp::Ne => {
                // `none` y `[]` toman el tipo del otro lado.
                let guided = matches!(&left.kind, ExprKind::None)
                    || matches!(&left.kind, ExprKind::List(v) if v.is_empty());
                let (l, r) = if guided {
                    let r = self.value(right, None);
                    (self.value(left, Some(&r.ty)), r)
                } else {
                    let l = self.value(left, None);
                    let r = self.value(right, Some(&l.ty));
                    (l, r)
                };
                let (l, r) = self.same(l, r);
                if matches!(l.ty, Ty::Fn(..)) {
                    self.error("dos funciones no se pueden comparar", span);
                }
                make(l, r, Ty::Bool)
            }
            _ => {
                let hint = if op == BinOp::Add { expected } else { None };
                let l = self.value(left, hint);
                if let Some((func, mut types)) = self.operator(op, &l.ty) {
                    let sig = &self.d.sigs[func];
                    let param = sig.params[1].1.clone();
                    let mut args = self.infer(&[(param, right)], &mut types, &sig.ret, None);
                    args.insert(0, l);
                    let Some(types) = self.chosen(types, &sig.generics, span) else { return Self::bad(span) };
                    let ty = sig.ret.with(&types);
                    return Expr { kind: Kind::Call(func, types, args), ty, span };
                }
                let r = self.value(right, Some(&l.ty));
                if has_bad(&l.ty) || has_bad(&r.ty) {
                    return Self::bad(span);
                }
                for (v, e) in [(&l, left), (&r, right)] {
                    if !supports(op, &v.ty) {
                        let msg = format!("`{}` no funciona con {}", op.symbol(), self.show(&v.ty));
                        match v.ty {
                            Ty::Struct(..) if self.operator(op, &v.ty).is_some() => {
                                self.error_help(msg, e.span, "aquí el `struct` va a la izquierda: `v * 2.0`")
                            }
                            Ty::Struct(..) => self.error_help(msg, e.span, operator_help(op)),
                            _ => self.wrong_type(msg, &v.ty, e.span),
                        }
                        return Self::bad(span);
                    }
                }
                if op == BinOp::Add && (l.ty == Ty::Text) != (r.ty == Ty::Text) {
                    let msg = format!("no se puede sumar {} con {}", self.show(&l.ty), self.show(&r.ty));
                    self.error_help(msg, span, "arma el texto con llaves: \"total: {valor}\"");
                    return Self::bad(span);
                }
                let (l, r) = self.same(l, r);
                if has_bad(&l.ty) || has_bad(&r.ty) {
                    return Self::bad(span);
                }
                let compares = matches!(op, BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge);
                let ty = if compares { Ty::Bool } else { l.ty.clone() };
                make(l, r, ty)
            }
        }
    }

    /// Lleva dos valores al mismo tipo.
    fn same(&mut self, l: Expr, r: Expr) -> (Expr, Expr) {
        let ty = r.ty.clone();
        match Self::fits(l, &ty) {
            Ok(l) => (l, r),
            Err(l) => {
                let ty = l.ty.clone();
                let r = self.fit(r, &ty);
                (l, r)
            }
        }
    }

    /// La función de un `struct` que define `+`, `-`, `*` o `/`, y los tipos que
    /// ya se conocen por el objeto.
    fn operator(&self, op: BinOp, ty: &Ty) -> Option<(usize, Vec<Ty>)> {
        let Ty::Struct(s, args) = ty else { return None };
        let i = *self.d.structs[*s].methods.get(operator_name(op)?)?;
        let sig = &self.d.sigs[i];
        if sig.this != SelfKind::Read || sig.params.len() != 2 || sig.ret == Ty::Unit {
            return None;
        }
        let mut types = args.to_vec();
        types.resize(sig.generics.len(), HOLE);
        Some((i, types))
    }

    // ---- Tipos por elegir ----

    /// Revisa valores contra los tipos que pide una función, y de paso averigua
    /// en `types` los que faltan elegir.
    fn infer(
        &mut self,
        items: &[(Ty, &ast::Expr)],
        types: &mut [Ty],
        ret: &Ty,
        expected: Option<&Ty>,
    ) -> Vec<Expr> {
        let mut out: Vec<Option<Expr>> = items.iter().map(|_| None).collect();
        // Primero los valores que tienen tipo propio; `none`, `[]` y las
        // funciones sin tipos escritos se entienden con lo que aprendan los demás.
        for later in [false, true] {
            if later {
                if let Some(t) = expected {
                    unify(ret, t, types);
                }
            }
            for (i, (param, e)) in items.iter().enumerate() {
                if needs_hint(e) != later {
                    continue;
                }
                let want = param.with(types);
                let v = if !has_hole(&want) {
                    self.want(e, &want)
                } else {
                    let hint = matches!(e.kind, ExprKind::Closure(..) | ExprKind::Var(_)).then_some(&want);
                    let v = self.value(e, hint);
                    unify(param, &v.ty, types);
                    let want = param.with(types);
                    if has_hole(&want) {
                        v
                    } else {
                        self.fit(v, &want)
                    }
                };
                out[i] = Some(v);
            }
        }
        out.into_iter().map(Option::unwrap).collect()
    }

    /// Los tipos elegidos, si se pudieron averiguar todos y cumplen lo que se pide.
    fn chosen(&mut self, types: Vec<Ty>, generics: &[Ty], span: Span) -> Option<Vec<Ty>> {
        for (t, g) in types.iter().zip(generics) {
            if has_hole(t) {
                if self.diags.iter().all(|d| d.warning || d.span.start < span.start || d.span.end > span.end)
                {
                    self.error_help(
                        format!("no se sabe qué tipo es {} aquí", self.show(g)),
                        span,
                        "escribe el tipo de la variable, por ejemplo `let x: list[int] = ...`",
                    );
                }
                return None;
            }
            if let Some(d) = self.d.unmet(bound(g), t, span) {
                self.diags.push(d);
                return None;
            }
        }
        Some(types)
    }

    // ---- Llamadas ----

    /// Argumentos por posición. `None` acepta cualquier tipo.
    fn args(&mut self, name: &str, args: &[ast::Arg], params: &[Option<Ty>], span: Span) -> Vec<Expr> {
        if args.len() != params.len() {
            let msg =
                format!("`{name}` recibe {}, pero aquí hay {}", count(params.len(), "valor"), args.len());
            self.error(msg, span);
        }
        self.no_names(args);
        let mut out = vec![];
        for (i, a) in args.iter().enumerate() {
            out.push(match params.get(i) {
                Some(Some(t)) => self.want(&a.value, t),
                _ => self.value(&a.value, None),
            });
        }
        out
    }

    /// Revisa los argumentos de una llamada que ya tiene un error.
    fn check_args(&mut self, args: &[ast::Arg]) {
        for a in args.iter().filter(|a| !needs_hint(&a.value)) {
            self.expr(&a.value, None);
        }
    }

    fn no_names(&mut self, args: &[ast::Arg]) {
        for n in args.iter().filter_map(|a| a.name.as_ref()) {
            self.error_help(
                "los nombres solo se usan al crear un `struct`",
                n.span,
                "escribe solo el valor; importa su posición",
            );
        }
    }

    /// Llama a una función definida en Vampire. `this` es el objeto, si lo hay,
    /// y `types` los tipos que ya se conocen por él.
    fn call_func(
        &mut self,
        i: usize,
        this: Option<Expr>,
        mut types: Vec<Ty>,
        args: &[ast::Arg],
        expected: Option<&Ty>,
        span: Span,
    ) -> Expr {
        if self.d.sigs[i].external.is_some() {
            self.c_calls += 1;
            if !self.f.in_unsafe {
                self.error_help(
                    format!(
                        "`{}` está en C, donde Vampire no puede evitar errores de memoria",
                        self.d.sigs[i].name
                    ),
                    span,
                    "si la revisaste, ponla dentro de `unsafe { ... }`",
                );
            }
        }
        let Some((types, args)) = self.func_args(i, this.is_some(), &mut types, args, expected, span) else {
            return Self::bad(span);
        };
        let ty = self.d.sigs[i].ret.with(&types);
        let args = this.into_iter().chain(args).collect();
        Expr { kind: Kind::Call(i, types, args), ty, span }
    }

    fn func_args(
        &mut self,
        i: usize,
        method: bool,
        types: &mut Vec<Ty>,
        args: &[ast::Arg],
        expected: Option<&Ty>,
        span: Span,
    ) -> Option<(Vec<Ty>, Vec<Expr>)> {
        let sig = &self.d.sigs[i];
        types.resize(sig.generics.len(), HOLE);
        let params = &sig.params[method as usize..];
        if args.len() != params.len() {
            let msg = format!(
                "`{}` recibe {}, pero aquí hay {}",
                sig.name,
                count(params.len(), "valor"),
                args.len()
            );
            self.error(msg, span);
            self.check_args(args);
            return None;
        }
        self.no_names(args);
        let items: Vec<_> = params.iter().zip(args).map(|(p, a)| (p.1.clone(), &a.value)).collect();
        let out = self.infer(&items, types, &sig.ret, expected);
        let types = self.chosen(std::mem::take(types), &sig.generics, span)?;
        Some((types, out))
    }

    fn call_value(&mut self, f: Expr, name: &str, args: &[ast::Arg], span: Span) -> Expr {
        let (params, ret) = match &f.ty {
            Ty::Fn(ps, r) => (ps.iter().cloned().map(Some).collect::<Vec<_>>(), (**r).clone()),
            t => {
                if !has_bad(t) {
                    let msg = format!("{} no es una función, así que no se puede llamar", self.show(t));
                    self.wrong_type(msg, &t.clone(), f.span);
                }
                return Self::bad(span);
            }
        };
        let args = self.args(name, args, &params, span);
        Expr { kind: Kind::CallValue(Box::new(f), args), ty: ret, span }
    }

    fn call(&mut self, name: &Name, args: &[ast::Arg], expected: Option<&Ty>, span: Span) -> Expr {
        let make = |kind, ty| Expr { kind, ty, span };
        let text = name.text;
        if let Some(v) = self.find(text) {
            let ty = self.f.locals[v.id].1.clone();
            if matches!(ty, Ty::Fn(..)) {
                let f = Expr { kind: Kind::Local(v.id), ty, span: name.span };
                return self.call_value(f, text, args, span);
            }
        }
        let d = self.d;
        match d.scopes[self.module].names.get(text) {
            Some((item @ (Item::Func(_) | Item::Struct(_) | Item::Const(_)), _)) => {
                return self.call_item(*item, name, args, expected, span);
            }
            Some((Item::Enum(_), _)) => {
                let help = format!("elige un caso con `{text}.caso`");
                self.error_help(format!("`{text}` es un `enum`"), name.span, help);
                return Self::bad(span);
            }
            _ => {}
        }
        // Las de `parallel`, cuyo tipo depende de lo que reciben.
        if text == "native_start" && d.scopes[self.module].bundled {
            let args = self.args(text, args, &[None], span);
            let Some(Ty::Fn(_, result)) = args.first().map(|a| &a.ty) else { return Self::bad(span) };
            let ty = Ty::Fn(vec![Ty::Bool].into(), Box::new(opt((**result).clone())));
            return make(Kind::Builtin("native.start", args), ty);
        }
        if let ("native_channel", Some(ty), true) = (text, expected, d.scopes[self.module].bundled) {
            return make(Kind::Builtin("native.channel", vec![]), ty.clone());
        }
        if let Some((id, params, ret)) = native(text).filter(|_| d.scopes[self.module].bundled) {
            let params: Vec<_> = params.into_iter().map(Some).collect();
            return make(Kind::Builtin(id, self.args(text, args, &params, span)), ret);
        }
        let any = [None];
        match text {
            "print" => make(Kind::Builtin("print", self.args(text, args, &any, span)), Ty::Unit),
            "panic" => {
                let args = self.args(text, args, &[Some(Ty::Text)], span);
                make(Kind::Builtin("panic", args), Ty::Unit)
            }
            "Error" => {
                let args = self.args(text, args, &[Some(Ty::Text)], span);
                make(Kind::Builtin("Error", args), Ty::Error)
            }
            "input" => {
                let params = if args.is_empty() { vec![] } else { vec![Some(Ty::Text)] };
                make(Kind::Builtin("input", self.args(text, args, &params, span)), opt(Ty::Text))
            }
            "len" => {
                let args = self.args(text, args, &any, span);
                self.only(text, &args, |t| matches!(t, Ty::Text | Ty::List(_) | Ty::Dict(..)));
                make(Kind::Builtin("len", args), Ty::Int)
            }
            "abs" => {
                let args = self.args(text, args, &any, span);
                self.only(text, &args, is_number);
                let ty = args.first().map_or(Ty::Bad, |a| a.ty.clone());
                make(Kind::Builtin("abs", args), ty)
            }
            "max" | "min" => {
                let mut v = self.args(text, args, &[None, None], span);
                self.only(text, &v, is_number);
                if v.len() != 2 || v.iter().any(|a| has_bad(&a.ty)) {
                    return Self::bad(span);
                }
                let r = v.pop().unwrap();
                let l = v.pop().unwrap();
                let (l, r) = self.same(l, r);
                let ty = l.ty.clone();
                make(Kind::Builtin(if text == "max" { "max" } else { "min" }, vec![l, r]), ty)
            }
            "int" => {
                let args = self.args(text, args, &any, span);
                self.only(text, &args, |t| matches!(t, Ty::Text | Ty::Float));
                make(Kind::Builtin("int", args), opt(Ty::Int))
            }
            "float" => {
                let args = self.args(text, args, &any, span);
                self.only(text, &args, |t| matches!(t, Ty::Text | Ty::Int));
                let from_text = args.first().is_some_and(|a| a.ty == Ty::Text);
                let ty = if from_text { opt(Ty::Float) } else { Ty::Float };
                make(Kind::Builtin("float", args), ty)
            }
            _ => {
                let msg = format!("no existe la función `{text}`");
                match text {
                    "str" | "text" | "string" => {
                        self.error_help(msg, name.span, "ponlo dentro de un texto: \"{valor}\"")
                    }
                    "range" => self.error_help(msg, name.span, "un rango se escribe `0..10`"),
                    "open" => self.error_help(msg, name.span, "usa `files.read(...)` o `files.write(...)`"),
                    _ => self.error(msg, name.span),
                }
                self.check_args(args);
                Self::bad(span)
            }
        }
    }

    fn only(&mut self, name: &str, args: &[Expr], ok: fn(&Ty) -> bool) {
        for a in args {
            if !has_bad(&a.ty) && !ok(&a.ty) {
                let msg = format!("`{name}` no funciona con {}", self.show(&a.ty));
                self.wrong_type(msg, &a.ty, a.span);
            }
        }
    }

    fn call_item(
        &mut self,
        item: Item,
        name: &Name,
        args: &[ast::Arg],
        expected: Option<&Ty>,
        span: Span,
    ) -> Expr {
        match item {
            Item::Func(i) => self.call_func(i, None, vec![], args, expected, span),
            Item::Struct(i) => self.build(i, name, args, expected, span),
            Item::Const(_) => {
                let f = self.named_value(item, name.text, None, name.span);
                self.call_value(f, name.text, args, span)
            }
            _ => Self::bad(span),
        }
    }

    fn build(&mut self, i: usize, name: &Name, args: &[ast::Arg], expected: Option<&Ty>, span: Span) -> Expr {
        let def = &self.d.structs[i];
        let fields = &def.fields;
        let mut given: Vec<usize> = vec![];
        let mut items = vec![];
        let mut complete = true;
        for a in args {
            let Some(n) = &a.name else {
                let first = fields.first().map_or("campo", |f| f.name);
                self.error_help(
                    format!("al crear `{}` cada valor lleva el nombre de su campo", name.text),
                    a.value.span,
                    format!("escribe `{}({first}: ...)`", name.text),
                );
                complete = false;
                continue;
            };
            let Some(f) = fields.iter().position(|f| f.name == n.text) else {
                self.error(format!("`{}` no tiene el campo `{}`", name.text, n.text), n.span);
                continue;
            };
            if given.contains(&f) {
                self.error(format!("el campo `{}` está repetido", n.text), n.span);
            }
            given.push(f);
            items.push((fields[f].ty.clone(), &a.value));
        }
        let missing: Vec<_> = (0..fields.len())
            .filter(|f| !given.contains(f) && fields[*f].default.is_none())
            .map(|f| format!("`{}`", fields[f].name))
            .collect();
        if complete && !missing.is_empty() {
            self.error(format!("a `{}` le falta {}", name.text, missing.join(", ")), span);
            complete = false;
        }
        let mut types = vec![HOLE; def.generics.len()];
        let ret = Ty::Struct(i, def.generics.clone().into());
        let values = self.infer(&items, &mut types, &ret, expected);
        if !complete && types.contains(&HOLE) {
            return Self::bad(span);
        }
        let Some(types) = self.chosen(types, &def.generics, span) else { return Self::bad(span) };
        let mut out: Vec<(usize, Expr)> = given.iter().copied().zip(values).collect();
        for (f, field) in fields.iter().enumerate().filter(|(f, _)| !given.contains(f)) {
            if let Some(d) = field.default {
                let ty = field.ty.with(&types);
                out.push((f, Expr { kind: Kind::Call(d, types.clone(), vec![]), ty, span }));
            }
        }
        Expr { kind: Kind::New(out), ty: ret.with(&types), span }
    }

    /// `a.b` o `a.b(...)` cuando `a` no es un valor, sino un archivo importado,
    /// un permiso o un `enum`.
    fn qualified(
        &mut self,
        recv: &ast::Expr,
        name: &Name,
        args: Option<&[ast::Arg]>,
        expected: Option<&Ty>,
        span: Span,
    ) -> Option<Expr> {
        let d = self.d;
        // `archivo.Enum.Caso`
        if let ExprKind::Field(module, e) = &recv.kind {
            let ExprKind::Var(module) = &module.kind else { return None };
            if self.find(module).is_some() {
                return None;
            }
            let Some((Item::Module(m), _)) = d.scopes[self.module].names.get(module) else { return None };
            let Some((Item::Enum(i), public)) = d.scopes[*m].names.get(e.text) else { return None };
            if !public {
                self.diags.push(private(e));
            }
            return Some(self.case(*i, name, args, expected, span));
        }
        let ExprKind::Var(first) = &recv.kind else { return None };
        if self.find(first).is_some() {
            return None;
        }
        match d.scopes[self.module].names.get(first) {
            Some((Item::Enum(i), _)) => return Some(self.case(*i, name, args, expected, span)),
            Some((Item::Module(m), _)) => {
                match d.scopes[*m].names.get(name.text) {
                    Some((item @ (Item::Func(_) | Item::Struct(_) | Item::Const(_)), public)) => {
                        if !public {
                            self.diags.push(private(name));
                        }
                        if let Some(args) = args {
                            return Some(self.call_item(*item, name, args, expected, span));
                        }
                        if !matches!(item, Item::Struct(_)) {
                            return Some(self.named_value(*item, name.text, expected, span));
                        }
                        let help = format!("escribe `{first}.{}(...)`", name.text);
                        self.error_help(format!("a `{}` le faltan los paréntesis", name.text), span, help);
                    }
                    Some((Item::Enum(_), _)) => {
                        self.error(format!("`{}` es un `enum`; elige uno de sus casos", name.text), span)
                    }
                    _ => self.error(format!("`{first}` no tiene `{}`", name.text), name.span),
                }
                return Some(Self::bad(span));
            }
            _ => {}
        }
        let (permission, _) = PERMISSIONS.iter().find(|p| p.0 == *first)?;
        let Some((id, params, ret)) = guarded(permission, name.text) else {
            self.error(format!("`{permission}` no tiene `{}`", name.text), name.span);
            return Some(Self::bad(span));
        };
        self.used.insert(permission);
        if !d.scopes[self.module].uses.iter().any(|(p, _)| p == permission) {
            let help = format!("agrega `use {permission}` en la cabecera, entre las líneas `---`");
            self.error_help(format!("`{id}` necesita el permiso `{permission}`"), span, help);
        }
        let Some(args) = args else {
            self.error_help(
                format!("a `{id}` le faltan los paréntesis"),
                span,
                format!("escribe `{id}(...)`"),
            );
            return Some(Self::bad(span));
        };
        let params: Vec<_> = params.into_iter().map(Some).collect();
        let args = self.args(id, args, &params, span);
        Some(Expr { kind: Kind::Builtin(id, args), ty: ret, span })
    }

    fn case(
        &mut self,
        i: usize,
        name: &Name,
        args: Option<&[ast::Arg]>,
        expected: Option<&Ty>,
        span: Span,
    ) -> Expr {
        let e = &self.d.enums[i];
        let Some(c) = e.cases.iter().position(|c| c.0 == name.text) else {
            self.error(format!("`{}` no tiene el caso `{}`", e.name, name.text), name.span);
            return Self::bad(span);
        };
        let params = &e.cases[c].1;
        if params.is_empty() && args.is_some() {
            self.error(format!("el caso `{}` no lleva datos: quita los paréntesis", name.text), span);
        }
        let args = args.unwrap_or(&[]);
        if args.len() != params.len() && !params.is_empty() {
            let msg = format!(
                "`{}` recibe {}, pero aquí hay {}",
                name.text,
                count(params.len(), "valor"),
                args.len()
            );
            self.error(msg, span);
            return Self::bad(span);
        }
        self.no_names(args);
        let items: Vec<_> = params.iter().zip(args).map(|(p, a)| (p.1.clone(), &a.value)).collect();
        let mut types = vec![HOLE; e.generics.len()];
        let ret = Ty::Enum(i, e.generics.clone().into());
        let values = self.infer(&items, &mut types, &ret, expected);
        let Some(types) = self.chosen(types, &e.generics, span) else { return Self::bad(span) };
        Expr { kind: Kind::Case(c, values), ty: ret.with(&types), span }
    }

    fn method_call(
        &mut self,
        recv: &ast::Expr,
        name: &Name,
        args: &[ast::Arg],
        expected: Option<&Ty>,
        span: Span,
    ) -> Expr {
        if let Some(e) = self.qualified(recv, name, Some(args), expected, span) {
            return e;
        }
        let make = |kind, ty| Expr { kind, ty, span };
        if let Some(e) = self.change_call(recv, name, args, expected, span) {
            return e;
        }
        let r = self.value(recv, None);
        if let Ty::Struct(s, types) = &r.ty {
            let def = &self.d.structs[*s];
            if let Some(&i) = def.methods.get(name.text) {
                if self.d.sigs[i].this == SelfKind::Change {
                    self.place(recv);
                    return Self::bad(span);
                }
                let types = types.to_vec();
                return self.call_func(i, Some(r), types, args, expected, span);
            }
            // Un campo que guarda una función.
            if let Some(f) = def.fields.iter().position(|f| f.name == name.text) {
                let ty = def.fields[f].ty.with(types);
                let f = Expr { kind: Kind::Field(Box::new(r), f), ty, span: recv.span.to(name.span) };
                return self.call_value(f, name.text, args, span);
            }
        }
        if let (Ty::Text, Some(m)) = (&r.ty, self.d.auto[1]) {
            if let Some((Item::Func(i), true)) = self.d.scopes[m].names.get(name.text) {
                return self.call_func(*i, Some(r), vec![], args, expected, span);
            }
        }
        if let (Ty::List(t), Some(m)) = (&r.ty, self.d.auto[0]) {
            if let Some((Item::Func(i), true)) = self.d.scopes[m].names.get(name.text) {
                // El primer parámetro de estas funciones siempre es la lista.
                let mut types = vec![HOLE; self.d.sigs[*i].generics.len()];
                unify(&self.d.sigs[*i].params[0].1, &r.ty, &mut types);
                if let Some(d) = self.d.unmet(bound(&self.d.sigs[*i].generics[0]), t, recv.span) {
                    self.diags.push(d);
                    return Self::bad(span);
                }
                return self.call_func(*i, Some(r), types, args, expected, span);
            }
        }
        match method(&r.ty, name.text) {
            Some(m) if m.changes => {
                self.place(recv);
                Self::bad(span)
            }
            Some(m) => {
                let params: Vec<_> = m.params.into_iter().map(Some).collect();
                let mut all = vec![r];
                all.extend(self.args(name.text, args, &params, span));
                make(Kind::Builtin(m.id, all), m.ret)
            }
            None => {
                if !has_bad(&r.ty) {
                    let msg = format!("{} no tiene la función `{}`", self.show(&r.ty), name.text);
                    match name.text {
                        "append" => self.error_help(msg, name.span, "para agregar al final usa `.push(...)`"),
                        "len" | "length" | "size" => self.error_help(msg, name.span, "usa `len(...)`"),
                        "get" | "has" if matches!(r.ty, Ty::Dict(..)) => self.error_help(
                            msg,
                            name.span,
                            "usa `d[clave]` para leer y `.contains(clave)` para saber si está",
                        ),
                        _ => self.wrong_type(msg, &r.ty, name.span),
                    }
                }
                self.check_args(args);
                Self::bad(span)
            }
        }
    }

    /// Una llamada que cambia el lugar donde se hace, como `xs.push(1)`. Se
    /// resuelve antes de leer el objeto, porque leer `d[clave]` entrega un
    /// opcional, mientras que para cambiarlo la clave tiene que existir.
    fn change_call(
        &mut self,
        recv: &ast::Expr,
        name: &Name,
        args: &[ast::Arg],
        expected: Option<&Ty>,
        span: Span,
    ) -> Option<Expr> {
        let ty = self.place_type(recv)?;
        if let Ty::Struct(s, types) = ty {
            let mut types = types.to_vec();
            let i = *self.d.structs[s].methods.get(name.text)?;
            if self.d.sigs[i].this != SelfKind::Change {
                return None;
            }
            let place = self.place(recv);
            let args = self.func_args(i, true, &mut types, args, expected, span);
            let (Some(place), Some((types, args))) = (place, args) else { return Some(Self::bad(span)) };
            let ty = self.d.sigs[i].ret.with(&types);
            return Some(Expr { kind: Kind::CallChange(i, types, Box::new(place), args), ty, span });
        }
        let m = method(&ty, name.text).filter(|m| m.changes)?;
        let params: Vec<_> = m.params.into_iter().map(Some).collect();
        let place = self.place(recv);
        let args = self.args(name.text, args, &params, span);
        let call = |p| Expr { kind: Kind::Change(m.id, Box::new(p), args), ty: m.ret, span };
        Some(place.map_or_else(|| Self::bad(span), call))
    }

    /// El tipo de una variable o de una parte de ella, sin informar errores.
    fn place_type(&mut self, e: &ast::Expr) -> Option<Ty> {
        match &e.kind {
            ExprKind::Var(name) => {
                let id = self.find(name)?.id;
                Some(self.f.locals[id].1.clone())
            }
            ExprKind::Field(recv, name) => match self.place_type(recv)? {
                Ty::Struct(s, args) => {
                    let mut fields = self.d.structs[s].fields.iter();
                    fields.find(|f| f.name == name.text).map(|f| f.ty.with(&args))
                }
                _ => None,
            },
            ExprKind::Index(recv, _) => match self.place_type(recv)? {
                Ty::List(t) => Some(*t),
                Ty::Dict(_, v) => Some(*v),
                _ => None,
            },
            _ => None,
        }
    }
}

/// Si para entender `e` hace falta saber qué tipo se espera.
fn needs_hint(e: &ast::Expr) -> bool {
    match &e.kind {
        ExprKind::None => true,
        ExprKind::List(v) => v.is_empty(),
        ExprKind::Closure(params, _) => params.iter().any(|p| p.1.is_none()),
        _ => false,
    }
}

/// Compara un tipo con partes por elegir contra uno real, y anota en `types`
/// las partes que aún no se conocen.
fn unify(pattern: &Ty, t: &Ty, types: &mut [Ty]) {
    match (pattern, t) {
        (Ty::Param(i, ..), _) => {
            if let Some(slot) = types.get_mut(*i).filter(|s| **s == HOLE) {
                if !has_hole(t) && !has_bad(t) {
                    *slot = t.clone();
                }
            }
        }
        (Ty::List(a), Ty::List(b)) | (Ty::Opt(a), Ty::Opt(b)) | (Ty::Result(a), Ty::Result(b)) => {
            unify(a, b, types)
        }
        (Ty::Dict(a, b), Ty::Dict(c, d)) => {
            unify(a, c, types);
            unify(b, d, types);
        }
        (Ty::Struct(i, a), Ty::Struct(j, b)) | (Ty::Enum(i, a), Ty::Enum(j, b)) if i == j => {
            a.iter().zip(b.iter()).for_each(|(a, b)| unify(a, b, types))
        }
        (Ty::Fn(a, r), Ty::Fn(b, s)) => {
            a.iter().zip(b.iter()).for_each(|(a, b)| unify(a, b, types));
            unify(r, s, types);
        }
        (Ty::Result(_), Ty::Error) => {}
        // Un valor también sirve donde se espera uno opcional o que puede fallar.
        (Ty::Opt(a) | Ty::Result(a), _) => unify(a, t, types),
        _ => {}
    }
}

/// La función de un `struct` que da sentido a cada operador.
fn operator_name(op: BinOp) -> Option<&'static str> {
    Some(match op {
        BinOp::Add => "add",
        BinOp::Sub => "sub",
        BinOp::Mul => "mul",
        BinOp::Div => "div",
        _ => return None,
    })
}

fn operator_help(op: BinOp) -> String {
    match operator_name(op) {
        Some(n) => {
            format!("para usar `{}`, define `fn {n}(self, otro: ...) -> ...` en el `struct`", op.symbol())
        }
        None => "ese operador no se puede definir".into(),
    }
}

fn supports(op: BinOp, t: &Ty) -> bool {
    match op {
        BinOp::Add => is_number(t) || matches!(t, Ty::Text | Ty::List(_)),
        BinOp::Sub | BinOp::Mul | BinOp::Div | BinOp::Rem => is_number(t),
        BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge => is_ordered(t),
        _ => true,
    }
}

/// Si algún `break` de estas instrucciones sale del ciclo que las rodea.
fn has_break(b: &[Stmt]) -> bool {
    b.iter().any(|s| match s {
        Stmt::Break => true,
        Stmt::If { then, other, .. } => has_break(then) || has_break(other),
        Stmt::Match { arms, other, .. } => arms.iter().any(|a| has_break(&a.1)) || has_break(other),
        _ => false,
    })
}
