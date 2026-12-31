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
            (
                "drawing",
                "shapes vector2d gradient",
                "figuras suaves, sombras, degradados, estelas y máscaras",
            ),
            ("svg", "vector", "dibujos SVG de cualquier tamaño"),
            ("atlas", "spriteatlas spritesheet aseprite", "juntar dibujos en una lámina y leer Aseprite"),
            (
                "desktop",
                "tray notification clipboard cursor battery",
                "íconos, avisos, pantallas y lo demás del sistema",
            ),
            ("shaping", "bidi arabic harfbuzz", "árabe, hebreo y dónde cortar una línea en cada idioma"),
            (
                "effects2d",
                "transition flash laser lightning",
                "rayos, láseres, ondas, destellos y cambios de escena",
            ),
            ("normal_lighting2d", "normalmap2d", "luz con relieve en dibujos 2D"),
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
            (
                "post",
                "postprocessing bloom ssao tonemapping dof",
                "efectos de cine: brillo, enfoque, reflejos y colores",
            ),
            ("sky", "skybox weather daynight", "día y noche, nubes, estrellas y clima"),
            (
                "mesh_tools",
                "decimate simplify uv bevel subdivide",
                "quitar triángulos, biselar, redondear y desdoblar mallas",
            ),
            ("voxel", "minecraft marching_cubes", "mundos de cubos y superficies suaves"),
            ("lines3d", "linerenderer trailrenderer", "líneas y estelas en 3D"),
            ("scene3d", "node3d transform", "objetos 3D unos dentro de otros"),
            ("camera3d", "cinemachine springarm3d", "cámaras que siguen, orbitan y hacen tomas"),
            ("curves", "spline path3d", "curvas y caminos en 3D"),
            ("water", "ocean river lake", "mares con olas, lagos y ríos"),
            ("foliage", "speedtree trees grass", "árboles hechos por código y pasto que se pisa"),
            ("text3d", "textmesh label3d", "letras con grosor"),
            ("panel3d", "worldspace_ui subviewport", "menús y pantallas dentro del mundo"),
            ("portal", "teleport", "puertas que dejan ver otro lugar"),
            (
                "gpu_particles",
                "gpuparticles3d vfxgraph",
                "cientos de miles de partículas en la tarjeta de video",
            ),
            ("shader_graph", "shadergraph visualshader", "efectos armados con piezas, sin escribir código"),
            ("compute", "computeshader gpgpu", "cuentas enormes en la tarjeta de video"),
            ("lightmap", "lightmapping baked gi", "la luz calculada de antemano, en una imagen"),
            ("raytracer", "path tracing raytracing render", "luz rayo por rayo, para portadas"),
            ("gltf_export", "glb gltfdocument exporter", "guardar modelos en glTF"),
            ("fbx", "autodesk maya mixamo ufbx", "abrir modelos FBX"),
            ("vr", "xr openxr virtual reality headset quest", "realidad virtual con visores"),
            ("augmented", "ar foundation aruco marker", "cosas en 3D sobre una hoja impresa"),
        ],
    ),
    (
        "Sonido",
        &[
            ("audio", "sound music mixer aullido", "efectos y música WAV, OGG y MP3, canales y micrófono"),
            ("music", "playlist adaptive", "música por capas, listas y ritmo"),
            ("subtitles", "captions srt vtt", "subtítulos que siguen a la voz"),
            ("sequencer", "midi soundfont tracker", "música con notas, patrones y archivos MIDI"),
            ("speech", "tts text_to_speech", "leer textos en voz alta y voces inventadas"),
            ("voice_commands", "speech_recognition", "entender palabras que se le enseñaron"),
            ("voice_chat", "voip opus", "hablar entre jugadores"),
            ("fourier", "fft dsp", "de qué frecuencias está hecho un sonido"),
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
            ("tilemap", "tiled tiles cripta", "mapas de casillas hechos con Tiled o LDtk"),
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
            ("behavior_tree", "bt", "árboles de decisiones"),
            ("behavior3d", "steering3d", "perseguir, huir y rodear en 3D"),
            ("crowd", "rvo avoidance", "multitudes que no se chocan"),
            ("tactics", "influence cover", "coberturas y mapas de peligro"),
            ("schedule", "routine", "rutinas del día"),
            ("navigation3d", "navmesh navigationagent3d", "caminos en 3D"),
            ("neural", "neural network ml-agents machine learning", "redes que aprenden"),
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
            ("binary", "bytebuffer streampeer bitstream", "datos en pocos bytes"),
            ("serialize", "serde jsonutility pickle", "guardar y leer cualquier valor solo"),
            ("settings", "playerprefs preferences options", "los ajustes del jugador, que se guardan solos"),
            (
                "assets",
                "resources addressables resourceloader",
                "cargar cada archivo una vez, de a poco, y ver sus cambios",
            ),
            ("yaml", "yml toml", "leer y escribir YAML y TOML"),
            ("database", "sqlite sql", "bases de datos SQLite"),
            ("mods", "modding workshop addons", "que otros agreguen cosas al juego"),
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
    (
        "Menús y controles",
        &[
            ("layout", "anchors flex grid_container", "filas, columnas y cosas pegadas a una esquina"),
            ("hud", "healthbar minimap toast", "barras de vida, minimapa, marcas, números de daño y avisos"),
            ("charts", "plot graph", "gráficos de líneas, barras, tortas y radares"),
            (
                "accessibility",
                "a11y colorblind",
                "colores para daltónicos, letras grandes y menos movimiento",
            ),
            (
                "input_actions",
                "combo buffer hold tap",
                "jugadas de lucha, botones guardados, mantener y tocar dos veces",
            ),
            ("input_recording", "replay demo", "grabar lo que se aprieta y repetirlo igual"),
            ("touch_controls", "joystick gestures mobile", "palancas y botones en pantalla, y gestos"),
            ("gyro", "gyroscope motion", "apuntar moviendo el mando"),
            ("local_players", "splitscreen couch", "varios jugadores en la misma pantalla"),
            ("midi_input", "midi keyboard piano", "teclados y perillas MIDI"),
        ],
    ),
    (
        "Física",
        &[
            (
                "physics2d_kit",
                "rope2d softbody2d ragdoll2d",
                "cuerdas, gelatina, muñecos, autos y agua en 2D",
            ),
            ("cloth2d", "cape hair flag softbody2d", "capas, pelo y banderas que ondean, en 2D"),
            ("physics3d_kit", "ragdoll fracture", "muñecos con fuerza, cosas que se rompen y varios núcleos"),
            (
                "vehicles",
                "car plane boat wheelcollider",
                "autos con cambios, motos, barcos, aviones y helicópteros",
            ),
            ("fluid", "liquid sph", "líquidos hechos de gotas"),
        ],
    ),
    (
        "Escenas y objetos",
        &[
            ("entities", "ecs", "miles de objetos hechos de datos"),
            ("blueprint", "prefab packedscene", "moldes de objetos para crear copias"),
            ("scene_file", "tscn", "escenas guardadas en archivos"),
            ("scene_manager", "sceneloader", "cambiar de escena"),
            ("signals", "events delegate", "avisos entre partes del juego"),
            ("object_pool", "pool", "reutilizar objetos en vez de crearlos"),
            ("spawner", "waves", "oleadas y aparición de objetos"),
            ("streaming", "chunks world_partition", "cargar el mundo por pedazos"),
            ("spatial", "quadtree octree", "encontrar rápido lo que está cerca"),
            ("game_loop", "fixedupdate", "pasos fijos, pausa y cámara lenta"),
            ("coroutine", "yield tween_sequence", "acciones que duran varios cuadros"),
            ("undo", "undoredo", "deshacer y rehacer"),
        ],
    ),
    (
        "Piezas de juego",
        &[
            ("health", "damage hp", "vida, escudos y daño por tipo"),
            ("combat", "hitbox hurtbox", "golpes, defensas y retrocesos"),
            ("stats", "attributes buffs", "fuerza, velocidad y efectos que las cambian"),
            ("ability", "skills spells", "poderes con costo y espera"),
            ("inventory", "items loot crafting", "mochila, equipo, botín y recetas"),
            ("quest", "missions objectives", "misiones y objetivos"),
            ("dialogue", "yarn ink", "conversaciones con opciones"),
            ("turns", "initiative", "juegos por turnos"),
            ("cards", "deck", "mazos y cartas"),
            ("board", "chess match3", "tableros"),
            ("rhythm", "beat", "juegos de ritmo"),
            ("building", "placement", "construir en una cuadrícula"),
            ("racing", "laps", "carreras, vueltas y puestos"),
            ("platformer", "characterbody2d", "personaje de plataformas"),
            ("topdown", "rpg", "personaje visto desde arriba"),
            ("first_person", "fps charactercontroller", "personaje en primera y tercera persona"),
        ],
    ),
    (
        "Mundos",
        &[
            ("worldgen", "procedural dungeon wfc", "islas, mazmorras y ciudades hechas por código"),
            ("hexgrid", "hexagon", "tableros de hexágonos"),
            ("autotile", "ruletile terrainset", "casillas que se unen solas"),
            ("regions", "zones", "zonas y qué toca a qué"),
            ("polygon", "clipper boolean2d", "unir, cortar y ensanchar figuras"),
            ("lsystem", "grammar tracery", "plantas y textos que crecen con reglas"),
        ],
    ),
    (
        "Números",
        &[
            ("statistics", "stats_math", "promedios, curvas y pruebas"),
            ("simd", "vector intrinsics burst mathf", "muchas cuentas a la vez"),
        ],
    ),
    (
        "Animación",
        &[
            ("animator", "animationtree mecanim statemachine", "estados, mezclas y capas de animación"),
            ("timeline", "sequencer cutscene", "escenas en una línea de tiempo"),
            ("skeleton2d", "skinnedmesh2d polygon2d", "personajes 2D con huesos y piel"),
            ("spine", "dragonbones", "leer personajes de Spine y DragonBones"),
            (
                "rigging3d",
                "ik retarget footik springbone rootmotion",
                "pies en el suelo, pelo, y animaciones de otro personaje",
            ),
            ("procedural_walk", "spider legs", "patas que caminan solas"),
            ("lip_sync", "visemes", "bocas que siguen la voz"),
        ],
    ),
    (
        "En línea",
        &[
            (
                "reliable",
                "udp enet reliable transport netcode",
                "mensajes rápidos que igual llegan, y probar con mala red",
            ),
            ("remote_calls", "rpc remote procedure call", "llamar funciones en otro equipo"),
            (
                "state_sync",
                "networkvariable multiplayersynchronizer replication",
                "que el estado de la partida se copie solo",
            ),
            ("rollback", "ggpo netcode prediction", "volver atrás y repetir, para juegos de pelea"),
            ("lag_compensation", "hit rewind", "que cuente el tiro que el jugador vio"),
            (
                "lobby",
                "matchmaking rooms lan discovery elo",
                "salas, rivales parejos y partidas en la misma casa",
            ),
            ("relay", "nat punch hole punching stun turn", "conectar jugadores detrás de sus routers"),
            (
                "online",
                "playfab accounts leaderboards cloud chat",
                "el servidor propio: cuentas, récords, nube y chat",
            ),
        ],
    ),
    (
        "Vender",
        &[
            ("steam", "steamworks achievements dlc", "logros, nube y expansiones de Steam"),
            ("purchases", "iap store license keys", "lo que el jugador compró, y códigos firmados"),
            ("ads", "advertisement banners rewarded", "anuncios propios y premios por mirarlos"),
            ("analytics", "telemetry metrics", "cómo se juega, con permiso y sin nombres"),
            ("reminders", "push local notifications", "avisos en el escritorio"),
            ("splash", "logo intro boot", "los logos del comienzo"),
            ("crash_report", "crash sentry bugsnag", "qué pasó cuando el juego se cerró solo"),
        ],
    ),
    (
        "Revisar",
        &[
            ("debug_draw", "gizmos handles drawline", "dibujos para ver qué pasa por dentro"),
            ("console", "cheats commands terminal", "una consola de órdenes dentro del juego"),
            ("profiler", "fps performance", "en qué se va el tiempo de cada cuadro"),
            ("inspector", "editor properties watch", "ver y cambiar valores mientras se juega"),
            ("image_compare", "screenshot golden test", "probar que la pantalla se ve igual"),
            ("playtest", "bot monkey heatmap balance", "jugar solo miles de veces"),
            ("job_graph", "jobs dependencies tasks", "tareas en varios núcleos que se esperan"),
        ],
    ),
    (
        "Medios",
        &[
            ("recorder", "video capture gif mp4 moviewriter", "grabar el juego en un video o GIF"),
            ("video_convert", "ffmpeg webm mov", "usar videos en cualquier formato"),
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
            out += &format!("  {name:<20}{about}\n");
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
