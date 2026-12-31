//! Lo justo de archivos ZIP: abrir los que se bajan y crear los de un juego.

use std::path::Path;

fn table() -> &'static [u32; 256] {
    static TABLE: std::sync::OnceLock<[u32; 256]> = std::sync::OnceLock::new();
    TABLE.get_or_init(|| {
        let mut t = [0; 256];
        for (i, c) in t.iter_mut().enumerate() {
            *c = (0..8).fold(i as u32, |c, _| if c & 1 == 1 { c >> 1 ^ 0xEDB8_8320 } else { c >> 1 });
        }
        t
    })
}

pub fn crc32(data: &[u8]) -> u32 {
    let t = table();
    !data.iter().fold(!0u32, |c, b| c >> 8 ^ t[(c as u8 ^ b) as usize])
}

// ---- Descomprimir ----

struct Bits<'a> {
    data: &'a [u8],
    at: usize,
    bits: u64,
    count: u32,
}

impl Bits<'_> {
    fn fill(&mut self) {
        while self.count <= 56 {
            // Después del final se leen ceros; el error se nota por el tamaño.
            let b = self.data.get(self.at).copied().unwrap_or(0);
            self.at += 1;
            self.bits |= u64::from(b) << self.count;
            self.count += 8;
        }
    }

    fn take(&mut self, n: u32) -> u32 {
        self.fill();
        let v = (self.bits & ((1 << n) - 1)) as u32;
        self.bits >>= n;
        self.count -= n;
        v
    }
}

/// Un código de Huffman: para cada combinación de 15 bits, su símbolo y su largo.
struct Codes(Vec<(u16, u8)>);

impl Codes {
    fn new(lengths: &[u8]) -> Option<Codes> {
        let mut table = vec![(0u16, 0u8); 1 << 15];
        let mut code = 0u32;
        for len in 1..=15u8 {
            for (symbol, _) in lengths.iter().enumerate().filter(|(_, l)| **l == len) {
                if code >= 1 << len {
                    return None;
                }
                // Los bits llegan al revés.
                let first = (code.reverse_bits() >> (32 - u32::from(len))) as usize;
                for i in (first..1 << 15).step_by(1 << len) {
                    table[i] = (symbol as u16, len);
                }
                code += 1;
            }
            code <<= 1;
        }
        Some(Codes(table))
    }

    fn read(&self, b: &mut Bits) -> Option<u16> {
        b.fill();
        let (symbol, len) = self.0[(b.bits & 0x7FFF) as usize];
        if len == 0 {
            return None;
        }
        b.bits >>= len;
        b.count -= u32::from(len);
        Some(symbol)
    }
}

pub fn inflate(data: &[u8], size: usize) -> Option<Vec<u8>> {
    let mut b = Bits { data, at: 0, bits: 0, count: 0 };
    let mut out: Vec<u8> = Vec::with_capacity(size);
    loop {
        let last = b.take(1) == 1;
        match b.take(2) {
            0 => {
                // Sin comprimir: sigue en el próximo byte entero.
                let skip = b.count % 8;
                b.take(skip);
                let n = b.take(16) as usize;
                b.take(16);
                for _ in 0..n {
                    out.push(b.take(8) as u8);
                }
            }
            kind @ (1 | 2) => {
                let (letters, gaps) = if kind == 1 {
                    let mut l = [8u8; 288];
                    l[144..256].fill(9);
                    l[256..280].fill(7);
                    (Codes::new(&l)?, Codes::new(&[5; 30])?)
                } else {
                    let (n, d, c) =
                        (b.take(5) as usize + 257, b.take(5) as usize + 1, b.take(4) as usize + 4);
                    const ORDER: [usize; 19] =
                        [16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15];
                    let mut l = [0u8; 19];
                    ORDER[..c].iter().for_each(|i| l[*i] = b.take(3) as u8);
                    let codes = Codes::new(&l)?;
                    let mut all: Vec<u8> = vec![];
                    while all.len() < n + d {
                        let (value, times) = match codes.read(&mut b)? {
                            16 => (*all.last()?, 3 + b.take(2)),
                            17 => (0, 3 + b.take(3)),
                            18 => (0, 11 + b.take(7)),
                            v => (v as u8, 1),
                        };
                        (0..times).for_each(|_| all.push(value));
                    }
                    (Codes::new(&all[..n])?, Codes::new(&all[n..n + d])?)
                };
                loop {
                    match letters.read(&mut b)? {
                        c @ 0..=255 => out.push(c as u8),
                        256 => break,
                        c => {
                            let c = u32::from(c) - 257;
                            let len = match c {
                                0..=7 => c + 3,
                                28 => 258,
                                29.. => return None,
                                _ => {
                                    let extra = (c - 4) / 4;
                                    ((4 + (c & 3)) << extra) + 3 + b.take(extra)
                                }
                            };
                            let g = u32::from(gaps.read(&mut b)?);
                            let far = match g {
                                0..=3 => g + 1,
                                30.. => return None,
                                _ => {
                                    let extra = g / 2 - 1;
                                    ((2 + (g & 1)) << extra) + 1 + b.take(extra)
                                }
                            };
                            let from = out.len().checked_sub(far as usize)?;
                            (0..len as usize).for_each(|i| out.push(out[from + i]));
                        }
                    }
                    if out.len() > size {
                        return None;
                    }
                }
            }
            _ => return None,
        }
        if last {
            return (out.len() == size).then_some(out);
        }
    }
}

// ---- Abrir ----

fn n16(b: &[u8], at: usize) -> Option<usize> {
    Some(usize::from(u16::from_le_bytes(b.get(at..at + 2)?.try_into().ok()?)))
}

