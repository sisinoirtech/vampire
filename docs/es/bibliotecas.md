# Bibliotecas

[English](../en/libraries.md) · [Volver al comienzo](../../README.es.md)

Vampire trae **203 bibliotecas**. No hay que instalar nada: escribe `import` con el nombre en la cabecera, y tu programa lleva solo las funciones que uses.

Para ver todo lo que trae una:

```bash
vampire map physics2d
```

Cada nombre lleva a su código, con comentarios sobre cómo se usa.

[Ventana y dibujo](#ventana-y-dibujo) · [3D](#3d) · [Sonido](#sonido) · [Mundo y movimiento](#mundo-y-movimiento) · [Juego](#juego) · [Personajes](#personajes) · [Datos](#datos) · [Textos y números](#textos-y-números) · [Sistema](#sistema) · [Menús y controles](#menús-y-controles) · [Física](#física) · [Escenas y objetos](#escenas-y-objetos) · [Piezas de juego](#piezas-de-juego) · [Mundos](#mundos) · [Números](#números) · [Animación](#animación) · [En línea](#en-línea) · [Vender](#vender) · [Revisar](#revisar) · [Medios](#medios)

## Ventana y dibujo

| | |
|---|---|
| [`window`](../../lib/window.vamp) | Ventana, dibujo, teclado, ratón, pantalla táctil y lienzos |
| [`image`](../../lib/image.vamp) | Imágenes: cargar, editar puntos y guardar |
| [`sprite`](../../lib/sprite.vamp) | Láminas y animaciones por cuadros |
| [`font`](../../lib/font.vamp) | Letras de cualquier tipografía TTF u OTF |
| [`camera`](../../lib/camera.vamp) | La cámara que sigue al personaje, y quien la filma |
| [`cloth2d`](../../lib/cloth2d.vamp) | Capas, pelo y banderas que ondean, en 2D |
| [`lighting2d`](../../lib/lighting2d.vamp) | Luces y sombras en 2D |
| [`particles`](../../lib/particles.vamp) | Partículas: fuego, humo y chispas |
| [`color`](../../lib/color.vamp) | Mezclas y degradados de color |
| [`ui`](../../lib/ui.vamp) | Menús, tablas, árboles, diálogos y barras |
| [`richtext`](../../lib/richtext.vamp) | Texto con colores, dibujos y letras que se mueven |
| [`text_editor`](../../lib/text_editor.vamp) | Campo de texto grande, con selección y colores |
| [`video`](../../lib/video.vamp) | Películas y cámara web |
| [`drawing`](../../lib/drawing.vamp) | Figuras suaves, sombras, degradados, estelas y máscaras |
| [`svg`](../../lib/svg.vamp) | Dibujos SVG de cualquier tamaño |
| [`atlas`](../../lib/atlas.vamp) | Juntar dibujos en una lámina y leer Aseprite |
| [`desktop`](../../lib/desktop.vamp) | Íconos, avisos, pantallas y lo demás del sistema |
| [`shaping`](../../lib/shaping.vamp) | Árabe, hebreo y dónde cortar una línea en cada idioma |
| [`effects2d`](../../lib/effects2d.vamp) | Rayos, láseres, ondas, destellos y cambios de escena |
| [`normal_lighting2d`](../../lib/normal_lighting2d.vamp) | Luz con relieve en dibujos 2D |

## 3D

| | |
|---|---|
| [`render3d`](../../lib/render3d.vamp) | Dibujar en 3D: luces, sombras, materiales y niebla |
| [`mesh`](../../lib/mesh.vamp) | Figuras y terrenos en 3D |
| [`model3d`](../../lib/model3d.vamp) | Personajes y objetos de Blender, con animaciones |
| [`physics3d`](../../lib/physics3d.vamp) | Física 3D: choques, uniones, personajes y autos |
| [`particles3d`](../../lib/particles3d.vamp) | Partículas en 3D: fuego, humo, chispas, lluvia |
| [`terrain`](../../lib/terrain.vamp) | Terrenos que se esculpen, se pintan y se pueblan |
| [`softbody`](../../lib/softbody.vamp) | Telas, cuerdas y cuerpos blandos |
| [`csg`](../../lib/csg.vamp) | Restar, unir y partir cuerpos |
| [`light_baker`](../../lib/light_baker.vamp) | Luz calculada de antemano |
| [`shader`](../../lib/shader.vamp) | Efectos: brillo, desenfoque, pantalla vieja, o propios |
| [`post`](../../lib/post.vamp) | Efectos de cine: brillo, enfoque, reflejos y colores |
| [`sky`](../../lib/sky.vamp) | Día y noche, nubes, estrellas y clima |
| [`mesh_tools`](../../lib/mesh_tools.vamp) | Quitar triángulos, biselar, redondear y desdoblar mallas |
| [`voxel`](../../lib/voxel.vamp) | Mundos de cubos y superficies suaves |
| [`lines3d`](../../lib/lines3d.vamp) | Líneas y estelas en 3D |
| [`scene3d`](../../lib/scene3d.vamp) | Objetos 3D unos dentro de otros |
| [`camera3d`](../../lib/camera3d.vamp) | Cámaras que siguen, orbitan y hacen tomas |
| [`curves`](../../lib/curves.vamp) | Curvas y caminos en 3D |
| [`water`](../../lib/water.vamp) | Mares con olas, lagos y ríos |
| [`foliage`](../../lib/foliage.vamp) | Árboles hechos por código y pasto que se pisa |
| [`text3d`](../../lib/text3d.vamp) | Letras con grosor |
| [`panel3d`](../../lib/panel3d.vamp) | Menús y pantallas dentro del mundo |
| [`portal`](../../lib/portal.vamp) | Puertas que dejan ver otro lugar |
| [`gpu_particles`](../../lib/gpu_particles.vamp) | Cientos de miles de partículas en la tarjeta de video |
| [`shader_graph`](../../lib/shader_graph.vamp) | Efectos armados con piezas, sin escribir código |
| [`compute`](../../lib/compute.vamp) | Cuentas enormes en la tarjeta de video |
| [`lightmap`](../../lib/lightmap.vamp) | La luz calculada de antemano, en una imagen |
| [`raytracer`](../../lib/raytracer.vamp) | Luz rayo por rayo, para portadas |
| [`gltf_export`](../../lib/gltf_export.vamp) | Guardar modelos en glTF |
| [`fbx`](../../lib/fbx.vamp) | Abrir modelos FBX |
| [`vr`](../../lib/vr.vamp) | Realidad virtual con visores |
| [`augmented`](../../lib/augmented.vamp) | Cosas en 3D sobre una hoja impresa |

## Sonido

| | |
|---|---|
| [`audio`](../../lib/audio.vamp) | Efectos y música WAV, OGG y MP3, canales y micrófono |
| [`music`](../../lib/music.vamp) | Música por capas, listas y ritmo |
| [`subtitles`](../../lib/subtitles.vamp) | Subtítulos que siguen a la voz |
| [`sequencer`](../../lib/sequencer.vamp) | Música con notas, patrones y archivos MIDI |
| [`speech`](../../lib/speech.vamp) | Leer textos en voz alta y voces inventadas |
| [`voice_commands`](../../lib/voice_commands.vamp) | Entender palabras que se le enseñaron |
| [`voice_chat`](../../lib/voice_chat.vamp) | Hablar entre jugadores |
| [`fourier`](../../lib/fourier.vamp) | De qué frecuencias está hecho un sonido |

## Mundo y movimiento

| | |
|---|---|
| [`scene`](../../lib/scene.vamp) | Árbol de objetos: padres, hijos y grupos |
| [`physics2d`](../../lib/physics2d.vamp) | Física 2D: choques, uniones y rayos |
| [`navigation`](../../lib/navigation.vamp) | Caminos por zonas y campos de flechas |
| [`animation`](../../lib/animation.vamp) | Momentos clave, mezclas y esqueletos |
| [`tween`](../../lib/tween.vamp) | Transiciones suaves |
| [`geometry`](../../lib/geometry.vamp) | Posiciones, figuras, giros y matrices en 2D y 3D |
| [`grid`](../../lib/grid.vamp) | Mapas de casillas y caminos |
| [`tilemap`](../../lib/tilemap.vamp) | Mapas de casillas hechos con Tiled o LDtk |
| [`noise`](../../lib/noise.vamp) | Ruido para crear mundos |

## Juego

| | |
|---|---|
| [`input`](../../lib/input.vamp) | Acciones con teclado, ratón y mandos |
| [`timer`](../../lib/timer.vamp) | Avisos después de un rato |
| [`state_machine`](../../lib/state_machine.vamp) | Estados de un personaje |
| [`random`](../../lib/random.vamp) | Números al azar |
| [`savegame`](../../lib/savegame.vamp) | Guardar y cargar partidas |
| [`localization`](../../lib/localization.vamp) | El juego en varios idiomas |
| [`network`](../../lib/network.vamp) | Partidas en línea, TCP y UDP, también cifradas |
| [`replication`](../../lib/replication.vamp) | Que los demás se vean moverse suave |
| [`websocket`](../../lib/websocket.vamp) | Hablar con navegadores y servidores web |
| [`port_mapping`](../../lib/port_mapping.vamp) | Pedirle al router que abra un puerto |

## Personajes

| | |
|---|---|
| [`npc`](../../lib/npc.vamp) | Personalidad, emociones, recuerdos y diálogo |
| [`behavior`](../../lib/behavior.vamp) | Moverse, percibir y decidir |
| [`behavior_tree`](../../lib/behavior_tree.vamp) | Árboles de decisiones |
| [`behavior3d`](../../lib/behavior3d.vamp) | Perseguir, huir y rodear en 3D |
| [`crowd`](../../lib/crowd.vamp) | Multitudes que no se chocan |
| [`tactics`](../../lib/tactics.vamp) | Coberturas y mapas de peligro |
| [`schedule`](../../lib/schedule.vamp) | Rutinas del día |
| [`navigation3d`](../../lib/navigation3d.vamp) | Caminos en 3D |
| [`neural`](../../lib/neural.vamp) | Redes que aprenden |

## Datos

| | |
|---|---|
| [`json`](../../lib/json.vamp) | Leer y escribir JSON |
| [`csv`](../../lib/csv.vamp) | Tablas CSV |
| [`xml`](../../lib/xml.vamp) | Leer y escribir XML |
| [`config`](../../lib/config.vamp) | Archivos de configuración |
| [`compression`](../../lib/compression.vamp) | Comprimir, y archivos ZIP |
| [`encoding`](../../lib/encoding.vamp) | Base64, hexadecimal, direcciones web y HTML |
| [`set`](../../lib/set.vamp) | Conjuntos, sin repetidos |
| [`deque`](../../lib/deque.vamp) | Filas por los dos lados |
| [`priority_queue`](../../lib/priority_queue.vamp) | Filas con prioridad |
| [`cache`](../../lib/cache.vamp) | Recordar lo que cuesta calcular |
| [`binary`](../../lib/binary.vamp) | Datos en pocos bytes |
| [`serialize`](../../lib/serialize.vamp) | Guardar y leer cualquier valor solo |
| [`settings`](../../lib/settings.vamp) | Los ajustes del jugador, que se guardan solos |
| [`assets`](../../lib/assets.vamp) | Cargar cada archivo una vez, de a poco, y ver sus cambios |
| [`yaml`](../../lib/yaml.vamp) | Leer y escribir YAML y TOML |
| [`database`](../../lib/database.vamp) | Bases de datos SQLite |
| [`mods`](../../lib/mods.vamp) | Que otros agreguen cosas al juego |

## Textos y números

| | |
|---|---|
| [`regex`](../../lib/regex.vamp) | Buscar con patrones |
| [`format`](../../lib/format.vamp) | Números para mostrar |
| [`math`](../../lib/math.vamp) | Raíces, ángulos y redondeo |
| [`decimal`](../../lib/decimal.vamp) | Decimales exactos, para dinero |
| [`bigint`](../../lib/bigint.vamp) | Enteros gigantes |
| [`complex`](../../lib/complex.vamp) | Números complejos |

## Sistema

| | |
|---|---|
| [`datetime`](../../lib/datetime.vamp) | Fechas, horas y cronómetros |
| [`path`](../../lib/path.vamp) | Rutas de archivos |
| [`filesystem`](../../lib/filesystem.vamp) | Carpetas completas |
| [`arguments`](../../lib/arguments.vamp) | Opciones con que se abre el programa |
| [`logging`](../../lib/logging.vamp) | Registro de lo que pasa |
| [`parallel`](../../lib/parallel.vamp) | Hacer varias cosas a la vez |
| [`process`](../../lib/process.vamp) | Abrir otros programas |
| [`http`](../../lib/http.vamp) | Pedir y enviar por internet |
| [`hashing`](../../lib/hashing.vamp) | Huellas de datos |
| [`encryption`](../../lib/encryption.vamp) | Cifrar, firmar y acordar claves |
| [`secrets`](../../lib/secrets.vamp) | Claves y códigos secretos |

## Menús y controles

| | |
|---|---|
| [`layout`](../../lib/layout.vamp) | Filas, columnas y cosas pegadas a una esquina |
| [`hud`](../../lib/hud.vamp) | Barras de vida, minimapa, marcas, números de daño y avisos |
| [`charts`](../../lib/charts.vamp) | Gráficos de líneas, barras, tortas y radares |
| [`accessibility`](../../lib/accessibility.vamp) | Colores para daltónicos, letras grandes y menos movimiento |
| [`input_actions`](../../lib/input_actions.vamp) | Jugadas de lucha, botones guardados, mantener y tocar dos veces |
| [`input_recording`](../../lib/input_recording.vamp) | Grabar lo que se aprieta y repetirlo igual |
| [`touch_controls`](../../lib/touch_controls.vamp) | Palancas y botones en pantalla, y gestos |
| [`gyro`](../../lib/gyro.vamp) | Apuntar moviendo el mando |
| [`local_players`](../../lib/local_players.vamp) | Varios jugadores en la misma pantalla |
| [`midi_input`](../../lib/midi_input.vamp) | Teclados y perillas MIDI |

## Física

| | |
|---|---|
| [`physics2d_kit`](../../lib/physics2d_kit.vamp) | Cuerdas, gelatina, muñecos, autos y agua en 2D |
| [`physics3d_kit`](../../lib/physics3d_kit.vamp) | Muñecos con fuerza, cosas que se rompen y varios núcleos |
| [`vehicles`](../../lib/vehicles.vamp) | Autos con cambios, motos, barcos, aviones y helicópteros |
| [`fluid`](../../lib/fluid.vamp) | Líquidos hechos de gotas |

## Escenas y objetos

| | |
|---|---|
| [`entities`](../../lib/entities.vamp) | Miles de objetos hechos de datos |
| [`blueprint`](../../lib/blueprint.vamp) | Moldes de objetos para crear copias |
| [`scene_file`](../../lib/scene_file.vamp) | Escenas guardadas en archivos |
| [`scene_manager`](../../lib/scene_manager.vamp) | Cambiar de escena |
| [`signals`](../../lib/signals.vamp) | Avisos entre partes del juego |
| [`object_pool`](../../lib/object_pool.vamp) | Reutilizar objetos en vez de crearlos |
| [`spawner`](../../lib/spawner.vamp) | Oleadas y aparición de objetos |
| [`streaming`](../../lib/streaming.vamp) | Cargar el mundo por pedazos |
| [`spatial`](../../lib/spatial.vamp) | Encontrar rápido lo que está cerca |
| [`game_loop`](../../lib/game_loop.vamp) | Pasos fijos, pausa y cámara lenta |
| [`coroutine`](../../lib/coroutine.vamp) | Acciones que duran varios cuadros |
| [`undo`](../../lib/undo.vamp) | Deshacer y rehacer |

## Piezas de juego

| | |
|---|---|
| [`health`](../../lib/health.vamp) | Vida, escudos y daño por tipo |
| [`combat`](../../lib/combat.vamp) | Golpes, defensas y retrocesos |
| [`stats`](../../lib/stats.vamp) | Fuerza, velocidad y efectos que las cambian |
| [`ability`](../../lib/ability.vamp) | Poderes con costo y espera |
| [`inventory`](../../lib/inventory.vamp) | Mochila, equipo, botín y recetas |
| [`quest`](../../lib/quest.vamp) | Misiones y objetivos |
| [`dialogue`](../../lib/dialogue.vamp) | Conversaciones con opciones |
| [`turns`](../../lib/turns.vamp) | Juegos por turnos |
| [`cards`](../../lib/cards.vamp) | Mazos y cartas |
| [`board`](../../lib/board.vamp) | Tableros |
| [`rhythm`](../../lib/rhythm.vamp) | Juegos de ritmo |
| [`building`](../../lib/building.vamp) | Construir en una cuadrícula |
| [`racing`](../../lib/racing.vamp) | Carreras, vueltas y puestos |
| [`platformer`](../../lib/platformer.vamp) | Personaje de plataformas |
| [`topdown`](../../lib/topdown.vamp) | Personaje visto desde arriba |
| [`first_person`](../../lib/first_person.vamp) | Personaje en primera y tercera persona |

## Mundos

| | |
|---|---|
| [`worldgen`](../../lib/worldgen.vamp) | Islas, mazmorras y ciudades hechas por código |
| [`hexgrid`](../../lib/hexgrid.vamp) | Tableros de hexágonos |
| [`autotile`](../../lib/autotile.vamp) | Casillas que se unen solas |
| [`regions`](../../lib/regions.vamp) | Zonas y qué toca a qué |
| [`polygon`](../../lib/polygon.vamp) | Unir, cortar y ensanchar figuras |
| [`lsystem`](../../lib/lsystem.vamp) | Plantas y textos que crecen con reglas |

## Números

| | |
|---|---|
| [`statistics`](../../lib/statistics.vamp) | Promedios, curvas y pruebas |
| [`simd`](../../lib/simd.vamp) | Muchas cuentas a la vez |

## Animación

| | |
|---|---|
| [`animator`](../../lib/animator.vamp) | Estados, mezclas y capas de animación |
| [`timeline`](../../lib/timeline.vamp) | Escenas en una línea de tiempo |
| [`skeleton2d`](../../lib/skeleton2d.vamp) | Personajes 2D con huesos y piel |
| [`spine`](../../lib/spine.vamp) | Leer personajes de Spine y DragonBones |
| [`rigging3d`](../../lib/rigging3d.vamp) | Pies en el suelo, pelo, y animaciones de otro personaje |
| [`procedural_walk`](../../lib/procedural_walk.vamp) | Patas que caminan solas |
| [`lip_sync`](../../lib/lip_sync.vamp) | Bocas que siguen la voz |

## En línea

| | |
|---|---|
| [`reliable`](../../lib/reliable.vamp) | Mensajes rápidos que igual llegan, y probar con mala red |
| [`remote_calls`](../../lib/remote_calls.vamp) | Llamar funciones en otro equipo |
| [`state_sync`](../../lib/state_sync.vamp) | Que el estado de la partida se copie solo |
| [`rollback`](../../lib/rollback.vamp) | Volver atrás y repetir, para juegos de pelea |
| [`lag_compensation`](../../lib/lag_compensation.vamp) | Que cuente el tiro que el jugador vio |
| [`lobby`](../../lib/lobby.vamp) | Salas, rivales parejos y partidas en la misma casa |
| [`relay`](../../lib/relay.vamp) | Conectar jugadores detrás de sus routers |
| [`online`](../../lib/online.vamp) | El servidor propio: cuentas, récords, nube y chat |

## Vender

| | |
|---|---|
| [`steam`](../../lib/steam.vamp) | Logros, nube y expansiones de Steam |
| [`purchases`](../../lib/purchases.vamp) | Lo que el jugador compró, y códigos firmados |
| [`ads`](../../lib/ads.vamp) | Anuncios propios y premios por mirarlos |
| [`analytics`](../../lib/analytics.vamp) | Cómo se juega, con permiso y sin nombres |
| [`reminders`](../../lib/reminders.vamp) | Avisos en el escritorio |
| [`splash`](../../lib/splash.vamp) | Los logos del comienzo |
| [`crash_report`](../../lib/crash_report.vamp) | Qué pasó cuando el juego se cerró solo |

## Revisar

| | |
|---|---|
| [`debug_draw`](../../lib/debug_draw.vamp) | Dibujos para ver qué pasa por dentro |
| [`console`](../../lib/console.vamp) | Una consola de órdenes dentro del juego |
| [`profiler`](../../lib/profiler.vamp) | En qué se va el tiempo de cada cuadro |
| [`inspector`](../../lib/inspector.vamp) | Ver y cambiar valores mientras se juega |
| [`image_compare`](../../lib/image_compare.vamp) | Probar que la pantalla se ve igual |
| [`playtest`](../../lib/playtest.vamp) | Jugar solo miles de veces |
| [`job_graph`](../../lib/job_graph.vamp) | Tareas en varios núcleos que se esperan |

## Medios

| | |
|---|---|
| [`recorder`](../../lib/recorder.vamp) | Grabar el juego en un video o GIF |
| [`video_convert`](../../lib/video_convert.vamp) | Usar videos en cualquier formato |
