# De Unity y Godot a Vampire

Qué traen los dos motores más usados, y cómo se hace lo mismo en Vampire con código. Las cantidades salen de sus fuentes oficiales: [Unity](https://github.com/Unity-Technologies/UnityCsReference), con 2.685 tipos y 6.001 funciones públicas, y [Godot](https://github.com/godotengine/godot/tree/master/doc/classes), con 1.106 clases y 10.987 funciones.

El [catálogo](catalogo.md) tiene la lista completa, clase por clase.

Una buena parte existe para el editor o para conectar piezas: eso le toca a **`noir`, el motor de Vampire**, que vendrá después y usará estas bibliotecas.

## Listo

| Para | En Unity | En Godot | En Vampire |
|---|---|---|---|
| Matemática | `Mathf` | `@GlobalScope` | [`math`](../lib/math.vamp) |
| Posiciones, figuras y curvas | `Vector2`, `Vector3`, `Rect`, `Bounds`, `Plane`, `Ray` | `Vector2`, `Vector3`, `Rect2`, `AABB`, `Plane`, `Curve2D`, `Geometry2D` | [`geometry`](../lib/geometry.vamp) |
| Giros en 3D | `Matrix4x4`, `Quaternion` | `Transform3D`, `Basis`, `Projection` | [`geometry`](../lib/geometry.vamp) |
| Azar | `Random` | `RandomNumberGenerator` | [`random`](../lib/random.vamp) |
| Ventana, dibujo y pantalla táctil | `Screen`, `Graphics`, `GL`, `Cursor`, `Touch`, `RenderTexture` | `Window`, `CanvasItem`, `DisplayServer`, `SubViewport` | [`window`](../lib/window.vamp) |
| Imágenes y capturas | `Texture2D`, `Sprite`, `ScreenCapture` | `Texture2D`, `Image`, `Sprite2D` | [`image`](../lib/image.vamp) |
| Tipografías | `Font`, `TextMesh` | `Font`, `Label` | [`font`](../lib/font.vamp) |
| Luces y sombras en 2D | `Light2D` | `PointLight2D`, `LightOccluder2D`, `CanvasModulate` | [`lighting2d`](../lib/lighting2d.vamp) |
| Objetos dentro de otros | `GameObject`, `Transform` | `Node`, `SceneTree`, `Node2D` | [`scene`](../lib/scene.vamp) |
| Momentos clave y esqueletos | `AnimationClip`, `Animator`, `AvatarIKGoal` | `AnimationPlayer`, `Skeleton2D`, `SkeletonModification2D` | [`animation`](../lib/animation.vamp) |
| Animación por cuadros | `Animation`, `SpriteRenderer` | `AnimatedSprite2D`, `SpriteFrames` | [`sprite`](../lib/sprite.vamp) |
| Transiciones y curvas | `AnimationCurve`; el resto, aparte | `Tween`, `Curve` | [`tween`](../lib/tween.vamp) |
| Estados del personaje | `Animator`, `StateMachineBehaviour` | `AnimationTree`, `AnimationNodeStateMachine` | [`state_machine`](../lib/state_machine.vamp) |
| Sonido, canales y efectos | `AudioSource`, `AudioClip`, `AudioListener`, `AudioReverbFilter` | `AudioStreamPlayer2D`, `AudioStreamOggVorbis`, `AudioServer`, `AudioEffect` | [`audio`](../lib/audio.vamp) |
| Teclado, ratón, mandos y acciones | `Input` | `Input`, `InputMap` | [`input`](../lib/input.vamp) |
| Cámara, temblor y fondos lejanos | `Camera`; el resto, aparte | `Camera2D`, `Parallax2D` | [`camera`](../lib/camera.vamp) |
| Física en 2D | `Rigidbody2D`, `Collider2D`, `Physics2D` | `RigidBody2D`, `Area2D`, `RayCast2D` | [`physics2d`](../lib/physics2d.vamp) |
| Uniones | `HingeJoint2D`, `SpringJoint2D`, `SliderJoint2D` | `PinJoint2D`, `DampedSpringJoint2D`, `GrooveJoint2D` | `physics2d.Link` |
| Personajes que caminan y suben | `CharacterController` | `CharacterBody2D` | `World.move_and_slide` |
| Mapas de casillas y caminos | `Grid` | `AStarGrid2D`, `AStar2D` | [`grid`](../lib/grid.vamp) |
| Caminos sin casillas | `NavMesh`, `OffMeshLink` | `NavigationServer2D`, `NavigationLink2D` | [`navigation`](../lib/navigation.vamp) |
| Mapas hechos en un editor | `Tilemap` | `TileMapLayer`, `TileSet` | [`tilemap`](../lib/tilemap.vamp), que lee los de Tiled |
| Partículas | `ParticleSystem` | `GPUParticles2D`, `CPUParticles2D` | [`particles`](../lib/particles.vamp) |
| Dibujar en 3D | `Camera`, `Light`, `MeshRenderer`, `Material` | `Camera3D`, `Light3D`, `MeshInstance3D`, `StandardMaterial3D` | [`render3d`](../lib/render3d.vamp) |
| Figuras y terrenos | `Mesh`, `Terrain`, `CombineInstance` | `ArrayMesh`, `BoxMesh`, `SurfaceTool` | [`mesh`](../lib/mesh.vamp) |
| Personajes en 3D | `SkinnedMeshRenderer`, `Animator` | `Skeleton3D`, `AnimationPlayer` | [`model3d`](../lib/model3d.vamp), que lee glTF |
| Física en 3D | `Rigidbody`, `CharacterController`, `WheelCollider` | `RigidBody3D`, `CharacterBody3D`, `VehicleBody3D` | [`physics3d`](../lib/physics3d.vamp) |
| Efectos sobre la imagen | `Shader`, `Graphics.Blit` | `Shader`, `ShaderMaterial` | [`shader`](../lib/shader.vamp) |
| Menús | `Button`, `Slider`, `TextField`, `ScrollView` | `Control`, `Button`, `LineEdit`, `TabBar`, `ScrollContainer` | [`ui`](../lib/ui.vamp) |
| Esperas y repeticiones | `Invoke`, `Coroutine`, `Time` | `Timer`, `SceneTree.create_timer` | [`timer`](../lib/timer.vamp) |
| Ruido para mundos | `Mathf.PerlinNoise` | `FastNoiseLite` | [`noise`](../lib/noise.vamp) |
| Colores | `Color`, `Gradient` | `Color`, `Gradient` | [`color`](../lib/color.vamp) |
| Guardar partidas | `PlayerPrefs`, `JsonUtility` | `ConfigFile`, `FileAccess` | [`savegame`](../lib/savegame.vamp) |
| Idiomas | `SystemLanguage`; el resto, aparte | `Translation`, `TranslationServer` | [`localization`](../lib/localization.vamp) |
| Varias cosas a la vez | `Awaitable`, `IJob` | `Thread`, `WorkerThreadPool` | [`parallel`](../lib/parallel.vamp) |
| Video y cámara web | `VideoPlayer`, `WebCamTexture` | `VideoStreamPlayer`, `CameraFeed` | [`video`](../lib/video.vamp) |
| Texto con formato | `TextMesh` | `RichTextLabel`, `CodeEdit` | [`richtext`](../lib/richtext.vamp) y [`text_editor`](../lib/text_editor.vamp) |
| Música que cambia con el juego | `AudioMixerSnapshot` | `AudioStreamInteractive` | [`music`](../lib/music.vamp) |
| Terrenos | `Terrain` | `HeightMapShape3D` | [`terrain`](../lib/terrain.vamp) |
| Telas y cuerdas | `Cloth` | `SoftBody3D` | [`softbody`](../lib/softbody.vamp) |
| Partículas en 3D | `ParticleSystem` | `GPUParticles3D` | [`particles3d`](../lib/particles3d.vamp) |
| Tallar cuerpos | No tiene | `CSGShape3D` | [`csg`](../lib/csg.vamp) |
| Luz calculada de antemano | `Lightmapping` | `LightmapGI` | [`light_baker`](../lib/light_baker.vamp) |
| Partidas en línea | `Networking` | `ENetConnection`, `StreamPeerTCP`, `PacketPeerUDP` | [`network`](../lib/network.vamp), [`replication`](../lib/replication.vamp) y [`websocket`](../lib/websocket.vamp) |
| Internet | `UnityWebRequest` | `HTTPRequest`, `HTTPClient` | [`http`](../lib/http.vamp) |
| Moverse, percibir y decidir | `NavMeshAgent`; el resto, aparte | `NavigationAgent2D` | [`behavior`](../lib/behavior.vamp) |
| Personalidad de los personajes | No tiene | No tiene | [`npc`](../lib/npc.vamp) |

Los avisos entre objetos (`UnityEvent`, las señales de Godot) no necesitan una biblioteca: una función devuelve lo que pasó, muchas veces un `enum`, y quien la llamó decide con `match`.

## Faltan

| Para | En Unity | En Godot | Por qué falta |
|---|---|---|---|
| Realidad virtual | `XR` | `XRServer` | Hace falta un visor para probarla |
| Luz que rebota en vivo | `DynamicGI` | `VoxelGI` | Pide tarjetas más nuevas que las que usa `render3d` |
| Cálculos en la tarjeta de video | `ComputeShader` | `RenderingDevice` | Lo mismo |
| Letras que se unen, como en árabe | `TextCore` | `TextServer` | Necesita reglas para cada escritura |
| Conexiones WebRTC | No tiene | `WebRTCPeerConnection` | Está `websocket`, y `port_mapping` para partidas directas |

## Para `noir`

El editor, los componentes, los recursos y la conexión entre todas las piezas. `noir` será modular: [aquí](plan.md#9-noir-el-motor) está cómo.
