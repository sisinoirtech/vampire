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
    /// Los ciclos que rodean esta instrucción, con su nombre si lo tienen.
    loops: Vec<Option<&'static str>>,
    /// Lo que entrega cada `yield`.
    yields: Option<Ty>,
    /// Está dentro de un `defer`, de donde no se puede salir.
    in_defer: bool,
    /// Está dentro de un bloque `unsafe`.
    in_unsafe: bool,
    captures: Vec<(usize, usize)>,
}

impl Frame {
    fn new(ret: Ty, top: bool) -> Frame {
        Frame {
            locals: vec![],
            scopes: vec![vec![]],
            ret,
            top,
            loops: vec![],
            yields: None,
            in_defer: false,
            in_unsafe: false,
            captures: vec![],
        }
    }
}

/// La variable donde dejan su valor las ramas de un `if` o `match`.
struct Slot {
    id: usize,
    /// Se decide con la primera rama que entrega algo.
    ty: Option<Ty>,
}

/// Nombres de variables internas que guardan las posiciones de `g[x, y] += 1`.
const INDEX_NAMES: [&str; 6] = ["?0", "?1", "?2", "?3", "?4", "?5"];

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
                if f.yields {
                    b.f.yields = yielded(&sig.ret).or(Some(Ty::Bad));
                    b.f.ret = Ty::Unit;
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
            ret: if b.f.yields.is_some() { sig.ret.clone() } else { b.f.ret },
            body,
            external: sig.external.clone(),
            yields: b.f.yields,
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
    /// Le dice al editor qué se puede nombrar aquí: las variables a la vista y lo
    /// del archivo.
    fn name_hints(&mut self) {
        let mut out: Vec<ask::Hint> = vec![];
        for f in self.outer.iter().chain([&self.f]).rev() {
            for v in f.scopes.iter().flatten().rev() {
                if !out.iter().any(|h| h.name == v.name) && !v.name.is_empty() {
                    let word = if v.mutable { "var" } else { "let" };
                    let detail = format!("{word} {}: {}", v.name, self.d.show(&f.locals[v.id].1));
                    out.push(ask::Hint { name: v.name.into(), kind: "variable", detail, at: Some(v.name) });
                }
            }
        }
        out.extend(self.d.name_hints(self.module));
        ask::found(out);
    }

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

    /// Una variable interna, que el código no puede nombrar.
    fn hidden(&mut self, ty: Ty) -> usize {
        self.f.locals.push(("tmp", ty));
        self.f.locals.len() - 1
    }

    fn local(&self, id: usize, span: Span) -> Expr {
        Expr { kind: Kind::Local(id), ty: self.f.locals[id].1.clone(), span }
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
            ends |= self.stmt(s, &mut out);
        }
        self.f.scopes.pop();
        (out, ends)
    }

    fn looped(&mut self, body: &ast::Block, label: &Option<Name>) -> Vec<Stmt> {
        self.f.loops.push(label.as_ref().map(|l| l.text));
        let (body, _) = self.block(body);
        self.f.loops.pop();
        body
    }

    // ---- `if` y `match` como valor ----

    /// Un bloque que termina en un valor, si hay dónde dejarlo.
    fn value_block(&mut self, b: &ast::Block, slot: &mut Option<Slot>, span: Span) -> (Vec<Stmt>, bool) {
        let Some(to) = slot else { return self.block(b) };
        self.f.scopes.push(vec![]);
        let mut ends = false;
        let mut out = vec![];
        let span = b.last().map_or(span, |s| s.span);
        for (i, s) in b.iter().enumerate() {
            if i + 1 < b.len() {
                ends |= self.stmt(s, &mut out);
                continue;
            }
            match &s.kind {
                StmtKind::Expr(e) => {
                    let v = match to.ty.clone() {
                        Some(t) => {
                            let v = self.expr(e, Some(&t));
                            let panics = matches!(v.kind, Kind::Builtin("panic", _));
                            if panics {
                                v
                            } else {
                                self.fit(v, &t)
                            }
                        }
                        None => self.expr(e, None),
                    };
                    if matches!(v.kind, Kind::Builtin("panic", _)) {
                        ends = true;
                        out.push(Stmt::Expr(v));
                    } else {
                        if to.ty.is_none() && v.ty != Ty::Unit {
                            to.ty = Some(v.ty.clone());
                        }
                        out.push(if v.ty == Ty::Unit { Stmt::Expr(v) } else { Stmt::Set(to.id, v) });
                    }
                }
                StmtKind::If { cond, then, other: Some(other) } => {
                    ends |= self.if_value(cond, then, other, slot, s.span, &mut out);
                }
                StmtKind::Match { value, arms, other } => {
                    let (s, e) = self.match_stmt(value, arms, other.as_ref(), s.span, slot);
                    out.push(s);
                    ends |= e;
                }
                StmtKind::Block(b) => {
                    let (b, e) = self.value_block(b, slot, s.span);
                    out.push(Stmt::Block(b));
                    ends |= e;
                }
                _ => {
                    let e = self.stmt(s, &mut out);
                    if !e && !ends && slot.as_ref().is_some_and(|s| s.ty.is_some()) {
                        self.error("esta rama no entrega ningún valor", s.span);
                    }
                    ends |= e;
                }
            }
            break;
        }
        if b.is_empty() && slot.as_ref().is_some_and(|s| s.ty.is_some()) {
            self.error("esta rama no entrega ningún valor", span);
        }
        self.f.scopes.pop();
        (out, ends)
    }

    fn if_value(
        &mut self,
        cond: &ast::Cond,
        then: &ast::Block,
        other: &ast::Block,
        slot: &mut Option<Slot>,
        span: Span,
        out: &mut Vec<Stmt>,
    ) -> bool {
        // Si la primera rama es `0` o `none`, la otra sabe mejor de qué tipo son.
        let first = open(slot) && weak(then) && !weak(other);
        let before = first.then(|| self.value_block(other, slot, span));
        self.f.scopes.push(vec![]);
        let cond = self.cond(cond);
        let (then, a) = self.value_block(then, slot, span);
        self.f.scopes.pop();
        let (other, b) = before.unwrap_or_else(|| self.value_block(other, slot, span));
        out.push(Stmt::If { cond, then, other });
        a && b
    }

    /// Junta unas instrucciones que dejan su valor en `slot`.
    fn block_value(&mut self, stmts: Vec<Stmt>, slot: Option<Slot>, span: Span) -> Expr {
        let slot = slot.unwrap();
        let ty = slot.ty.unwrap_or(Ty::Unit);
        self.f.locals[slot.id].1 = ty.clone();
        let id = (ty != Ty::Unit).then_some(slot.id);
        Expr { kind: Kind::Block(stmts, id), ty, span }
    }

    fn slot(&mut self, expected: Option<&Ty>) -> Option<Slot> {
        let ty = expected.filter(|t| !has_hole(t) && **t != Ty::Unit).cloned();
        Some(Slot { id: self.hidden(ty.clone().unwrap_or(Ty::Unit)), ty })
    }

    /// `valor?.campo`: si no hay valor, el resultado es `none`.
    fn chain(&mut self, recv: &ast::Expr, rest: &ast::Expr, span: Span) -> Expr {
        let r = self.value(recv, None);
        let inner = match &r.ty {
            Ty::Opt(t) => (**t).clone(),
            t => {
                if !has_bad(t) {
                    let msg = format!("esto es {}, que siempre tiene un valor", self.show(t));
                    self.error_help(msg, recv.span, "usa `.` en vez de `?.`");
                }
                return Self::bad(span);
            }
        };
        self.f.scopes.push(vec![]);
        let var = self.add_var(&Name { text: "?", span: recv.span }, inner, false, false);
        let v = self.expr(rest, None);
        self.f.scopes.pop();
        let mut slot = self.slot(None);
        let id = slot.as_ref().unwrap().id;
        if v.ty == Ty::Unit {
            let s = Stmt::If { cond: Cond::Let(var, r), then: vec![Stmt::Expr(v)], other: vec![] };
            return self.block_value(vec![s], slot, span);
        }
        if has_bad(&v.ty) {
            return Self::bad(span);
        }
        let ty = if let Ty::Opt(_) = v.ty { v.ty.clone() } else { opt(v.ty.clone()) };
        slot.as_mut().unwrap().ty = Some(ty.clone());
        let v = self.fit(v, &ty);
        let none = Expr { kind: Kind::None, ty, span };
        let s = Stmt::If {
            cond: Cond::Let(var, r),
            then: vec![Stmt::Set(id, v)],
            other: vec![Stmt::Set(id, none)],
        };
        self.block_value(vec![s], slot, span)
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

    /// Agrega la instrucción a `to`. Entrega si la ejecución nunca pasa de ella.
    fn stmt(&mut self, s: &ast::Stmt, to: &mut Vec<Stmt>) -> bool {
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
            StmtKind::Unpack { names, by_field, mutable, value } => {
                let v = self.value(value, None);
                let id = self.hidden(v.ty.clone());
                to.push(Stmt::Let(id, v));
                self.unpack(names, *by_field, *mutable, id, value.span, to);
                return false;
            }
            StmtKind::Assign { target, op: None, value } if matches!(target.kind, ExprKind::Tuple(_)) => {
                let ExprKind::Tuple(targets) = &target.kind else { unreachable!() };
                let v = self.value(value, None);
                let types = match &v.ty {
                    Ty::Struct(i, ts) if self.d.structs[*i].tuple && ts.len() == targets.len() => ts.to_vec(),
                    t => {
                        if !has_bad(t) {
                            let msg = format!("hay {} para {}", count(targets.len(), "lugar"), self.show(t));
                            self.error(msg.replace("lugars", "lugares"), s.span);
                        }
                        return false;
                    }
                };
                let id = self.hidden(v.ty.clone());
                let mut out = vec![Stmt::Let(id, v)];
                for (i, (t, ty)) in targets.iter().zip(types).enumerate() {
                    if matches!(t.kind, ExprKind::Var("_")) {
                        continue;
                    }
                    let Some(place) = self.place(t) else { continue };
                    let part = Kind::Field(Box::new(self.local(id, value.span)), i);
                    let value = self.fit(Expr { kind: part, ty, span: t.span }, &place.ty);
                    out.push(Stmt::Assign { place, op: None, value, span: s.span });
                }
                Stmt::Block(out)
            }
            StmtKind::Assign { target, op: Some(BinOp::Default), value } => {
                // Solo cambia si no había valor.
                let none = ast::Expr { kind: ExprKind::None, span: target.span };
                let kind = ExprKind::Binary(BinOp::Eq, Box::new(target.clone()), Box::new(none));
                let cond = ast::Cond::Expr(ast::Expr { kind, span: target.span });
                let kind = StmtKind::Assign { target: target.clone(), op: None, value: value.clone() };
                let kind = StmtKind::If { cond, then: vec![ast::Stmt { kind, span: s.span }], other: None };
                return self.stmt(&ast::Stmt { kind, span: s.span }, to);
            }
            StmtKind::Assign { target, op, value } => {
                if let ExprKind::Index(recv, index) = &target.kind {
                    if let Some(Ty::Struct(..) | Ty::Enum(..)) = self.place_type(recv) {
                        return self.set_index(recv, index, *op, value, s.span, to);
                    }
                }
                let Some(place) = self.place(target) else {
                    self.expr(value, None);
                    return false;
                };
                if let (Some(op), Ty::Struct(..) | Ty::Enum(..)) = (op, &place.ty) {
                    to.extend(self.assign_call(place, *op, value, s.span));
                    return false;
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
            StmtKind::While { cond, body, label } => {
                self.f.scopes.push(vec![]);
                let cond = self.cond(cond);
                let body = self.looped(body, label);
                self.f.scopes.pop();
                let forever = matches!(&cond, Cond::Bool(Expr { kind: Kind::Bool(true), .. }));
                ends = forever && !has_break(&body, 0);
                Stmt::While { cond, body }
            }
            StmtKind::For(f) => {
                let ast::For { name, second, unpack, label, iter, body } = &**f;
                let (from, to, step, inclusive) = match iter {
                    Iter::Range { from, to, step, inclusive } => (from, to, step, inclusive),
                    Iter::Each(e) => {
                        let s = self.for_each(name, second.as_ref(), unpack, label, e, body);
                        to.push(s);
                        return false;
                    }
                };
                let from = self.want(from, &Ty::Int);
                let to = self.want(to, &Ty::Int);
                let step = step.as_ref().map(|s| Box::new(self.want(s, &Ty::Int)));
                let span = from.span.to(to.span);
                if let Some(s) = step.as_ref().filter(|s| matches!(s.kind, Kind::Int(0))) {
                    self.error("con `step 0` este ciclo no avanzaría nunca", s.span);
                }
                if second.is_some() || unpack[0].is_some() {
                    self.error("un rango entrega un solo valor: usa un solo nombre", span);
                }
                self.f.scopes.push(vec![]);
                let var = self.add_var(name, Ty::Int, false, false);
                let body = self.looped(body, label);
                self.f.scopes.pop();
                Stmt::Range { var, from, to, step, inclusive: *inclusive, body, span }
            }
            StmtKind::Block(b) => {
                let (b, e) = self.block(b);
                ends = e;
                Stmt::Block(b)
            }
            StmtKind::Defer(b) => {
                let loops = std::mem::take(&mut self.f.loops);
                let outside = std::mem::replace(&mut self.f.in_defer, true);
                let (b, _) = self.block(b);
                self.f.in_defer = outside;
                self.f.loops = loops;
                Stmt::Defer(b)
            }
            StmtKind::Yield(e) => {
                if self.f.in_defer {
                    self.error("`yield` no puede ir dentro de un `defer`", s.span);
                }
                let ty = self.f.yields.clone().unwrap_or(Ty::Bad);
                Stmt::Yield(self.want(e, &ty))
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
                let (s, e) = self.match_stmt(value, arms, other.as_ref(), s.span, &mut None);
                ends = e;
                s
            }
            StmtKind::Return(value) => {
                ends = true;
                Stmt::Return(self.ret_value(value.as_ref(), s.span))
            }
            StmtKind::Break(label) | StmtKind::Continue(label) => {
                let stops = matches!(s.kind, StmtKind::Break(_));
                let word = if stops { "break" } else { "continue" };
                let mut level = 0;
                if self.f.loops.is_empty() {
                    self.error(format!("`{word}` solo funciona dentro de un ciclo"), s.span);
                } else if let Some(l) = label {
                    match self.f.loops.iter().rev().position(|x| *x == Some(l.text)) {
                        Some(n) => level = n,
                        None => self.error_help(
                            format!("ningún ciclo de los que rodean esto se llama `{}`", l.text),
                            l.span,
                            format!("ponle el nombre antes: `{}: for ...`", l.text),
                        ),
                    }
                }
                ends = true;
                if stops {
                    Stmt::Break(level)
                } else {
                    Stmt::Continue(level)
                }
            }
            StmtKind::Assert(e) => Stmt::Assert(self.want(e, &Ty::Bool), s.span),
            StmtKind::Expr(e) => {
                let v = self.discarded(e);
                ends = matches!(v.kind, Kind::Builtin("panic", _));
                Stmt::Expr(v)
            }
        };
        to.push(out);
        ends
    }

    /// Crea una variable por cada parte de la variable interna `id`.
    fn unpack(
        &mut self,
        names: &[Name],
        by_field: bool,
        mutable: bool,
        id: usize,
        span: Span,
        to: &mut Vec<Stmt>,
    ) {
        let ty = self.f.locals[id].1.clone();
        let mut parts = vec![];
        match &ty {
            Ty::Struct(..) if by_field => {
                for n in names {
                    parts.push(self.field(&ty, n));
                }
            }
            Ty::Struct(i, ts) if self.d.structs[*i].tuple && ts.len() == names.len() => {
                parts.extend(ts.iter().cloned().enumerate().map(Some));
            }
            Ty::Struct(i, ts) if self.d.structs[*i].tuple => {
                let msg = format!(
                    "esto tiene {}, pero hay {}",
                    count(ts.len(), "valor"),
                    count(names.len(), "nombre")
                );
                self.error_help(msg, span, "usa `_` para los que no necesites");
            }
            t if has_bad(t) => {}
            t => {
                let msg = format!("{} no se puede separar en partes", self.show(t));
                let help = match t {
                    Ty::Struct(..) => {
                        "con un `struct` se usan los nombres de sus campos: `let {x, y} = punto`"
                    }
                    _ => "sirve una tupla, `let (a, b) = ...`, o un `struct`, `let {x, y} = ...`",
                };
                self.error_help(msg, span, help);
            }
        }
        parts.resize(names.len(), None);
        for (n, part) in names.iter().zip(parts) {
            let (value, ty) = match part {
                Some((i, ty)) => (Kind::Field(Box::new(self.local(id, n.span)), i), ty),
                None => (Kind::None, Ty::Bad),
            };
            if n.text == "_" {
                continue;
            }
            let var = self.add_var(n, ty.clone(), mutable, !mutable);
            to.push(Stmt::Let(var, Expr { kind: value, ty, span: n.span }));
        }
    }

    /// `mapa[x, y] = valor` cuando `mapa` es un `struct` que define `set`.
    fn set_index(
        &mut self,
        recv: &ast::Expr,
        index: &[ast::Expr],
        op: Option<BinOp>,
        value: &ast::Expr,
        span: Span,
        to: &mut Vec<Stmt>,
    ) -> bool {
        let has = |d: &Decls, t: &Ty, name: &str| methods_of(d, t).is_some_and(|m| m.contains_key(name));
        let ty = self.place_type(recv).unwrap();
        if !has(self.d, &ty, "set") {
            let msg = format!("{} no permite cambiar algo con `[ ]`", self.show(&ty));
            self.error_help(msg, recv.span, "define `fn set(var self, posición, valor)` en él");
            return false;
        }
        let make = |kind| ast::Expr { kind, span };
        let arg = |value: ast::Expr| ast::Arg { name: None, value };
        let call = |name, args: Vec<ast::Arg>| {
            make(ExprKind::Method(Box::new(recv.clone()), Name { text: name, span: recv.span }, args))
        };
        let Some(op) = op else {
            let args = index.iter().chain([value]).cloned().map(arg).collect();
            return self.stmt(&ast::Stmt { kind: StmtKind::Expr(call("set", args)), span }, to);
        };
        // Las posiciones se calculan una sola vez.
        let mut block: ast::Block = vec![];
        let mut vars = vec![];
        for (i, e) in index.iter().take(INDEX_NAMES.len()).enumerate() {
            let name = Name { text: INDEX_NAMES[i], span: e.span };
            let kind = StmtKind::Let { name, mutable: false, ty: None, value: e.clone() };
            block.push(ast::Stmt { kind, span: e.span });
            vars.push(ast::Expr { kind: ExprKind::Var(INDEX_NAMES[i]), span: e.span });
        }
        let old = call("get", vars.iter().cloned().map(arg).collect());
        let new = make(ExprKind::Binary(op, Box::new(old), Box::new(value.clone())));
        let args = vars.into_iter().chain([new]).map(arg).collect();
        block.push(ast::Stmt { kind: StmtKind::Expr(call("set", args)), span });
        self.stmt(&ast::Stmt { kind: StmtKind::Block(block), span }, to)
    }

    /// `for x in valores`, y con dos nombres la clave o la posición primero.
    fn for_each(
        &mut self,
        name: &Name,
        second: Option<&Name>,
        unpack: &[Option<Vec<Name>>; 2],
        label: &Option<Name>,
        e: &ast::Expr,
        body: &ast::Block,
    ) -> Stmt {
        let list = self.value(e, None);
        let mut pair = None;
        let item = match &list.ty {
            Ty::List(t) | Ty::Array(t, _) => (**t).clone(),
            Ty::Dict(k, v) if second.is_some() => {
                pair = Some((**k).clone());
                (**v).clone()
            }
            Ty::Bad => Ty::Bad,
            t if yielded(t).is_some() => yielded(t).unwrap(),
            t => {
                let msg = format!("`for` no puede recorrer {}", self.show(t));
                match t {
                    Ty::Text => self.error_help(msg, e.span, "usa `.chars()` para recorrer sus letras"),
                    Ty::Int => self.error_help(msg, e.span, "para contar usa un rango: `0..10`"),
                    Ty::Dict(..) => {
                        self.error_help(msg, e.span, "usa dos nombres: `for clave, valor in diccionario`")
                    }
                    _ => self.wrong_type(msg, &t.clone(), e.span),
                }
                Ty::Bad
            }
        };
        self.f.scopes.push(vec![]);
        let is_dict = pair.is_some();
        let first = second.map(|_| self.add_var(name, pair.unwrap_or(Ty::Int), false, false));
        let var = self.add_var(second.unwrap_or(name), item, false, false);
        let mut before = vec![];
        for (names, id) in unpack.iter().zip([first.unwrap_or(var), var]) {
            if let Some(names) = names {
                self.unpack(names, false, false, id, e.span, &mut before);
            }
        }
        let mut body = self.looped(body, label);
        self.f.scopes.pop();
        body.splice(0..0, before);
        match first {
            Some(key) if is_dict => Stmt::Pairs { key, value: var, dict: list, body },
            index => Stmt::Each { index, var, list, body },
        }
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
        if self.f.in_defer {
            self.error("de un `defer` no se puede salir con `return`", span);
        }
        if let (Some(e), Some(_)) = (value, &self.f.yields) {
            self.error_help(
                "una función con `yield` termina con un `return` solo",
                e.span,
                "para entregar otro valor usa `yield`",
            );
            return None;
        }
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
        slot: &mut Option<Slot>,
    ) -> (Stmt, bool) {
        let v = self.value(value, None);
        let ty = v.ty.clone();
        if !matches!(ty, Ty::Enum(..) | Ty::Int | Ty::Byte | Ty::Text | Ty::Bool | Ty::Bad) {
            let msg = format!("`match` no funciona con {}", self.show(&ty));
            self.wrong_type(msg, &ty, value.span);
        }
        let mut out = vec![];
        let mut seen: HashSet<String> = HashSet::default();
        let mut all_end = true;
        // Los casos que terminan en `0` o `none` van después, cuando ya se sabe el tipo.
        let mut order: Vec<usize> = (0..arms.len()).collect();
        if open(slot) {
            order.sort_by_key(|i| weak(&arms[*i].body));
        }
        let late = other.filter(|o| open(slot) && arms.iter().all(|a| weak(&a.body)) && !weak(&o.1));
        let late = late.map(|(span, block)| self.value_block(block, slot, *span));
        let mut places = vec![];
        for i in order {
            let arm = &arms[i];
            self.f.scopes.push(vec![]);
            let mut patterns = vec![];
            for p in &arm.patterns {
                let (key, pattern) = self.pattern(p, arm, &ty);
                // Un caso con `if` puede volver a aparecer.
                if seen.contains(&key) || (arm.guard.is_none() && !seen.insert(key.clone())) {
                    self.error(format!("el caso `{key}` está repetido"), arm.span);
                }
                patterns.extend(pattern);
            }
            let named =
                |p: &ast::Pattern| matches!(p, ast::Pattern::Case(_, v) if v.iter().any(|n| n.text != "_"));
            if arm.patterns.len() > 1 {
                patterns.iter_mut().for_each(|p| {
                    if let Pattern::Case(_, v) = p {
                        v.clear();
                    }
                });
            }
            if arm.patterns.len() > 1 && arm.patterns.iter().any(named) {
                self.error_help(
                    "con varios casos juntos no se pueden guardar sus datos",
                    arm.span,
                    "sepáralos, o escribe `_` en vez de cada dato",
                );
            }
            let guard = arm.guard.as_ref().map(|g| self.want(g, &Ty::Bool));
            let (body, ends) = self.value_block(&arm.body, slot, arm.span);
            self.f.scopes.pop();
            all_end &= ends;
            if !patterns.is_empty() {
                out.push(Arm { patterns, guard, body });
                places.push(i);
            }
        }
        if places.windows(2).any(|w| w[0] > w[1]) {
            let mut all: Vec<(usize, Arm)> = places.into_iter().zip(out).collect();
            all.sort_by_key(|a| a.0);
            out = all.into_iter().map(|a| a.1).collect();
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
                let (b, ends) = late.unwrap_or_else(|| self.value_block(block, slot, *span));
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

    fn pattern(&mut self, p: &ast::Pattern, arm: &ast::Arm, ty: &Ty) -> (String, Option<Pattern>) {
        let found = match p {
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
                } else if types.len() != data.len() && !(data.is_empty() && arm.patterns.len() > 1) {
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
            ast::Pattern::Range(a, b) => (Ty::Int, format!("{a}..={b}"), Pattern::Range(*a, *b)),
            ast::Pattern::Text(s) => (Ty::Text, format!("{s:?}"), Pattern::Text(s.clone())),
            ast::Pattern::Bool(b) => (Ty::Bool, b.to_string(), Pattern::Bool(*b)),
        };
        let same = *ty == found.0 || (*ty == Ty::Byte && found.0 == Ty::Int);
        if *ty != Ty::Bad && !same {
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
                    if *name == "?" {
                        self.error_help("`?.` solo sirve para leer", e.span, "para cambiarlo usa `if let`");
                        return None;
                    }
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
                if methods_of(self.d, &p.ty).is_some_and(|m| m.contains_key("get")) {
                    self.error_help(
                        "esto entrega una copia, así que cambiarla no tendría efecto",
                        e.span,
                        "guárdala en una variable, cámbiala y vuelve a ponerla con `[ ] =`",
                    );
                    return None;
                }
                let [index] = index.as_slice() else {
                    self.one_index(&p.ty.clone(), e.span);
                    return None;
                };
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

    fn one_index(&mut self, ty: &Ty, span: Span) {
        if !has_bad(ty) {
            let msg = format!("{} se lee con una sola posición", self.show(ty));
            self.error_help(msg, span, "para una lista dentro de otra escribe `xs[i][j]`");
        }
    }

    /// Avisa si algo privado se usa desde otro archivo.
    fn hidden_from(&mut self, private: bool, module: usize, name: &Name) {
        if private && module != self.module {
            self.error_help(
                format!("`{}` es privado de su archivo", name.text),
                name.span,
                "está marcado con `private`: solo lo usa el archivo que lo define",
            );
        }
    }

    fn field(&mut self, ty: &Ty, name: &Name) -> Option<(usize, Ty)> {
        let mut is_method = method(ty, name.text).is_some()
            || methods_of(self.d, ty).is_some_and(|m| m.contains_key(name.text));
        if let Ty::Struct(s, args) = ty {
            let s = &self.d.structs[*s];
            if let Some(i) = s.fields.iter().position(|f| f.name == name.text) {
                self.hidden_from(s.fields[i].private, s.module, name);
                return Some((i, s.fields[i].ty.with(args)));
            }
        }
        if let Ty::Interface(i) = ty {
            is_method = self.d.interfaces[*i].methods.iter().any(|m| m.name == name.text);
        }
        if ask::is_asked(name.text) {
            ask::found(self.d.member_hints(ty, self.module));
            return None;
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
            Ty::List(t) | Ty::Array(t, _) => return Some((**t).clone()),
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

    /// Por qué un tipo no sirve como esa `interface`, o `None` si sirve.
    fn lacks(&self, ty: &Ty, i: usize) -> Option<String> {
        let Some(methods) = methods_of(self.d, ty) else { return Some(String::new()) };
        let (Ty::Struct(_, args) | Ty::Enum(_, args)) = ty else { return Some(String::new()) };
        for m in &self.d.interfaces[i].methods {
            let Some(sig) = methods.get(m.name).map(|i| &self.d.sigs[*i]) else {
                return Some(format!("le falta la función `{}`", m.name));
            };
            let this = match m.changes {
                true => sig.this != SelfKind::None,
                false => sig.this == SelfKind::Read,
            };
            let same = this
                && sig.generics.len() == args.len()
                && sig.params.len() == m.params.len() + 1
                && sig.params[1..].iter().zip(&m.params).all(|(a, b)| a.1.with(args) == b.1)
                && sig.ret.with(args) == m.ret;
            if !same {
                let params: String =
                    m.params.iter().map(|(n, t)| format!(", {n}: {}", self.d.show(t))).collect();
                let ret =
                    if m.ret == Ty::Unit { String::new() } else { format!(" -> {}", self.d.show(&m.ret)) };
                let this = if m.changes { "var self" } else { "self" };
                return Some(format!("su función debe ser `fn {}({this}{params}){ret}`", m.name));
            }
        }
        None
    }

    fn fits(&self, v: Expr, ty: &Ty) -> Result<Expr, Expr> {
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
            Ty::Float32 => match v.kind {
                Kind::Int(n) if n.unsigned_abs() <= 1 << 24 => {
                    Ok(Expr { kind: Kind::Float(n as f64), ty: Ty::Float32, span })
                }
                Kind::Float(n) => Ok(Expr { kind: Kind::Float(n), ty: Ty::Float32, span }),
                _ => Err(v),
            },
            Ty::Byte => match v.kind {
                Kind::Int(0..=255) => Ok(Expr { ty: Ty::Byte, ..v }),
                _ => Err(v),
            },
            // En una función para cualquier número, `0` y los demás escritos sirven.
            Ty::Param(_, Bound::Number, _) => match v.kind {
                Kind::Int(n) if n.unsigned_abs() <= 1 << 24 => Ok(Expr { ty: ty.clone(), ..v }),
                _ => Err(v),
            },
            Ty::Interface(i) if self.lacks(&v.ty, *i).is_none() => Ok(wrap(Kind::Object, v)),
            Ty::Opt(t) => self.fits(v, t).map(|v| wrap(Kind::Some, v)),
            Ty::Result(_) if v.ty == Ty::Error => Ok(wrap(Kind::Fail, v)),
            Ty::Result(t) => self.fits(v, t).map(|v| wrap(Kind::Ok, v)),
            _ => Err(v),
        }
    }

    fn fit(&mut self, v: Expr, ty: &Ty) -> Expr {
        let v = match self.fits(v, ty) {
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
        let of = if let Ty::Opt(t) | Ty::Result(t) = ty { t } else { ty };
        if let (Ty::Interface(i), Ty::Struct(..) | Ty::Enum(..)) = (of, &v.ty) {
            let why = self.lacks(&v.ty, *i).unwrap_or_default();
            self.error_help(msg, v.span, why);
            return Self::bad(v.span);
        }
        match (&v.ty, ty) {
            (Ty::Int, Ty::Byte) => self.error_help(msg, v.span, "conviértelo con `byte(...)`"),
            (Ty::Byte, Ty::Int) => self.error_help(msg, v.span, "conviértelo con `int(...)`"),
            (Ty::Int | Ty::Float, Ty::Float32) => {
                self.error_help(msg, v.span, "conviértelo con `float32(...)`")
            }
            (Ty::Float32, Ty::Float) => self.error_help(msg, v.span, "conviértelo con `float(...)`"),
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
            // En `return if ... { f() } else { g() }` cada rama puede fallar.
            Some(Ty::Result(t)) if !matches!(e.kind, ExprKind::If(..) | ExprKind::Match(..)) => Some(&**t),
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
            ExprKind::Tuple(items) => {
                let types: Vec<Option<Ty>> = match expected {
                    Some(Ty::Opt(t)) => self.tuple_types(t, items.len()),
                    Some(t) => self.tuple_types(t, items.len()),
                    None => vec![None; items.len()],
                };
                let mut out = vec![];
                for (i, (e, t)) in items.iter().zip(types).enumerate() {
                    let v = match t {
                        Some(t) if !has_hole(&t) => self.want(e, &t),
                        t => self.value(e, t.as_ref()),
                    };
                    out.push((i, v));
                }
                if out.iter().any(|v| has_bad(&v.1.ty)) {
                    return Self::bad(span);
                }
                let ty = self.d.tuple(out.iter().map(|v| v.1.ty.clone()).collect());
                make(Kind::New(out), ty)
            }
            ExprKind::If(cond, then, other) => {
                let mut slot = self.slot(expected);
                let mut out = vec![];
                self.if_value(cond, then, other, &mut slot, span, &mut out);
                self.block_value(out, slot, span)
            }
            ExprKind::Match(s) => {
                let StmtKind::Match { value, arms, other } = &s.kind else { unreachable!() };
                let mut slot = self.slot(expected);
                let (s, _) = self.match_stmt(value, arms, other.as_ref(), span, &mut slot);
                self.block_value(vec![s], slot, span)
            }
            ExprKind::Chain(recv, rest) => self.chain(recv, rest, span),
            ExprKind::Repeat(value, n) => {
                let expected = match expected {
                    Some(Ty::Opt(t)) => Some(&**t),
                    t => t,
                };
                let elem = match expected {
                    Some(Ty::List(t) | Ty::Array(t, _)) if !has_hole(t) => Some((**t).clone()),
                    _ => None,
                };
                let v = match &elem {
                    Some(t) => self.want(value, t),
                    None => self.value(value, None),
                };
                let n = self.want(n, &Ty::Int);
                let item = elem.unwrap_or_else(|| v.ty.clone());
                let ty = match expected {
                    Some(Ty::Array(_, size)) => {
                        if !matches!(n.kind, Kind::Int(n) if n == *size as i64) && !has_bad(&n.ty) {
                            self.error(format!("aquí la cantidad es {size}, la del `array`"), n.span);
                        }
                        Ty::Array(Box::new(item), *size)
                    }
                    _ => list(item),
                };
                make(Kind::Repeat(Box::new(v), Box::new(n)), ty)
            }
            ExprKind::Flip(e) => {
                let v = self.want(e, &Ty::Int);
                make(Kind::Flip(Box::new(v)), Ty::Int)
            }
            ExprKind::Field(recv, name) => {
                if let Some(e) = self.qualified(recv, name, None, expected, span) {
                    return e;
                }
                let r = self.value(recv, None);
                if let Some(e) = self.method_value(&r, name, span) {
                    return e;
                }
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
                if let Some(i) = methods_of(self.d, &r.ty).and_then(|m| m.get("get")).copied() {
                    if self.d.sigs[i].this == SelfKind::Read {
                        let (Ty::Struct(_, types) | Ty::Enum(_, types)) = &r.ty else { unreachable!() };
                        let types = types.to_vec();
                        let args: Vec<_> =
                            index.iter().map(|e| ast::Arg { name: None, value: e.clone() }).collect();
                        return self.call_func(i, Some(r), types, &args, expected, span);
                    }
                }
                let [index] = index.as_slice() else {
                    self.one_index(&r.ty.clone(), span);
                    return Self::bad(span);
                };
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
                if let Kind::Float(n) = v.kind {
                    return make(Kind::Float(-n), Ty::Float);
                }
                if let Some(&i) = methods_of(self.d, &v.ty).and_then(|m| m.get("neg")) {
                    let sig = &self.d.sigs[i];
                    if let (SelfKind::Read, 1, Ty::Struct(_, args) | Ty::Enum(_, args)) =
                        (sig.this, sig.params.len(), &v.ty)
                    {
                        let (types, ty) = (args.to_vec(), sig.ret.with(args));
                        return make(Kind::Call(i, types, vec![v]), ty);
                    }
                }
                match v.ty {
                    Ty::Int | Ty::Float | Ty::Float32 => {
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
            ExprKind::Try(e) => self.try_expr(e, expected, span),
            ExprKind::Binary(op, l, r) => self.binary(*op, l, r, expected, span),
        }
    }

    /// Los tipos que se esperan en cada lugar de una tupla.
    fn tuple_types(&self, t: &Ty, n: usize) -> Vec<Option<Ty>> {
        match t {
            Ty::Struct(i, ts) if self.d.structs[*i].tuple && ts.len() == n => {
                ts.iter().cloned().map(Some).collect()
            }
            _ => vec![None; n],
        }
    }

    /// `jugador.saltar` sin paréntesis: una función que ya sabe de qué objeto es.
    fn method_value(&mut self, r: &Expr, name: &Name, span: Span) -> Option<Expr> {
        if let Ty::Struct(s, _) = &r.ty {
            if self.d.structs[*s].fields.iter().any(|f| f.name == name.text) {
                return None;
            }
        }
        let i = *methods_of(self.d, &r.ty)?.get(name.text)?;
        let sig = &self.d.sigs[i];
        let (Ty::Struct(_, args) | Ty::Enum(_, args)) = &r.ty else { return None };
        if sig.this != SelfKind::Read || sig.generics.len() != args.len() {
            return None;
        }
        self.hidden_from(sig.private, sig.module, name);
        let params: Vec<Ty> = sig.params[1..].iter().map(|p| p.1.with(args)).collect();
        let ret = sig.ret.with(args);
        let mut locals: Vec<_> = sig.params[1..].iter().zip(&params).map(|(p, t)| (p.0, t.clone())).collect();
        locals.push(("self", r.ty.clone()));
        let own = params.len();
        let arg = |(id, ty): (usize, &Ty)| Expr { kind: Kind::Local(id), ty: ty.clone(), span };
        let mut values = vec![arg((own, &r.ty))];
        values.extend(params.iter().enumerate().map(arg));
        let call = Expr { kind: Kind::Call(i, args.to_vec(), values), ty: ret.clone(), span };
        let object = self.hidden(r.ty.clone());
        let func = Func {
            name: "fn",
            module: self.module,
            params: own,
            locals,
            captures: vec![(object, own)],
            ret: ret.clone(),
            body: vec![if ret == Ty::Unit { Stmt::Expr(call) } else { Stmt::Return(Some(call)) }],
            ..Func::default()
        };
        let ty = Ty::Fn(params.into(), Box::new(ret));
        let slot = self.hidden(ty.clone());
        let func = Expr { kind: Kind::Closure(Arc::new(func)), ty: ty.clone(), span };
        let stmts = vec![Stmt::Let(object, r.clone()), Stmt::Set(slot, func)];
        Some(Expr { kind: Kind::Block(stmts, Some(slot)), ty, span })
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
            Some(Item::Interface(_) | Item::Alias(_)) => {
                self.error_help(msg, span, "es un tipo, no un valor")
            }
            Some(Item::Module(_)) => {
                self.error_help(msg, span, format!("es un archivo; usa algo suyo con `{name}.nombre`"))
            }
            None if FUNCTIONS.contains(&name) => {
                let help = format!("es una función; llámala con `{name}(...)`, o usa `(x) => {name}(x)`");
                self.error_help(msg, span, help)
            }
            None if ask::is_asked(name) => self.name_hints(),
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
                self.hidden_from(sig.private, sig.module, &Name { text: sig.name, span });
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
            yields: None,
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
        if let Some(Ty::Array(t, n)) = expected {
            let out: Vec<Expr> = items.iter().map(|i| self.want(i, t)).collect();
            if out.len() != *n {
                let msg = format!("este `array` lleva {}, pero aquí hay {}", count(*n, "valor"), out.len());
                self.error_help(msg, span, format!("para repetir uno escribe `[0; {n}]`"));
                return Self::bad(span);
            }
            return Expr { kind: Kind::List(out), ty: Ty::Array(t.clone(), *n), span };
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

    fn try_expr(&mut self, e: &ast::Expr, expected: Option<&Ty>, span: Span) -> Expr {
        let v = self.expr(e, asked(e, expected));
        let ty = match &v.ty {
            Ty::Result(t) => (**t).clone(),
            Ty::Bad => return v,
            _ => {
                self.error("`try` sobra: esto no puede fallar", span);
                return v;
            }
        };
        if self.f.in_defer {
            self.error("de un `defer` no se puede salir con `try`", span);
        }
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
                let l = self.value(left, asked(left, expected));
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
                // `?? panic("...")`: si falta, el programa se detiene ahí.
                let stops = matches!(&right.kind, ExprKind::Call(f, ..) if f.text == "panic");
                if stops {
                    let r = self.expr(right, None);
                    if matches!(r.kind, Kind::Builtin("panic", _)) {
                        return make(l, r, ty);
                    }
                    return make(l, self.fit(r, &ty), ty);
                }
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
                            Ty::Bool if matches!(op, BinOp::BitAnd | BinOp::BitOr) => {
                                let word = if op == BinOp::BitAnd { "and" } else { "or" };
                                self.error_help(msg, e.span, format!("para unir condiciones usa `{word}`"))
                            }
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
        match self.fits(l, &ty) {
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
        let (Ty::Struct(_, args) | Ty::Enum(_, args)) = ty else { return None };
        let i = *methods_of(self.d, ty)?.get(operator_name(op)?)?;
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
                "aquí los valores no llevan nombre",
                n.span,
                "escribe solo el valor; importa su posición",
            );
        }
    }

    /// Qué argumento va en cada parámetro. Primero van los que no llevan nombre,
    /// en orden; los demás dicen a cuál corresponden. `None` si hay un error.
    fn arrange(
        &mut self,
        name: &str,
        args: &[ast::Arg],
        params: &[&'static str],
        optional: &[bool],
        span: Span,
    ) -> Option<Vec<Option<usize>>> {
        let mut out = vec![None; params.len()];
        let named = args.iter().any(|a| a.name.is_some());
        let few = args.len() < optional.iter().filter(|o| !**o).count();
        if args.len() > params.len() || (few && !named) {
            let least = optional.iter().filter(|o| !**o).count();
            let wants = match least == params.len() {
                true => count(params.len(), "valor"),
                false => format!("entre {least} y {}", count(params.len(), "valor")),
            };
            self.error(format!("`{name}` recibe {wants}, pero aquí hay {}", args.len()), span);
            return None;
        }
        let mut ok = true;
        let mut after = false;
        for (i, a) in args.iter().enumerate() {
            let at = match &a.name {
                None if after => {
                    self.error("los valores sin nombre van antes que los demás", a.value.span);
                    ok = false;
                    continue;
                }
                None => i,
                Some(n) => {
                    after = true;
                    let Some(at) = params.iter().position(|p| *p == n.text) else {
                        let all: Vec<_> = params.iter().map(|p| format!("`{p}`")).collect();
                        let help = format!("sus nombres son {}", all.join(", "));
                        self.error_help(format!("`{name}` no tiene el parámetro `{}`", n.text), n.span, help);
                        ok = false;
                        continue;
                    };
                    if out[at].is_some() {
                        self.error(format!("el parámetro `{}` está repetido", n.text), n.span);
                        ok = false;
                    }
                    at
                }
            };
            out[at] = Some(i);
        }
        let missing: Vec<_> = (0..params.len())
            .filter(|i| out[*i].is_none() && !optional[*i])
            .map(|i| format!("`{}`", params[i]))
            .collect();
        if ok && !missing.is_empty() {
            self.error(format!("a `{name}` le falta {}", missing.join(", ")), span);
            ok = false;
        }
        ok.then_some(out)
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
        let defaults = &sig.defaults[method as usize..];
        let simple = args.len() == params.len() && args.iter().all(|a| a.name.is_none());
        if simple {
            let items: Vec<_> = params.iter().zip(args).map(|(p, a)| (p.1.clone(), &a.value)).collect();
            let out = self.infer(&items, types, &sig.ret, expected);
            let types = self.chosen(std::mem::take(types), &sig.generics, span)?;
            return Some((types, out));
        }
        let names: Vec<_> = params.iter().map(|p| p.0).collect();
        let optional: Vec<_> = defaults.iter().map(Option::is_some).collect();
        let Some(places) = self.arrange(sig.name, args, &names, &optional, span) else {
            self.check_args(args);
            return None;
        };
        let given =
            places.iter().zip(params).filter_map(|(at, p)| at.map(|at| (p.1.clone(), &args[at].value)));
        let items: Vec<_> = given.collect();
        let mut values = self.infer(&items, types, &sig.ret, expected).into_iter();
        // Un tipo que solo aparece en lo que se omitió no se puede averiguar.
        let types = self.chosen(std::mem::take(types), &sig.generics, span)?;
        let mut out = vec![];
        for ((at, p), default) in places.iter().zip(params).zip(defaults) {
            out.push(match at {
                Some(_) => values.next().unwrap(),
                None => {
                    let kind = Kind::Call(default.unwrap(), types.clone(), vec![]);
                    Expr { kind, ty: p.1.with(&types), span }
                }
            });
        }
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
            Some((item @ (Item::Func(_) | Item::Struct(_) | Item::Const(_) | Item::Alias(_)), _)) => {
                return self.call_item(*item, name, args, expected, span);
            }
            Some((Item::Enum(_), _)) => {
                let help = format!("elige un caso con `{text}.caso`");
                self.error_help(format!("`{text}` es un `enum`"), name.span, help);
                return Self::bad(span);
            }
            Some((Item::Interface(_), _)) => {
                let msg = format!("`{text}` es una `interface`; no se puede crear");
                self.error_help(msg, name.span, "crea un `struct` que tenga sus funciones");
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
        // Guardar y leer cualquier valor: el tipo decide cómo.
        if d.scopes[self.module].bundled {
            match (text, args) {
                ("native_write", [a]) => {
                    let v = self.value(&a.value, None);
                    return make(Kind::Builtin("native.write", vec![v]), Ty::Text);
                }
                ("native_read", _) => {
                    let args = self.args(text, args, &[Some(Ty::Text)], span);
                    let ty = match expected.cloned().unwrap_or(Ty::Bad) {
                        t @ (Ty::Result(_) | Ty::Bad) => t,
                        t => Ty::Result(Box::new(t)),
                    };
                    return make(Kind::Builtin("native.read", args), ty);
                }
                _ => {}
            }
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
                let mut args = self.args(text, args, &any, span);
                match args.first().map(|a| &a.ty) {
                    Some(Ty::Struct(..) | Ty::Enum(..)) => return self.error_with(args.remove(0), span),
                    Some(_) => {
                        let v = args.remove(0);
                        args.insert(0, self.fit(v, &Ty::Text));
                    }
                    None => return Self::bad(span),
                }
                make(Kind::Builtin("Error", args), Ty::Error)
            }
            "input" => {
                let params = if args.is_empty() { vec![] } else { vec![Some(Ty::Text)] };
                make(Kind::Builtin("input", self.args(text, args, &params, span)), opt(Ty::Text))
            }
            "len" => {
                let args = self.args(text, args, &any, span);
                self.only(text, &args, |t| {
                    matches!(t, Ty::Text | Ty::List(_) | Ty::Array(..) | Ty::Dict(..))
                });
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
                self.only(text, &args, |t| matches!(t, Ty::Text | Ty::Float | Ty::Float32 | Ty::Byte));
                let from_byte = args.first().is_some_and(|a| a.ty == Ty::Byte);
                make(Kind::Builtin("int", args), if from_byte { Ty::Int } else { opt(Ty::Int) })
            }
            "float" => {
                let args = self.args(text, args, &any, span);
                self.only(text, &args, |t| matches!(t, Ty::Text | Ty::Int | Ty::Float32 | Ty::Byte));
                let from_text = args.first().is_some_and(|a| a.ty == Ty::Text);
                let ty = if from_text { opt(Ty::Float) } else { Ty::Float };
                make(Kind::Builtin("float", args), ty)
            }
            "float32" => {
                let args = self.args(text, args, &any, span);
                self.only(text, &args, |t| matches!(t, Ty::Float | Ty::Int));
                make(Kind::Builtin("float32", args), Ty::Float32)
            }
            "byte" => {
                let args = self.args(text, args, &[Some(Ty::Int)], span);
                make(Kind::Builtin("byte", args), Ty::Byte)
            }
            _ if ask::is_asked(text) => {
                self.name_hints();
                self.check_args(args);
                Self::bad(span)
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

    /// Un error que lleva dentro un valor propio, para recuperarlo después.
    fn error_with(&mut self, v: Expr, span: Span) -> Expr {
        let make = |kind, ty| Expr { kind, ty, span };
        let id = self.hidden(v.ty.clone());
        let slot = self.hidden(Ty::Error);
        let object = self.local(id, span);
        let mut text = make(Kind::Interp(vec![object.clone()]), Ty::Text);
        if let Some(&i) = methods_of(self.d, &v.ty).and_then(|m| m.get("message")) {
            let sig = &self.d.sigs[i];
            if let (Ty::Struct(_, args) | Ty::Enum(_, args), Ty::Text, 1) =
                (&v.ty, &sig.ret, sig.params.len())
            {
                text = make(Kind::Call(i, args.to_vec(), vec![object.clone()]), Ty::Text);
            }
        }
        let error = make(Kind::ErrorWith(Box::new(object), Box::new(text)), Ty::Error);
        make(Kind::Block(vec![Stmt::Let(id, v), Stmt::Set(slot, error)], Some(slot)), Ty::Error)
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
            Item::Alias(i) => {
                let a = &self.d.aliases[i];
                let ty = match a.endless {
                    true => Ty::Bad,
                    false => self.d.ty(a.module, &a.alias.ty, &a.generics, &mut vec![]),
                };
                match ty {
                    Ty::Struct(i, _) if !self.d.structs[i].tuple => self.build(i, name, args, expected, span),
                    t => {
                        if !has_bad(&t) {
                            let msg = format!("`{}` es {}, que no se crea así", name.text, self.show(&t));
                            self.error(msg, name.span);
                        }
                        self.check_args(args);
                        Self::bad(span)
                    }
                }
            }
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
                if matches!(a.value.kind, ExprKind::Var(v) if ask::is_asked(v)) {
                    ask::found(self.d.field_hints(i));
                }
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
                if ask::is_asked(n.text) {
                    ask::found(self.d.field_hints(i));
                }
                self.error(format!("`{}` no tiene el campo `{}`", name.text, n.text), n.span);
                continue;
            };
            if given.contains(&f) {
                self.error(format!("el campo `{}` está repetido", n.text), n.span);
            }
            self.hidden_from(fields[f].private, def.module, n);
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

    /// Algo que es del tipo y no de un objeto: `Punto.cero()`, `Punto.MAXIMO`.
    fn of_type(
        &mut self,
        item: Item,
        name: &Name,
        args: Option<&[ast::Arg]>,
        expected: Option<&Ty>,
        span: Span,
    ) -> Option<Expr> {
        let d = self.d;
        let (own, methods, consts, generics) = match item {
            Item::Struct(i) => {
                let s = &d.structs[i];
                (Ty::Struct(i, s.generics.clone().into()), &s.methods, &s.consts, &s.generics)
            }
            Item::Enum(i) => {
                let e = &d.enums[i];
                (Ty::Enum(i, e.generics.clone().into()), &e.methods, &e.consts, &e.generics)
            }
            _ => return None,
        };
        if let Some(&i) = consts.get(name.text) {
            self.hidden_from(!d.consts[i].public, d.consts[i].module, name);
            let v = self.named_value(Item::Const(i), name.text, expected, span);
            return Some(match args {
                Some(args) => self.call_value(v, name.text, args, span),
                None => v,
            });
        }
        if let Some(&i) = methods.get(name.text) {
            let sig = &d.sigs[i];
            self.hidden_from(sig.private, sig.module, name);
            if args.is_none() && sig.this == SelfKind::Change {
                let help = format!("escribe `(objeto) => {{ ... }}` y llama ahí a `.{}(...)`", name.text);
                self.error_help(
                    format!("`{}` cambia su objeto, así que no se puede usar como valor", name.text),
                    span,
                    help,
                );
                return Some(Self::bad(span));
            }
            let Some(args) = args else {
                return Some(self.named_value(Item::Func(i), name.text, expected, span));
            };
            if sig.this != SelfKind::None {
                let msg = format!("`{}` se llama desde un objeto", name.text);
                self.error_help(msg, span, format!("por ejemplo `objeto.{}(...)`", name.text));
                return Some(Self::bad(span));
            }
            return Some(self.call_func(i, None, vec![], args, expected, span));
        }
        // `Tipo.from(objeto)` recupera lo que hay dentro de una `interface` o un `Error`.
        if let ("from", Some([arg]), true) = (name.text, args, generics.is_empty()) {
            let v = self.value(&arg.value, None);
            if let Ty::Interface(_) | Ty::Error = v.ty {
                return Some(Expr { kind: Kind::Unwrap(Box::new(v)), ty: opt(own), span });
            }
            if !has_bad(&v.ty) {
                let msg = format!(
                    "`from` busca dentro de una `interface` o un `Error`, y esto es {}",
                    self.show(&v.ty)
                );
                self.error(msg, arg.value.span);
            }
            return Some(Self::bad(span));
        }
        if let Item::Struct(_) = item {
            let msg = format!("{} no tiene `{}`", self.show(&own), name.text);
            self.error_help(msg, name.span, "para crear uno escribe su nombre y sus campos entre paréntesis");
            return Some(Self::bad(span));
        }
        None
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
            let Some((item @ (Item::Enum(_) | Item::Struct(_)), public)) = d.scopes[*m].names.get(e.text)
            else {
                return None;
            };
            if !public {
                self.diags.push(private(e));
            }
            return self.of_type(*item, name, args, expected, span).or_else(|| match item {
                Item::Enum(i) => Some(self.case(*i, name, args, expected, span)),
                _ => None,
            });
        }
        let ExprKind::Var(first) = &recv.kind else { return None };
        if self.find(first).is_some() {
            return None;
        }
        match d.scopes[self.module].names.get(first) {
            Some((item @ (Item::Struct(_) | Item::Enum(_)), _)) => {
                return self.of_type(*item, name, args, expected, span).or_else(|| match item {
                    Item::Enum(i) => Some(self.case(*i, name, args, expected, span)),
                    _ => None,
                })
            }
            Some((Item::Alias(i), _)) => {
                let a = &d.aliases[*i];
                if a.endless {
                    return Some(Self::bad(span));
                }
                return match d.ty(a.module, &a.alias.ty, &a.generics, &mut vec![]) {
                    Ty::Struct(i, _) => self.of_type(Item::Struct(i), name, args, expected, span),
                    Ty::Enum(i, _) => self
                        .of_type(Item::Enum(i), name, args, expected, span)
                        .or_else(|| Some(self.case(i, name, args, expected, span))),
                    _ => None,
                };
            }
            Some((Item::Module(m), _)) => {
                match d.scopes[*m].names.get(name.text) {
                    Some((
                        item @ (Item::Func(_) | Item::Struct(_) | Item::Const(_) | Item::Alias(_)),
                        public,
                    )) => {
                        if !public {
                            self.diags.push(private(name));
                        }
                        if let Some(args) = args {
                            return Some(self.call_item(*item, name, args, expected, span));
                        }
                        if !matches!(item, Item::Struct(_) | Item::Alias(_)) {
                            return Some(self.named_value(*item, name.text, expected, span));
                        }
                        let help = format!("escribe `{first}.{}(...)`", name.text);
                        self.error_help(format!("a `{}` le faltan los paréntesis", name.text), span, help);
                    }
                    Some((Item::Enum(_), _)) => {
                        self.error(format!("`{}` es un `enum`; elige uno de sus casos", name.text), span)
                    }
                    _ if ask::is_asked(name.text) => ask::found(d.module_hints(*m)),
                    _ => self.error(format!("`{first}` no tiene `{}`", name.text), name.span),
                }
                return Some(Self::bad(span));
            }
            _ => {}
        }
        let (permission, _) = PERMISSIONS.iter().find(|p| p.0 == *first)?;
        let Some((id, params, ret)) = guarded(permission, name.text) else {
            if ask::is_asked(name.text) {
                ask::found(d.permission_hints(permission));
                return Some(Self::bad(span));
            }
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
            if ask::is_asked(name.text) {
                ask::found(self.d.case_hints(i));
                return Self::bad(span);
            }
            self.error(format!("`{}` no tiene el caso `{}`", e.name, name.text), name.span);
            return Self::bad(span);
        };
        let params = &e.cases[c].1;
        if params.is_empty() && args.is_some() {
            self.error(format!("el caso `{}` no lleva datos: quita los paréntesis", name.text), span);
        }
        let args = args.unwrap_or(&[]);
        let names: Vec<_> = params.iter().map(|p| p.0).collect();
        let places = match params.is_empty() {
            true => Some(vec![]),
            false => self.arrange(name.text, args, &names, &vec![false; names.len()], span),
        };
        let Some(places) = places else { return Self::bad(span) };
        let items: Vec<_> =
            places.iter().zip(params).map(|(at, p)| (p.1.clone(), &args[at.unwrap()].value)).collect();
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
        if let Some(&i) = methods_of(self.d, &r.ty).and_then(|m| m.get(name.text)) {
            let (Ty::Struct(_, types) | Ty::Enum(_, types)) = &r.ty else { unreachable!() };
            let sig = &self.d.sigs[i];
            self.hidden_from(sig.private, sig.module, name);
            match sig.this {
                SelfKind::Change => {
                    self.place(recv);
                    return Self::bad(span);
                }
                SelfKind::None => {
                    let msg = format!("`{}` es del tipo, no de cada objeto", name.text);
                    let own = self.d.show(&r.ty);
                    self.error_help(msg, name.span, format!("escribe `{own}.{}(...)`", name.text));
                    return Self::bad(span);
                }
                SelfKind::Read => {}
            }
            let types = types.to_vec();
            return self.call_func(i, Some(r), types, args, expected, span);
        }
        if let Ty::Interface(i) = r.ty {
            let methods = &self.d.interfaces[i].methods;
            if let Some(n) = methods.iter().position(|m| m.name == name.text) {
                let m = &methods[n];
                if m.changes {
                    self.place(recv);
                    return Self::bad(span);
                }
                let mut all = vec![r];
                all.extend(self.object_args(m, args, span));
                return make(Kind::CallObject(n, all), m.ret.clone());
            }
        }
        if let Ty::Struct(s, types) = &r.ty {
            let def = &self.d.structs[*s];
            // Un campo que guarda una función.
            if let Some(f) = def.fields.iter().position(|f| f.name == name.text) {
                self.hidden_from(def.fields[f].private, def.module, name);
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
            None if ask::is_asked(name.text) => {
                ask::found(self.d.member_hints(&r.ty, self.module));
                self.check_args(args);
                Self::bad(span)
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

    fn object_args(&mut self, m: &crate::typed::Method, args: &[ast::Arg], span: Span) -> Vec<Expr> {
        let params: Vec<_> = m.params.iter().map(|p| Some(p.1.clone())).collect();
        self.args(m.name, args, &params, span)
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
        if let Ty::Interface(i) = ty {
            let methods = &self.d.interfaces[i].methods;
            let n = methods.iter().position(|m| m.name == name.text && m.changes)?;
            let place = self.place(recv);
            let args = self.object_args(&methods[n], args, span);
            let call = |p| Expr {
                kind: Kind::CallObjectChange(n, Box::new(p), args),
                ty: methods[n].ret.clone(),
                span,
            };
            return Some(place.map_or_else(|| Self::bad(span), call));
        }
        if let Some(methods) = methods_of(self.d, &ty) {
            let (Ty::Struct(_, types) | Ty::Enum(_, types)) = &ty else { unreachable!() };
            let mut types = types.to_vec();
            let i = *methods.get(name.text)?;
            if self.d.sigs[i].this != SelfKind::Change {
                return None;
            }
            self.hidden_from(self.d.sigs[i].private, self.d.sigs[i].module, name);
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
                Ty::List(t) | Ty::Array(t, _) => Some(*t),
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
        ExprKind::Repeat(v, _) => needs_hint(v),
        ExprKind::Closure(params, _) => params.iter().any(|p| p.1.is_none()),
        _ => false,
    }
}

/// Compara un tipo con partes por elegir contra uno real, y anota en `types`
/// las partes que aún no se conocen.
/// Lo que se espera de un valor sirve para elegir el tipo de la función que lo
/// entrega, aunque lo entregue opcional o pueda fallar.
fn asked<'t>(e: &ast::Expr, expected: Option<&'t Ty>) -> Option<&'t Ty> {
    expected.filter(|_| matches!(e.kind, ExprKind::Call(..) | ExprKind::Method(..)))
}

fn unify(pattern: &Ty, t: &Ty, types: &mut [Ty]) {
    match (pattern, t) {
        (Ty::Param(i, ..), _) => {
            if let Some(slot) = types.get_mut(*i).filter(|s| **s == HOLE) {
                if !has_hole(t) && !has_bad(t) {
                    *slot = t.clone();
                }
            }
        }
        (Ty::Array(a, n), Ty::Array(b, m)) if n == m => unify(a, b, types),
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
        BinOp::Rem => "rem",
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

/// Si todavía no se sabe qué tipo entrega un `if` o `match` usado como valor.
fn open(slot: &Option<Slot>) -> bool {
    slot.as_ref().is_some_and(|s| s.ty.is_none())
}

/// Si un bloque termina en un valor cuyo tipo depende de los demás.
fn weak(b: &ast::Block) -> bool {
    match b.last().map(|s| &s.kind) {
        Some(StmtKind::Expr(e)) => needs_hint(e) || matches!(e.kind, ExprKind::Int(_)),
        _ => false,
    }
}

/// Las funciones que define un `struct` o `enum`.
fn methods_of<'d>(d: &'d Decls, t: &Ty) -> Option<&'d HashMap<&'static str, usize>> {
    match t {
        Ty::Struct(i, _) => Some(&d.structs[*i].methods),
        Ty::Enum(i, _) => Some(&d.enums[*i].methods),
        _ => None,
    }
}

fn supports(op: BinOp, t: &Ty) -> bool {
    match op {
        BinOp::BitAnd | BinOp::BitOr | BinOp::BitXor | BinOp::Shl | BinOp::Shr => *t == Ty::Int,
        BinOp::Add => is_number(t) || matches!(t, Ty::Text | Ty::List(_)),
        BinOp::Sub | BinOp::Mul | BinOp::Div | BinOp::Rem => is_number(t),
        BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge => is_ordered(t),
        _ => true,
    }
}

/// Si algún `break` de estas instrucciones sale del ciclo que está `level`
/// ciclos más afuera.
fn has_break(b: &[Stmt], level: usize) -> bool {
    b.iter().any(|s| match s {
        Stmt::Break(n) => *n == level,
        Stmt::If { then, other, .. } => has_break(then, level) || has_break(other, level),
        Stmt::Match { arms, other, .. } => {
            arms.iter().any(|a| has_break(&a.body, level)) || has_break(other, level)
        }
        Stmt::Block(b) => has_break(b, level),
        Stmt::While { body, .. }
        | Stmt::Range { body, .. }
        | Stmt::Each { body, .. }
        | Stmt::Pairs { body, .. } => has_break(body, level + 1),
        // Como valor también puede salir: `let x = if a { 1 } else { break }`.
        Stmt::Let(_, e) | Stmt::Set(_, e) | Stmt::Expr(e) => match &e.kind {
            Kind::Block(b, _) => has_break(b, level),
            _ => false,
        },
        _ => false,
    })
}
