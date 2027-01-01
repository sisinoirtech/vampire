//! Lo que trae el lenguaje: tipos, funciones, métodos y permisos.

use super::{list, opt, result};
use crate::ast::Type;
use crate::typed::{Bound, CType, Ty};

/// Permisos disponibles y para qué sirve cada uno.
pub const PERMISSIONS: &[(&str, &str)] = &[
    ("files", "leer y escribir archivos"),
    ("args", "leer los argumentos con que se abrió el programa"),
    ("time", "saber la hora y esperar"),
    ("net", "conectarse a internet"),
    ("programs", "abrir otros programas"),
    ("c", "usar código en C, que puede hacer cualquier cosa"),
];

/// Permisos con nombre decidido, todavía sin funciones.
pub const PLANNED: &[&str] = &["camera", "microphone", "location"];

pub const TYPE_NAMES: &[&str] =
    &["int", "float", "float32", "byte", "text", "bool", "list", "array", "dict", "pointer", "Error"];

/// Los que un programa puede tener también como nombre de otra cosa.
pub const NEW_TYPES: &[&str] = &["byte", "float32", "array"];

pub const FUNCTIONS: &[&str] = &["print", "input", "len", "max", "min", "abs", "panic"];

pub const MAYBE_NONE: &str = "puede ser `none`; revísalo con `if let` o da una alternativa con `??`";
pub const MAYBE_ERROR: &str = "puede ser un `Error`; usa `try`, `if let` o `??`";

