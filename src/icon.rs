//! El ícono de un juego: lee un PNG, lo achica y lo guarda como lo pide cada
//! sistema.

use crate::zip::{crc32, inflate};

pub struct Picture {
    pub size: usize,
    /// Rojo, verde, azul y opacidad de cada punto.
    pixels: Vec<u8>,
}

fn n32(b: &[u8], at: usize) -> Option<usize> {
    Some(u32::from_be_bytes(b.get(at..at + 4)?.try_into().ok()?) as usize)
}

/// Abre un PNG cuadrado de 8 bits.
pub fn read(png: &[u8]) -> Result<Picture, String> {
    let bad = || "no es un PNG que se pueda leer".to_string();
    if !png.starts_with(b"\x89PNG\r\n\x1a\n") {
        return Err(bad());
    }
    let (mut at, mut data, mut palette, mut clear) = (8, vec![], vec![], vec![]);
    while let Some(len) = n32(png, at) {
        let body = png.get(at + 8..at + 8 + len).ok_or_else(bad)?;
        match &png[at + 4..at + 8] {
            b"IDAT" => data.extend(body),
            b"PLTE" => palette = body.to_vec(),
            b"tRNS" => clear = body.to_vec(),
            _ => {}
        }
        at += len + 12;
    }
    let (w, h) = (n32(png, 16).ok_or_else(bad)?, n32(png, 20).ok_or_else(bad)?);
    let (depth, kind, laced) = (png[24], png[25], png[28]);
    if w != h || !(16..=4096).contains(&w) {
        return Err(format!("tiene que ser cuadrado y medir de 16 a 4096 puntos, y mide {w} por {h}"));
    }
    let each = match kind {
        0 | 3 => 1,
        2 => 3,
        4 => 2,
        6 => 4,
        _ => return Err(bad()),
    };
    if depth != 8 || laced != 0 {
        return Err("guárdalo como PNG de 8 bits por color, sin entrelazar".into());
    }
    let row = w * each;
    let raw = inflate(data.get(2..).ok_or_else(bad)?, (row + 1) * h).ok_or_else(bad)?;
    let mut lines = vec![0u8; row * h];
    for y in 0..h {
        let filter = raw[y * (row + 1)];
        for x in 0..row {
            let left = if x >= each { lines[y * row + x - each] } else { 0 };
            let up = if y > 0 { lines[(y - 1) * row + x] } else { 0 };
            let corner = if y > 0 && x >= each { lines[(y - 1) * row + x - each] } else { 0 };
            let guess = match filter {
                0 => 0,
                1 => left,
                2 => up,
                3 => ((u16::from(left) + u16::from(up)) / 2) as u8,
                4 => {
                    let (a, b, c) = (i32::from(left), i32::from(up), i32::from(corner));
                    let p = a + b - c;
                    let (da, db, dc) = ((p - a).abs(), (p - b).abs(), (p - c).abs());
                    if da <= db && da <= dc {
                        left
                    } else if db <= dc {
                        up
                    } else {
                        corner
                    }
                }
                _ => return Err(bad()),
            };
            lines[y * row + x] = raw[y * (row + 1) + 1 + x].wrapping_add(guess);
        }
    }
    let mut pixels = Vec::with_capacity(w * h * 4);
    for p in lines.chunks(each) {
        pixels.extend(match kind {
            0 => [p[0], p[0], p[0], 255],
            2 => [p[0], p[1], p[2], 255],
            4 => [p[0], p[0], p[0], p[1]],
            3 => {
                let i = usize::from(p[0]);
                let c = palette.get(i * 3..i * 3 + 3).ok_or_else(bad)?;
                [c[0], c[1], c[2], clear.get(i).copied().unwrap_or(255)]
            }
            _ => [p[0], p[1], p[2], p[3]],
        });
    }
    Ok(Picture { size: w, pixels })
}

