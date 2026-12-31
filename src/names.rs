//! Los nombres de las bibliotecas incluidas, y con qué nombre se las suele
//! buscar.

/// Grupo, y sus bibliotecas: nombre, nombre común y qué hace.
type Group = (&'static str, &'static [(&'static str, &'static str, &'static str)]);

pub const GROUPS: &[Group] = &[
    (
        "Juegos",
        &[
            ("castillo", "window", "ventana, dibujo, teclado y ratón"),
            ("retrato", "image", "imágenes PNG"),
            ("aleteo", "sprite", "láminas y animaciones"),
            ("aullido", "sound", "efectos y música"),
            ("acecho", "camera", "la cámara que sigue al personaje"),
            ("golem", "physics", "física: gravedad, choques y rebotes"),
            ("laberinto", "grid", "mapas de casillas y caminos"),
            ("vuelo", "vec", "posiciones y direcciones en 2D y 3D"),
            ("espejo", "matrix", "giros y proyecciones en 3D"),
            ("destino", "random", "números al azar"),
        ],
    ),
    (
        "Datos",
        &[
            ("pergamino", "json", "leer y escribir JSON"),
            ("catacumba", "csv", "tablas CSV"),
            ("dinastia", "xml", "leer y escribir XML"),
            ("ritual", "config", "archivos de configuración"),
            ("ataud", "zip", "comprimir, y archivos ZIP"),
            ("disfraz", "encoding", "base64, hexadecimal, direcciones web y HTML"),
            ("aquelarre", "set", "conjuntos, sin repetidos"),
            ("cortejo", "deque", "filas por los dos lados"),
            ("linaje", "queue", "filas con prioridad"),
            ("guarida", "cache", "recordar lo que cuesta calcular"),
        ],
    ),
    (
        "Textos y números",
        &[
            ("olfato", "regex", "buscar con patrones"),
            ("gala", "format", "números para mostrar"),
            ("alquimia", "math", "raíces, ángulos y redondeo"),
            ("tesoro", "decimal", "decimales exactos, para dinero"),
            ("leviatan", "bigint", "enteros gigantes"),
            ("quimera", "complex", "números complejos"),
        ],
    ),
    (
        "Sistema",
        &[
            ("eternidad", "dates", "fechas, horas y cronómetros"),
            ("sendero", "path", "rutas de archivos"),
            ("mausoleo", "folders", "carpetas completas"),
            ("conjuro", "options", "opciones con que se abre el programa"),
            ("cronica", "log", "registro de lo que pasa"),
            ("esbirro", "process", "abrir otros programas"),
            ("cuervo", "http", "pedir y enviar por internet"),
            ("sangre", "hash", "huellas de datos"),
            ("sombra", "secret", "claves y códigos secretos"),
        ],
    ),
];

/// La biblioteca que se suele llamar `common` en otros lenguajes.
pub fn find(common: &str) -> Option<&'static str> {
    GROUPS.iter().flat_map(|g| g.1).find(|l| l.1 == common).map(|l| l.0)
}

pub fn list() -> String {
    let mut out = String::from("Bibliotecas incluidas. Se usan con `import`:\n");
    for (group, libraries) in GROUPS {
        out += &format!("\n{group}\n");
        for (name, common, about) in *libraries {
            out += &format!("  {name:<11}{about}  ({common})\n");
        }
    }
    out
}

#[cfg(test)]
mod tests {
    #[test]
    fn every_library_is_listed() {
        let mut listed: Vec<&str> = super::GROUPS.iter().flat_map(|g| g.1).map(|l| l.0).collect();
        listed.sort_unstable();
        let included: Vec<&str> = crate::LIBRARY.iter().map(|l| l.0).collect();
        assert_eq!(listed, included);
    }
}
