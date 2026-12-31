//! Los nombres de las bibliotecas incluidas, y con qué otros nombres se las suele
//! buscar.

/// Grupo, y sus bibliotecas: nombre, otros nombres (los comunes y los que tuvo
/// antes) y qué hace.
type Group = (&'static str, &'static [(&'static str, &'static str, &'static str)]);

pub const GROUPS: &[Group] = &[
    (
        "Ventana y dibujo",
        &[
            (
                "window",
                "display screen graphics canvas castillo",
                "ventana, dibujo, teclado, ratón, pantalla táctil y lienzos",
            ),
            ("image", "texture bitmap png jpg retrato", "imágenes: cargar, editar puntos y guardar"),
            ("sprite", "spritesheet atlas aleteo", "láminas y animaciones por cuadros"),
            ("font", "ttf label fonts", "letras de cualquier tipografía TTF u OTF"),
            ("camera", "viewport acecho", "la cámara que sigue al personaje"),
            ("lighting2d", "light shadow lights", "luces y sombras en 2D"),
            ("particles", "particle vfx cenizas", "partículas: fuego, humo y chispas"),
            ("color", "colors gradient vitral", "mezclas y degradados de color"),
            ("ui", "gui button menu grimorio", "menús, tablas, árboles, diálogos y barras"),
            (
                "richtext",
                "bbcode richtextlabel dialogue",
                "texto con colores, dibujos y letras que se mueven",
            ),
            ("text_editor", "textedit codeedit editor", "campo de texto grande, con selección y colores"),
            ("video", "movie webcam camera_feed", "películas y cámara web"),
        ],
    ),
    (
        "3D",
        &[
            (
                "render3d",
                "opengl scene3d renderer camera3d",
                "dibujar en 3D: luces, sombras, materiales y niebla",
            ),
            ("mesh", "meshes geometry3d obj", "figuras y terrenos en 3D"),
            ("model3d", "gltf glb model skeleton3d", "personajes y objetos de Blender, con animaciones"),
            ("physics3d", "rigidbody3d physicsbody3d", "física 3D: choques, uniones, personajes y autos"),
            ("particles3d", "particles_3d", "partículas en 3D: fuego, humo, chispas, lluvia"),
            ("terrain", "heightmap landscape", "terrenos que se esculpen, se pintan y se pueblan"),
            ("softbody", "cloth rope jelly", "telas, cuerdas y cuerpos blandos"),
            ("csg", "boolean carve", "restar, unir y partir cuerpos"),
            ("light_baker", "lightmap baking", "luz calculada de antemano"),
            (
                "shader",
                "shaders glsl postprocess effects",
                "efectos: brillo, desenfoque, pantalla vieja, o propios",
            ),
        ],
    ),
    (
        "Sonido",
        &[
            ("audio", "sound music mixer aullido", "efectos y música WAV, OGG y MP3, canales y micrófono"),
            ("music", "playlist adaptive", "música por capas, listas y ritmo"),
        ],
    ),
    (
        "Mundo y movimiento",
        &[
            ("scene", "node tree gameobject", "árbol de objetos: padres, hijos y grupos"),
            ("physics2d", "physics rigidbody collision golem", "física 2D: choques, uniones y rayos"),
            ("navigation", "navmesh pathfinding agent", "caminos por zonas y campos de flechas"),
            ("animation", "animator skeleton ik", "momentos clave, mezclas y esqueletos"),
            ("tween", "ease easing bruma", "transiciones suaves"),
            (
                "geometry",
                "vec vector vector2 vector3 transform quaternion matrix rect vuelo espejo",
                "posiciones, figuras, giros y matrices en 2D y 3D",
            ),
            ("grid", "astar map laberinto", "mapas de casillas y caminos"),
            ("tilemap", "tiled tiles cripta", "mapas de casillas hechos con Tiled"),
            ("noise", "perlin simplex tormenta", "ruido para crear mundos"),
        ],
    ),
    (
        "Juego",
        &[
            ("input", "controls gamepad joystick garra", "acciones con teclado, ratón y mandos"),
            ("timer", "timers cooldown medianoche", "avisos después de un rato"),
            ("state_machine", "states fsm statemachine metamorfosis", "estados de un personaje"),
            ("random", "rand destino", "números al azar"),
            ("savegame", "save playerprefs reliquia", "guardar y cargar partidas"),
            ("localization", "translate i18n lenguas", "el juego en varios idiomas"),
            (
                "network",
                "socket sockets multiplayer udp tcp",
                "partidas en línea, TCP y UDP, también cifradas",
            ),
            ("replication", "netcode interpolation prediction", "que los demás se vean moverse suave"),
            ("websocket", "ws websockets", "hablar con navegadores y servidores web"),
            ("port_mapping", "upnp nat", "pedirle al router que abra un puerto"),
        ],
    ),
    (
        "Personajes",
        &[
            ("npc", "character dialogue personality alma", "personalidad, emociones, recuerdos y diálogo"),
            ("behavior", "steering ai behaviortree instinto", "moverse, percibir y decidir"),
        ],
    ),
    (
        "Datos",
        &[
            ("json", "pergamino", "leer y escribir JSON"),
            ("csv", "catacumba", "tablas CSV"),
            ("xml", "html dinastia", "leer y escribir XML"),
            ("config", "ini settings ritual", "archivos de configuración"),
            ("compression", "zip gzip deflate ataud", "comprimir, y archivos ZIP"),
            ("encoding", "base64 hex url disfraz", "base64, hexadecimal, direcciones web y HTML"),
            ("set", "hashset aquelarre", "conjuntos, sin repetidos"),
            ("deque", "stack cortejo", "filas por los dos lados"),
            ("priority_queue", "queue heap linaje", "filas con prioridad"),
            ("cache", "memoize guarida", "recordar lo que cuesta calcular"),
        ],
    ),
    (
        "Textos y números",
        &[
            ("regex", "re olfato", "buscar con patrones"),
            ("format", "fmt gala", "números para mostrar"),
            ("math", "maths alquimia", "raíces, ángulos y redondeo"),
            ("decimal", "money tesoro", "decimales exactos, para dinero"),
            ("bigint", "big leviatan", "enteros gigantes"),
            ("complex", "quimera", "números complejos"),
        ],
    ),
    (
        "Sistema",
        &[
            ("datetime", "dates date stopwatch eternidad", "fechas, horas y cronómetros"),
            ("path", "paths sendero", "rutas de archivos"),
            ("filesystem", "folders fs directory mausoleo", "carpetas completas"),
            ("arguments", "options argparse cli conjuro", "opciones con que se abre el programa"),
            ("logging", "log logger cronica", "registro de lo que pasa"),
            ("parallel", "tasks threads async thread legion", "hacer varias cosas a la vez"),
            ("process", "subprocess esbirro", "abrir otros programas"),
            ("http", "requests fetch cuervo", "pedir y enviar por internet"),
            ("hashing", "hash sha256 crypto sangre", "huellas de datos"),
            ("encryption", "cipher aes encrypt", "cifrar, firmar y acordar claves"),
            ("secrets", "secret password sombra", "claves y códigos secretos"),
        ],
    ),
];

/// La biblioteca que se suele llamar `common` en otros lenguajes.
pub fn find(common: &str) -> Option<&'static str> {
    GROUPS.iter().flat_map(|g| g.1).find(|l| l.1.split(' ').any(|n| n == common)).map(|l| l.0)
}

pub fn list() -> String {
    let mut out = String::from("Bibliotecas incluidas. Se usan con `import`:\n");
    for (group, libraries) in GROUPS {
        out += &format!("\n{group}\n");
        for (name, _, about) in *libraries {
            out += &format!("  {name:<16}{about}\n");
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