impl Picture {
    /// Otro tamaño, promediando los puntos que caen en cada uno.
    pub fn resized(&self, size: usize) -> Picture {
        let mut pixels = Vec::with_capacity(size * size * 4);
        for y in 0..size {
            for x in 0..size {
                let range = |i: usize| {
                    let from = i * self.size / size;
                    from..((i + 1) * self.size / size).max(from + 1)
                };
                let (mut sum, mut count) = ([0u64; 4], 0);
                for b in range(y) {
                    for a in range(x) {
                        let p = &self.pixels[(b * self.size + a) * 4..][..4];
                        // Lo transparente no aporta color.
                        (0..3).for_each(|c| sum[c] += u64::from(p[c]) * u64::from(p[3]));
                        sum[3] += u64::from(p[3]);
                        count += 1;
                    }
                }
                let alpha = sum[3].max(1);
                pixels.extend([
                    (sum[0] / alpha) as u8,
                    (sum[1] / alpha) as u8,
                    (sum[2] / alpha) as u8,
                    (sum[3] / count) as u8,
                ]);
            }
        }
        Picture { size, pixels }
    }

    /// Sin nada transparente, como lo piden los teléfonos de Apple.
    pub fn solid(&self) -> Picture {
        let over = |p: &[u8], c: usize| (u16::from(p[c]) * u16::from(p[3]) / 255) as u8;
        let pixels = self.pixels.chunks(4).flat_map(|p| [over(p, 0), over(p, 1), over(p, 2), 255]).collect();
        Picture { size: self.size, pixels }
    }

    pub fn png(&self) -> Vec<u8> {
        let mut raw = vec![];
        for row in self.pixels.chunks(self.size * 4) {
            raw.push(0);
            raw.extend(row);
        }
        // Sin comprimir: son chicos y así alcanza con esto.
        let mut z: Vec<u8> = vec![0x78, 0x01];
        let parts: Vec<&[u8]> = raw.chunks(65535).collect();
        for (i, p) in parts.iter().enumerate() {
            z.push(u8::from(i + 1 == parts.len()));
            z.extend((p.len() as u16).to_le_bytes());
            z.extend((!(p.len() as u16)).to_le_bytes());
            z.extend(*p);
        }
        let (a, b) = raw.iter().fold((1u32, 0u32), |(a, b), c| {
            let a = (a + u32::from(*c)) % 65521;
            (a, (b + a) % 65521)
        });
        z.extend((b << 16 | a).to_be_bytes());
        let mut out = b"\x89PNG\r\n\x1a\n".to_vec();
        let mut head = vec![];
        head.extend((self.size as u32).to_be_bytes());
        head.extend((self.size as u32).to_be_bytes());
        head.extend([8, 6, 0, 0, 0]);
        for (name, body) in [(b"IHDR", &head), (b"IDAT", &z), (b"IEND", &vec![])] {
            out.extend((body.len() as u32).to_be_bytes());
            let start = out.len();
            out.extend(name);
            out.extend(body);
            out.extend(crc32(&out[start..]).to_be_bytes());
        }
        out
    }

    /// Para macOS.
    pub fn icns(&self) -> Vec<u8> {
        let mut body = vec![];
        for (name, size) in [(b"ic07", 128), (b"ic08", 256), (b"ic09", 512)] {
            let png = self.resized(size).png();
            body.extend(name);
            body.extend((png.len() as u32 + 8).to_be_bytes());
            body.extend(png);
        }
        let mut out = b"icns".to_vec();
        out.extend((body.len() as u32 + 8).to_be_bytes());
        out.extend(body);
        out
    }

