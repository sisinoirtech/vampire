//! Resume las bibliotecas incluidas. Se usa al compilar Vampire, desde `build.rs`.

/// Una biblioteca sin el contenido de sus funciones. Para buscar errores en otro
/// archivo bastan los nombres y los tipos, y así se lee en la quinta parte.
pub fn signatures(code: &str) -> String {
    let b = code.as_bytes();
    let mut out = String::with_capacity(b.len() / 3);
    let mut from = 0;
    let mut at = 0;
    while at < b.len() {
        let end = b[at..].iter().position(|c| *c == b'\n').map_or(b.len(), |n| at + n + 1);
        let line = code[at..end].trim_start();
        // Los comentarios tampoco hacen falta.
        if line.starts_with("//") {
            out.push_str(&code[from..at]);
            from = end;
            at = end;
            continue;
        }
        if !line.strip_prefix("pub ").unwrap_or(line).starts_with("fn ") {
            at = end;
            continue;
        }
        // Los parámetros pueden ocupar varias líneas.
        let mut depth = 0;
        while at < b.len() && (depth > 0 || !matches!(b[at], b'{' | b'\n')) {
            match b[at] {
                b'(' | b'[' => depth += 1,
                b')' | b']' => depth -= 1,
                _ => {}
            }
            at += 1;
        }
        // Las de C no tienen contenido.
        if at < b.len() && b[at] == b'{' {
            out.push_str(&code[from..=at]);
            at = skip_block(b, at + 1);
            from = at - 1;
        }
    }
    out.push_str(&code[from..]);
    out
}

/// Salta hasta después del `}` que cierra, sin confundirse con textos ni
/// comentarios.
fn skip_block(b: &[u8], mut at: usize) -> usize {
    // Dentro de un texto puede haber código, y ese código puede tener textos.
    let mut inside = vec![b'{'];
    while at < b.len() {
        let in_text = inside.last() == Some(&b'"');
        match b[at] {
            b'\\' if in_text => at += 1,
            b'"' if in_text => _ = inside.pop(),
            b'"' => inside.push(b'"'),
            b'{' => inside.push(b'{'),
            b'}' if !in_text => _ = inside.pop(),
            b'/' if !in_text && b.get(at + 1) == Some(&b'/') => {
                while at < b.len() && b[at] != b'\n' {
                    at += 1;
                }
            }
            _ => {}
        }
        at += 1;
        if inside.is_empty() {
            break;
        }
    }
    at
}