/// Nombre interno, parámetros y resultado de una función.
pub type Signature = (&'static str, Vec<Ty>, Ty);

/// Funciones que exigen un permiso: `files.read(...)`.
pub fn guarded(module: &str, name: &str) -> Option<Signature> {
    Some(match (module, name) {
        ("files", "read") => ("files.read", vec![Ty::Text], result(Ty::Text)),
        ("files", "write") => ("files.write", vec![Ty::Text, Ty::Text], result(Ty::Unit)),
        ("files", "exists") => ("files.exists", vec![Ty::Text], Ty::Bool),
        ("files", "append") => ("files.append", vec![Ty::Text, Ty::Text], result(Ty::Unit)),
        ("files", "delete") => ("files.delete", vec![Ty::Text], result(Ty::Unit)),
        ("files", "copy") => ("files.copy", vec![Ty::Text, Ty::Text], result(Ty::Unit)),
        ("files", "move") => ("files.move", vec![Ty::Text, Ty::Text], result(Ty::Unit)),
        ("files", "list") => ("files.list", vec![Ty::Text], result(list(Ty::Text))),
        ("files", "make_folder") => ("files.make_folder", vec![Ty::Text], result(Ty::Unit)),
        ("files", "is_folder") => ("files.is_folder", vec![Ty::Text], Ty::Bool),
        ("files", "size") => ("files.size", vec![Ty::Text], result(Ty::Int)),
        ("files", "modified") => ("files.modified", vec![Ty::Text], result(Ty::Float)),
        ("files", "read_bytes") => ("files.read_bytes", vec![Ty::Text], result(list(Ty::Int))),
        ("files", "write_bytes") => ("files.write_bytes", vec![Ty::Text, list(Ty::Int)], result(Ty::Unit)),
        ("args", "list") => ("args.list", vec![], list(Ty::Text)),
        ("time", "now") => ("time.now", vec![], Ty::Float),
        ("time", "zone") => ("time.zone", vec![], Ty::Int),
        ("time", "wait") => ("time.wait", vec![Ty::Float], Ty::Unit),
        _ => return None,
    })
}

/// Funciones de C que solo pueden usar las bibliotecas que vienen con Vampire.
pub fn native(name: &str) -> Option<Signature> {
    let f = |id| Some((id, vec![Ty::Float], Ty::Float));
    match name {
        "native_sqrt" => f("native.sqrt"),
        "native_sin" => f("native.sin"),
        "native_cos" => f("native.cos"),
        "native_floor" => f("native.floor"),
        "native_log" => f("native.log"),
        "native_atan2" => Some(("native.atan2", vec![Ty::Float, Ty::Float], Ty::Float)),
        "native_pow" => Some(("native.pow", vec![Ty::Float, Ty::Float], Ty::Float)),
        "native_cores" => Some(("native.cores", vec![], Ty::Int)),
        _ => None,
    }
}

/// El tipo de C que corresponde a uno escrito en `extern`, y el que se ve en
/// Vampire.
pub fn c_type(t: &Type) -> Option<(CType, Ty)> {
    let name = |t: &Type| match t {
        Type::Name(None, n, args) if args.is_empty() => n.text,
        _ => "",
    };
    let int = |signed, bits| Some((CType::Int { signed, bits }, Ty::Int));
    match t {
        Type::Opt(t) => match name(t) {
            "text" => Some((CType::OptText, opt(Ty::Text))),
            "pointer" => Some((CType::OptPointer, opt(Ty::Pointer))),
            _ => None,
        },
        Type::List(t) => match name(t) {
            "int" => Some((CType::Ints, list(Ty::Int))),
            "float" => Some((CType::Floats, list(Ty::Float))),
            "float32" => Some((CType::Floats32, list(Ty::Float32))),
            "byte" => Some((CType::Bytes, list(Ty::Byte))),
            _ => None,
        },
        t => match name(t) {
            "int" | "i64" => int(true, 64),
            "i32" => int(true, 32),
            "i16" => int(true, 16),
            "i8" => int(true, 8),
            "u64" => int(false, 64),
            "u32" => int(false, 32),
            "u16" => int(false, 16),
            "u8" => int(false, 8),
            "float" => Some((CType::F64, Ty::Float)),
            "f32" => Some((CType::F32, Ty::Float)),
            "float32" => Some((CType::F32, Ty::Float32)),
            "byte" => Some((CType::Int { signed: false, bits: 8 }, Ty::Byte)),
            "bool" => Some((CType::Bool, Ty::Bool)),
            "text" => Some((CType::Text, Ty::Text)),
            "pointer" => Some((CType::Pointer, Ty::Pointer)),
            _ => None,
        },
    }
}

pub struct Method {
    pub id: &'static str,
    pub params: Vec<Ty>,
    pub ret: Ty,
    pub changes: bool,
}

pub fn method(ty: &Ty, name: &str) -> Option<Method> {
    let m = |id, params, ret| Some(Method { id, params, ret, changes: false });
    let c = |id, params, ret| Some(Method { id, params, ret, changes: true });
    match (ty, name) {
        (Ty::Text, "contains") => m("text.contains", vec![Ty::Text], Ty::Bool),
        (Ty::Text, "starts_with") => m("text.starts_with", vec![Ty::Text], Ty::Bool),
        (Ty::Text, "ends_with") => m("text.ends_with", vec![Ty::Text], Ty::Bool),
        (Ty::Text, "trim") => m("text.trim", vec![], Ty::Text),
        (Ty::Text, "replace") => m("text.replace", vec![Ty::Text, Ty::Text], Ty::Text),
        (Ty::Text, "split") => m("text.split", vec![Ty::Text], list(Ty::Text)),
        (Ty::Text, "chars") => m("text.chars", vec![], list(Ty::Text)),
        (Ty::Text, "codes") => m("text.codes", vec![], list(Ty::Int)),
        (Ty::Text, "bytes") => m("text.bytes", vec![], list(Ty::Int)),
        (Ty::Text, "byte_at") => m("text.byte_at", vec![Ty::Int], Ty::Int),
        (Ty::Text, "byte_count") => m("text.byte_count", vec![], Ty::Int),
        (Ty::Text, "byte_index_of") => m("text.byte_index_of", vec![Ty::Text], opt(Ty::Int)),
        (Ty::Text, "byte_slice") => m("text.byte_slice", vec![Ty::Int, Ty::Int], Ty::Text),
        (Ty::Text, "slice") => m("text.slice", vec![Ty::Int, Ty::Int], Ty::Text),
        (Ty::Text, "index_of") => m("text.index_of", vec![Ty::Text], opt(Ty::Int)),
        (Ty::Text, "upper") => m("text.upper", vec![], Ty::Text),
        (Ty::Text, "lower") => m("text.lower", vec![], Ty::Text),
        (Ty::List(t), "to_text") if **t == Ty::Int => m("list.to_text", vec![], Ty::Text),
        (Ty::Array(t, _), "to_list") => m("array.to_list", vec![], list((**t).clone())),
        (Ty::List(t), "contains") => m("list.contains", vec![(**t).clone()], Ty::Bool),
        (Ty::List(_), "slice") => m("list.slice", vec![Ty::Int, Ty::Int], ty.clone()),
        (Ty::List(t), "join") if **t == Ty::Text => m("list.join", vec![Ty::Text], Ty::Text),
        (Ty::List(t), "sorted") if is_ordered(t) => m("list.sorted", vec![], ty.clone()),
        (Ty::List(t), "push") => c("push", vec![(**t).clone()], Ty::Unit),
        (Ty::List(t), "insert") => c("insert", vec![Ty::Int, (**t).clone()], Ty::Unit),
        (Ty::List(t), "pop") => c("pop", vec![], opt((**t).clone())),
        (Ty::List(t), "remove") => c("remove", vec![Ty::Int], (**t).clone()),
        (Ty::Dict(k, _), "contains") => m("dict.contains", vec![(**k).clone()], Ty::Bool),
        (Ty::Dict(k, _), "keys") => m("dict.keys", vec![], list((**k).clone())),
        (Ty::Dict(_, v), "values") => m("dict.values", vec![], list((**v).clone())),
        (Ty::Dict(k, v), "remove") => c("dict.remove", vec![(**k).clone()], opt((**v).clone())),
        (Ty::Result(_), "error") => m("result.error", vec![], opt(Ty::Error)),
        _ => None,
    }
}

pub fn is_number(t: &Ty) -> bool {
    matches!(t, Ty::Int | Ty::Float | Ty::Float32 | Ty::Param(_, Bound::Number, _))
}

pub fn is_ordered(t: &Ty) -> bool {
    is_number(t) || matches!(t, Ty::Text | Ty::Byte | Ty::Param(_, Bound::Order, _))
}