    /// Para Windows: un archivo objeto con el ícono, que se une al programa.
    pub fn windows_object(&self, arm: bool) -> Vec<u8> {
        let sizes = [256usize, 48, 32, 16];
        let pngs: Vec<Vec<u8>> = sizes.iter().map(|s| self.resized(*s).png()).collect();
        let mut group: Vec<u8> = vec![0, 0, 1, 0, sizes.len() as u8, 0];
        for (i, s) in sizes.iter().enumerate() {
            let side = (*s % 256) as u8;
            group.extend([side, side, 0, 0, 1, 0, 32, 0]);
            group.extend((pngs[i].len() as u32).to_le_bytes());
            group.extend((i as u16 + 1).to_le_bytes());
        }
        // Un árbol de tres pisos: tipo, número e idioma. 3 es un dibujo y 14 el grupo.
        let entries: Vec<(u32, u32, &[u8])> = pngs
            .iter()
            .enumerate()
            .map(|(i, p)| (3, i as u32 + 1, p.as_slice()))
            .chain([(14, 1, group.as_slice())])
            .collect();
        let folder = |count: usize| {
            let mut d = vec![0u8; 12];
            d.extend([0, 0]);
            d.extend((count as u16).to_le_bytes());
            d
        };
        const DEEP: u32 = 1 << 31;
        let n = entries.len();
        let types_at = 16 + 2 * 8;
        let icons = n - 1;
        // Dónde queda cada piso.
        let langs_at = types_at + (16 + icons * 8) + (16 + 8);
        let datas_at = langs_at + n * 24;
        let bytes_at = datas_at + n * 16;
        let mut out = folder(2);
        for (id, at) in [(3u32, types_at), (14, types_at + 16 + icons * 8)] {
            out.extend(id.to_le_bytes());
            out.extend((at as u32 | DEEP).to_le_bytes());
        }
        out.extend(folder(icons));
        for (i, e) in entries.iter().enumerate() {
            if i == icons {
                out.extend(folder(1));
            }
            out.extend(e.1.to_le_bytes());
            out.extend(((langs_at + i * 24) as u32 | DEEP).to_le_bytes());
        }
        for i in 0..n {
            out.extend(folder(1));
            out.extend(1033u32.to_le_bytes());
            out.extend(((datas_at + i * 16) as u32).to_le_bytes());
        }
        let mut at = bytes_at;
        let mut fixes = vec![];
        for (_, _, data) in &entries {
            fixes.push(out.len() as u32);
            out.extend((at as u32).to_le_bytes());
            out.extend((data.len() as u32).to_le_bytes());
            out.extend([0; 8]);
            at += data.len().div_ceil(8) * 8;
        }
        for (_, _, data) in &entries {
            out.extend(*data);
            out.resize(out.len().div_ceil(8) * 8, 0);
        }
        // El archivo objeto: una sección, sus arreglos y un símbolo.
        let mut o: Vec<u8> = vec![];
        let table = 20 + 40 + out.len() + fixes.len() * 10;
        o.extend(if arm { 0xAA64u16 } else { 0x8664 }.to_le_bytes());
        o.extend(1u16.to_le_bytes());
        o.extend(0u32.to_le_bytes());
        o.extend((table as u32).to_le_bytes());
        o.extend(1u32.to_le_bytes());
        o.extend([0; 4]);
        o.extend(b".rsrc\0\0\0");
        o.extend([0; 8]);
        o.extend((out.len() as u32).to_le_bytes());
        o.extend(60u32.to_le_bytes());
        o.extend((60 + out.len() as u32).to_le_bytes());
        o.extend([0; 4]);
        o.extend((fixes.len() as u16).to_le_bytes());
        o.extend([0; 2]);
        o.extend(0x4030_0040u32.to_le_bytes());
        o.extend(&out);
        for f in &fixes {
            o.extend(f.to_le_bytes());
            o.extend(0u32.to_le_bytes());
            // La dirección sin la base del programa.
            o.extend(if arm { 2u16 } else { 3 }.to_le_bytes());
        }
        o.extend(b".rsrc\0\0\0");
        o.extend(0u32.to_le_bytes());
        o.extend(1u16.to_le_bytes());
        o.extend(0u16.to_le_bytes());
        o.extend([3, 0]);
        o.extend(4u32.to_le_bytes());
        o
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn reads_what_it_writes() {
        let p = super::read(include_bytes!("../docs/logo/vampire.png")).unwrap();
        assert_eq!(p.size, 512);
        let small = p.resized(64);
        let again = super::read(&small.png()).unwrap();
        assert_eq!((again.size, &again.pixels), (64, &small.pixels));
        assert!(super::read(b"nada").is_err());
        assert!(p.icns().starts_with(b"icns"));
    }
}
