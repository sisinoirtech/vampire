# De Unity y Godot a Vampire

Qué traen los dos motores más usados, y cómo se hace lo mismo en Vampire con código. Las cantidades salen de sus fuentes oficiales: [Unity](https://github.com/Unity-Technologies/UnityCsReference), con 2.685 tipos y 6.001 funciones públicas, y [Godot](https://github.com/godotengine/godot/tree/master/doc/classes), con 1.106 clases y 10.987 funciones.

Una buena parte existe para el editor o para conectar piezas: eso le toca a **`noir`, el motor de Vampire**, que vendrá después y usará estas bibliotecas.

## Listo

| Para | En Unity | En Godot | En Vampire |
|---|---|---|---|
| Matemática | `Mathf` | `@GlobalScope` | [`alquimia`](../lib/alquimia.vamp) |
| Posiciones, rectángulos y curvas | `Vector2`, `Vector3`, `Rect` | `Vector2`, `Vector3`, `Rect2`, `Curve2D` | [`vuelo`](../lib/vuelo.vamp) |
| Giros en 3D | `Matrix4x4`, `Quaternion` | `Transform3D`, `Basis`, `Projection` | [`espejo`](../lib/espejo.vamp) |
| Azar | `Random` | `RandomNumberGenerator` | [`destino`](../lib/destino.vamp) |
| Ventana y dibujo | `Screen`, `Graphics`, `GL` | `Window`, `CanvasItem`, `DisplayServer` | [`castillo`](../lib/castillo.vamp) |
| Imágenes | `Texture2D`, `Sprite` | `Texture2D`, `Image`, `Sprite2D` | [`retrato`](../lib/retrato.vamp) |
| Animación por cuadros | `Animation`, `SpriteRenderer` | `AnimatedSprite2D`, `SpriteFrames` | [`aleteo`](../lib/aleteo.vamp) |
| Transiciones y curvas | `AnimationCurve`; el resto, aparte | `Tween`, `Curve` | [`bruma`](../lib/bruma.vamp) |
| Estados del personaje | `Animator`, `StateMachineBehaviour` | `AnimationTree`, `AnimationNodeStateMachine` | [`metamorfosis`](../lib/metamorfosis.vamp) |
| Sonido | `AudioSource`, `AudioClip` | `AudioStreamPlayer` | [`aullido`](../lib/aullido.vamp) |
| Teclado, ratón, mandos y acciones | `Input` | `Input`, `InputMap` | [`garra`](../lib/garra.vamp) |
| Cámara, temblor y fondos lejanos | `Camera`; el resto, aparte | `Camera2D`, `Parallax2D` | [`acecho`](../lib/acecho.vamp) |
| Física en 2D | `Rigidbody2D`, `Collider2D`, `Physics2D` | `RigidBody2D`, `Area2D`, `RayCast2D` | [`golem`](../lib/golem.vamp). Las cajas no giran |
| Mapas de casillas y caminos | `Grid`, `NavMesh` | `AStarGrid2D`, `AStar2D` | [`laberinto`](../lib/laberinto.vamp) |
| Mapas hechos en un editor | `Tilemap` | `TileMapLayer`, `TileSet` | [`cripta`](../lib/cripta.vamp), que lee los de Tiled |
| Partículas | `ParticleSystem` | `GPUParticles2D`, `CPUParticles2D` | [`cenizas`](../lib/cenizas.vamp) |
| Menús | `Button`, `Slider`, `UIElements` | `Control`, `Button`, `ProgressBar` | [`grimorio`](../lib/grimorio.vamp) |
| Esperas y repeticiones | `Invoke`, `Coroutine`, `Time` | `Timer`, `SceneTree.create_timer` | [`medianoche`](../lib/medianoche.vamp) |
| Ruido para mundos | `Mathf.PerlinNoise` | `FastNoiseLite` | [`tormenta`](../lib/tormenta.vamp) |
| Colores | `Color`, `Gradient` | `Color`, `Gradient` | [`vitral`](../lib/vitral.vamp) |
| Guardar partidas | `PlayerPrefs`, `JsonUtility` | `ConfigFile`, `FileAccess` | [`reliquia`](../lib/reliquia.vamp) |
| Idiomas | `SystemLanguage`; el resto, aparte | `Translation`, `TranslationServer` | [`lenguas`](../lib/lenguas.vamp) |
| Varias cosas a la vez | `Awaitable`, `IJob` | `Thread`, `WorkerThreadPool` | [`legion`](../lib/legion.vamp) |
| Internet | `UnityWebRequest` | `HTTPRequest`, `HTTPClient` | [`cuervo`](../lib/cuervo.vamp) |
| Moverse, percibir y decidir | `NavMeshAgent`; el resto, aparte | `NavigationAgent2D` | [`instinto`](../lib/instinto.vamp) |
| Personalidad de los personajes | No tiene | No tiene | [`alma`](../lib/alma.vamp) |

Los avisos entre objetos (`UnityEvent`, las señales de Godot) no necesitan una biblioteca: una función devuelve lo que pasó, muchas veces un `enum`, y quien la llamó decide con `match`.

## Faltan

En el orden en que conviene hacerlas.

| Para | En Unity | En Godot |
|---|---|---|
| Tipografías propias | `Font`, `TextMesh` | `Font`, `TextServer`, `RichTextLabel` |
| Música en OGG, y sonido según el lugar | `AudioSource`, `AudioListener` | `AudioStreamOggVorbis`, `AudioStreamPlayer2D` |
| Cuerpos que giran, uniones y formas libres | `HingeJoint2D`, `PolygonCollider2D` | `Joint2D`, `CollisionPolygon2D` |
| Partidas en línea | `Networking` | `MultiplayerAPI`, `ENetConnection` |
| Luces y sombras en 2D | `Light2D` | `PointLight2D`, `LightOccluder2D` |
| Efectos sobre la imagen | `Shader`, `Material` | `Shader`, `ShaderMaterial` |
| Caminos sin casillas | `NavMesh` | `NavigationServer2D` |
| Pantallas táctiles | `Touch` | `InputEventScreenTouch` |
| Escribir en un campo de texto | `InputField` | `LineEdit`, `TextEdit` |
| Capturas de pantalla | `ScreenCapture` | `Viewport` |
| Video | `VideoPlayer` | `VideoStreamPlayer` |

## Para `noir`

Escenas y objetos (`GameObject`, `Transform`, `Node`), componentes, recursos, editor, y todo lo que es 3D: mallas, luces, terrenos, física, esqueletos y realidad virtual.