fn n32(b: &[u8], at: usize) -> Option<usize> {
    Some(u32::from_le_bytes(b.get(at..at + 4)?.try_into().ok()?) as usize)
}

/// Saca los archivos cuyo nombre acepta `keep`, que dice cómo se llaman aquí.
pub fn extract(zip: &[u8], to: &Path, keep: impl Fn(&str) -> Option<String>) -> Result<usize, String> {
    let bad = || "el archivo llegó dañado".to_string();
    let end = zip.windows(4).rposition(|w| w == b"PK\x05\x06").ok_or_else(bad)?;
    let (count, mut at) = (n16(zip, end + 10).ok_or_else(bad)?, n32(zip, end + 16).ok_or_else(bad)?);
    let mut done = 0;
    for _ in 0..count {
        let get = |i| n16(zip, at + i).ok_or_else(bad);
        let get4 = |i| n32(zip, at + i).ok_or_else(bad);
        let (method, crc, packed, size) = (get(10)?, get4(16)?, get4(20)?, get4(24)?);
        let (name, extra, comment, mode, from) = (get(28)?, get(30)?, get(32)?, get4(38)? >> 16, get4(42)?);
        let path = String::from_utf8_lossy(zip.get(at + 46..at + 46 + name).ok_or_else(bad)?).into_owned();
        at += 46 + name + extra + comment;
        let Some(new) = keep(&path).filter(|_| !path.ends_with('/')) else { continue };
        // Un nombre como `../../x` escribiría en cualquier parte.
        if new.starts_with(['/', '\\']) || new.contains(':') || new.split(['/', '\\']).any(|p| p == "..") {
            return Err(format!("el archivo trae un nombre que no se permite: `{new}`"));
        }
        let start = from + 30 + n16(zip, from + 26).ok_or_else(bad)? + n16(zip, from + 28).ok_or_else(bad)?;
        let data = zip.get(start..start + packed).ok_or_else(bad)?;
        let data = match method {
            0 => data.to_vec(),
            8 => inflate(data, size).ok_or_else(bad)?,
            _ => return Err(bad()),
        };
        if crc32(&data) as usize != crc {
            return Err(bad());
        }
        let place = to.join(&new);
        let say = |e: std::io::Error| format!("no se pudo escribir `{}`: {e}", place.display());
        std::fs::create_dir_all(place.parent().unwrap()).map_err(say)?;
        std::fs::write(&place, data).map_err(say)?;
        if mode & 0o111 != 0 {
            make_executable(&place);
        }
        done += 1;
    }
    Ok(done)
}

pub fn make_executable(path: &Path) {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755));
    }
    #[cfg(not(unix))]
    let _ = path;
}

// ---- Crear ----

/// Un archivo para guardar: su nombre, lo que tiene y si se puede ejecutar.
pub type File = (String, Vec<u8>, bool);

/// Los guarda sin comprimir: los dibujos y sonidos ya vienen comprimidos.
pub fn create(files: &[File]) -> Vec<u8> {
    let (mut out, mut index): (Vec<u8>, Vec<u8>) = (vec![], vec![]);
    for (name, data, run) in files {
        let at = out.len() as u32;
        let mut head: Vec<u8> = vec![];
        // Versión, nombres en UTF-8, sin comprimir, y una fecha cualquiera pero válida.
        for n in [20u16, 0x0800, 0, 0, 0x5C21] {
            head.extend(n.to_le_bytes());
        }
        for n in [crc32(data), data.len() as u32, data.len() as u32] {
            head.extend(n.to_le_bytes());
        }
        head.extend((name.len() as u16).to_le_bytes());
        head.extend(0u16.to_le_bytes());
        out.extend(b"PK\x03\x04");
        out.extend(&head);
        out.extend(name.as_bytes());
        out.extend(data);
        index.extend(b"PK\x01\x02");
        // Creado como en Unix, para que guarde el permiso de ejecutar.
        index.extend(0x0314u16.to_le_bytes());
        index.extend(&head);
        index.extend([0; 6]);
        index.extend((if *run { 0o100755u32 } else { 0o100644 } << 16).to_le_bytes());
        index.extend(at.to_le_bytes());
        index.extend(name.as_bytes());
    }
    let at = out.len() as u32;
    let count = (files.len() as u16).to_le_bytes();
    out.extend(&index);
    out.extend(b"PK\x05\x06\0\0\0\0");
    out.extend(count);
    out.extend(count);
    out.extend((index.len() as u32).to_le_bytes());
    out.extend(at.to_le_bytes());
    out.extend([0; 2]);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn goes_and_comes_back() {
        assert_eq!(crc32(b"123456789"), 0xCBF4_3926);
        // `printf 'hola hola hola hola' | zlib` sin su encabezado.
        let packed = [0xcb, 0xc8, 0xcf, 0x49, 0x54, 0xc8, 0x40, 0x21, 0x00];
        assert_eq!(inflate(&packed, 19).unwrap(), b"hola hola hola hola");
        assert!(inflate(&packed, 18).is_none() && inflate(&[7, 7], 5).is_none());
        let zip = create(&[("a/ñ.txt".into(), b"uno".to_vec(), false), ("b".into(), vec![0; 9], true)]);
        let dir = std::env::temp_dir().join(format!("vampire-zip-{}", std::process::id()));
        assert_eq!(extract(&zip, &dir, |n| Some(n.into())).unwrap(), 2);
        assert_eq!(std::fs::read(dir.join("a/ñ.txt")).unwrap(), b"uno");
        assert!(extract(&zip, &dir, |_| Some("../x".into())).is_err());
        assert!(extract(&zip[..40], &dir, |n| Some(n.into())).is_err());
        std::fs::remove_dir_all(dir).unwrap();
    }
}
