//! `vampire profile` y `vampire memory`: en qué se van el tiempo y la memoria.

use crate::{fail, TempDir};
use std::collections::HashMap;
use std::ffi::OsString;
use std::path::PathBuf;
use std::process::{exit, Command};

pub fn measure(memory: bool, mut args: Vec<OsString>) {
    let is_file = args.first().is_some_and(|a| PathBuf::from(a).extension().is_some_and(|e| e == "vamp"));
    let file = if is_file { args.remove(0).into() } else { "main.vamp".into() };
    let (sources, p) = crate::load(file);
    crate::need_molly(&sources, &p);
    let (links, parts) = crate::split_quick(&crate::to_c(&p, &sources, false, true), &sources);
    let flag = if memory { "-DVP_MEMORY" } else { "-DVP_PROFILE" };
    let exe = crate::compile_units(&parts.units(), &parts.bridge, &links, &sources, &["-DVP_MEASURE", flag]);
    let lines = crate::Lines::new(&parts, &sources);
    let dir = TempDir::new();
    let out = dir.0.join("medida");
    let mut c = Command::new(&exe.path);
    let start = std::time::Instant::now();
    let status = lines
        .set(&mut c)
        .args(&args)
        .env("VAMPIRE_DIR", crate::program_dir(&sources))
        .env("VAMPIRE_MEASURE", &out)
        .status();
    let time = start.elapsed().as_secs_f64();
    let code = crate::code(status.unwrap_or_else(|e| fail(format!("no se pudo ejecutar: {e}"))));
    let text = std::fs::read(&out).map(|b| String::from_utf8_lossy(&b).into_owned());
    let text =
        text.unwrap_or_else(|_| fail("el programa se cerró sin terminar, así que no quedó nada medido"));
    drop((exe, lines, dir));
    println!();
    if memory {
        show_memory(&text);
    } else {
        show_time(&text, time);
    }
    exit(code)
}

/// `fn$Heroe_u2e_golpe$12$` es `Heroe.golpe`.
fn readable(name: &str) -> String {
    let Some(rest) = name.strip_prefix("fn$") else {
        return match name {
            "" => "(antes de empezar)".into(),
            "main" => "(el programa)".into(),
            n => n.trim_matches('$').replace('$', " "),
        };
    };
    let name = rest.split('$').next().unwrap_or(rest);
    let (mut out, mut left) = (String::new(), name);
    while let Some(i) = left.find("_u") {
        let hex = left[i + 2..].split('_').next().unwrap_or("");
        match u32::from_str_radix(hex, 16)
            .ok()
            .and_then(char::from_u32)
            .filter(|_| left[i + 2 + hex.len()..].starts_with('_'))
        {
            Some(c) => {
                out.push_str(&left[..i]);
                out.push(c);
                left = &left[i + 3 + hex.len()..];
            }
            None => {
                out.push_str(&left[..i + 2]);
                left = &left[i + 2..];
            }
        }
    }
    out + left
}

fn bar(part: f64) -> String {
    let full = (part * 20.0).round() as usize;
    "█".repeat(full.min(20)) + &"·".repeat(20 - full.min(20))
}

fn show_time(text: &str, time: f64) {
    let cpu = text.lines().next().and_then(|l| l.strip_prefix('=')?.parse::<f64>().ok()).unwrap_or(0.0);
    let shots: Vec<Vec<&str>> =
        text.lines().skip(1).map(|l| l.split(' ').filter(|w| !w.is_empty()).collect()).collect();
    let all = shots.len().max(1) as f64;
    // Lo propio es de la función más de adentro; lo total, de todas las abiertas.
    let (mut own, mut total, mut inner) = (HashMap::new(), HashMap::new(), HashMap::new());
    let mut callers: HashMap<(String, String), usize> = HashMap::new();
    for s in &shots {
        let names: Vec<String> = s.iter().filter(|n| !n.starts_with('.')).map(|n| readable(n)).collect();
        if let Some(n) = names.first() {
            *own.entry(n.clone()).or_insert(0usize) += 1;
        }
        if let Some(n) = s.first().and_then(|n| n.strip_prefix('.')) {
            *inner.entry(n.to_string()).or_insert(0usize) += 1;
        }
        let mut seen: Vec<&String> = vec![];
        for (i, n) in names.iter().enumerate() {
            if !seen.contains(&n) {
                seen.push(n);
                *total.entry(n.clone()).or_insert(0usize) += 1;
                if let Some(c) = names.get(i + 1).filter(|c| *c != n) {
                    *callers.entry((n.clone(), c.clone())).or_insert(0) += 1;
                }
            }
        }
    }
    if shots.len() < 20 {
        println!("El programa usó el procesador muy poco tiempo para medirlo: {} fotos.", shots.len());
        return;
    }
    println!("{:.2} s en total, {:.2} s usando el procesador\n", time, cpu);
    println!("  propio   total   función");
    let mut rows: Vec<(&String, usize)> = total.iter().map(|(n, t)| (n, *t)).collect();
    rows.sort_by_key(|(n, t)| {
        (std::cmp::Reverse(own.get(*n).copied().unwrap_or(0)), std::cmp::Reverse(*t), n.to_string())
    });
    for (name, t) in rows.iter().filter(|(_, t)| *t as f64 / all >= 0.005).take(25) {
        let o = own.get(*name).copied().unwrap_or(0) as f64 / all;
        let from = callers.iter().filter(|((n, _), _)| n == *name).max_by_key(|(_, c)| **c);
        let from = from.map_or(String::new(), |((_, c), _)| format!("  ← {c}"));
        println!("  {:5.1}%  {:5.1}%  {} {name}{from}", o * 100.0, *t as f64 / all * 100.0, bar(o));
    }
    let mut inner: Vec<_> = inner.into_iter().filter(|(_, n)| *n as f64 / all >= 0.02).collect();
    inner.sort_by_key(|i| std::cmp::Reverse(i.1));
    if !inner.is_empty() {
        println!("\nDe eso, dentro de lo que no está escrito en Vampire:");
        for (name, n) in inner.iter().take(8) {
            println!("  {:5.1}%  {}", *n as f64 / all * 100.0, about(name));
        }
    }
    println!("\nPropio es lo que tarda la función misma; total suma lo que ella llama.");
}

/// Qué hace una función de la biblioteca de ejecución.
fn about(name: &str) -> String {
    let what = match name.trim_end_matches('$') {
        // Sin nombre: son de un pedazo del programa ya compilado.
        n if n.len() == 64 => return "listas, diccionarios y textos".into(),
        n if n.contains("malloc")
            || n.contains("free")
            || n.starts_with("vp_get")
            || n.starts_with("vp_give")
            || n.starts_with("vp_refill") =>
        {
            "pedir y soltar memoria"
        }
        n if n.contains("memcpy") || n.contains("memmove") => "copiar listas o textos",
        n if n.starts_with("vp_dict") || n.contains("hash") => "buscar en diccionarios",
        n if n.starts_with("vp_text") || n.starts_with("vp_join") => "armar textos",
        n if n.starts_with("vm_") => "senos, potencias y esas cuentas",
        n if n.starts_with("SDL_") || n.starts_with("vw_") => "dibujar la ventana",
        n if n.starts_with("r3_") => "dibujar en 3D",
        _ => return name.into(),
    };
    format!("{name}: {what}")
}

fn size(bytes: f64) -> String {
    match bytes.abs() {
        b if b < 1024.0 => format!("{bytes:.0} B"),
        b if b < 1048576.0 => format!("{:.1} KB", bytes / 1024.0),
        b if b < 1073741824.0 => format!("{:.1} MB", bytes / 1048576.0),
        _ => format!("{:.2} GB", bytes / 1073741824.0),
    }
}

fn show_memory(text: &str) {
    let number = |t: &str| t.parse::<f64>().unwrap_or(0.0);
    let mut lines = text.lines();
    let first: Vec<f64> = lines.next().unwrap_or("").split(' ').map(number).collect();
    let (peak, now) = (first.first().copied().unwrap_or(0.0), first.get(1).copied().unwrap_or(0.0));
    // Una función con tipos por elegir aparece una vez por cada uno.
    let mut all: HashMap<String, [f64; 5]> = HashMap::new();
    for l in lines {
        let parts: Vec<&str> = l.splitn(6, ' ').collect();
        let row = all.entry(readable(parts.get(5).unwrap_or(&""))).or_default();
        for (i, sum) in row.iter_mut().enumerate() {
            *sum += number(parts.get(i).unwrap_or(&""));
        }
    }
    let mut rows: Vec<(String, [f64; 5])> = all.into_iter().collect();
    println!("Lo más que usó a la vez: {}\n", size(peak));
    rows.sort_by(|a, b| b.1[4].total_cmp(&a.1[4]));
    println!("En ese momento, por la función que la pidió:");
    for (name, r) in rows.iter().filter(|r| r.1[4] >= peak * 0.005 && r.1[4] > 0.0).take(15) {
        println!("  {:>9}  {} {name}", size(r[4]), bar(r[4] / peak.max(1.0)));
    }
    rows.sort_by(|a, b| b.1[2].total_cmp(&a.1[2]));
    println!("\nLa que más pidió en total, contando la que después soltó:");
    for (name, r) in rows.iter().filter(|r| r.1[2] > 0.0).take(10) {
        println!("  {:>9}  en {:>9.0} veces  {name}", size(r[2]), r[3]);
    }
    rows.sort_by(|a, b| b.1[0].total_cmp(&a.1[0]));
    let left: Vec<_> = rows.iter().filter(|r| r.1[0] > 0.0).collect();
    if left.is_empty() {
        println!("\nAl cerrar no quedó nada sin soltar.");
    } else {
        println!("\nAl cerrar seguía en uso: {}", size(now));
        for (name, r) in left.iter().take(10) {
            println!("  {:>9}  en {:>9.0} trozos  {name}", size(r[0]), r[1]);
        }
    }
}
