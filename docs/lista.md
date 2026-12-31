# Lista completa: qué necesita un motor de videojuegos

Todo lo que hace falta para competir con Unity y Godot, numerado, para ir agregándolo a Vampire. Son **629 clases y funciones** en 30 temas.

| | Cuántas |
|---|---|
| ✅ Listas | 483 |
| 🟡 A medias: funcionan, pero les falta algo | 21 |
| ⬜ Faltan | 125 |

Las que faltan llevan un número según cuánto importan:

| | Cuántas | |
|---|---|---|
| ⬜ 1 | 47 | Casi todos los juegos las usan |
| ⬜ 2 | 57 | Importantes para algunos tipos de juego |
| ⬜ 3 | 21 | Al final: se usan poco, o piden equipos y contratos especiales |

## De dónde sale

- Las clases y funciones públicas de [Unity](https://github.com/Unity-Technologies/UnityCsReference) y de [Godot](https://github.com/godotengine/godot/tree/master/doc/classes), que ya están repartidas en el [catálogo](catalogo.md). Aquí se juntan por lo que hacen: `Physics.Raycast` y `RayCast3D` son una sola línea.
- Lo que Unity ofrece en paquetes aparte, como cámaras, líneas de tiempo e input, y algunas ideas de Unreal.
- Lo que ninguno trae y todos terminan escribiendo: inventarios, misiones, habilidades. Está en [Piezas de juego](#24-piezas-de-juego).

Qué es importante es una opinión, así que el orden se puede cambiar. Lo marcado ✅ se comprobó buscando cada nombre en el código; eso no significa que tenga todas las opciones de los otros motores. No está el editor visual, que le toca a `noir`.

## En qué orden conviene hacerlas

1. **El lenguaje.** Va primero porque hace más corto y claro todo lo que se escriba después.
2. **Objetos y escenas**: avisos, moldes, pausa y carga. Casi todo lo demás se apoya ahí.
3. **2D completo**: dibujo, cámara, luz, casillas y física.
4. **Piezas de juego, menús y controles.**
5. **3D completo**: materiales, sombras, animación, terreno y caminos.
6. **Sonido, partidas en línea y guardado.**
7. **Lo que ayuda a revisar**: medir, ver choques y cambiar valores en vivo.
8. **Las de importancia 2**, y al final las 3.
9. **Instalar y exportar**, para que otros puedan usarlo y publicar juegos.

## Temas

| | Tema | ✅ | 🟡 | ⬜ |
|---|---|---|---|---|
| 1 | [El lenguaje](#1-el-lenguaje) | 45 | 0 | 1 |
| 2 | [Herramientas del lenguaje](#2-herramientas-del-lenguaje) | 0 | 1 | 16 |
| 3 | [Matemática y geometría](#3-matemática-y-geometría) | 33 | 0 | 0 |
| 4 | [Ventana y sistema](#4-ventana-y-sistema) | 27 | 0 | 0 |
| 5 | [Dibujo en 2D](#5-dibujo-en-2d) | 32 | 0 | 0 |
| 6 | [Cámara en 2D](#6-cámara-en-2d) | 11 | 0 | 0 |
| 7 | [Luz en 2D](#7-luz-en-2d) | 7 | 0 | 1 |
| 8 | [Mapas de casillas](#8-mapas-de-casillas) | 12 | 0 | 0 |
| 9 | [Dibujo en 3D](#9-dibujo-en-3d) | 57 | 1 | 7 |
| 10 | [Cámaras en 3D](#10-cámaras-en-3d) | 8 | 0 | 0 |
| 11 | [Mallas y modelos](#11-mallas-y-modelos) | 17 | 2 | 3 |
| 12 | [Terreno y naturaleza](#12-terreno-y-naturaleza) | 6 | 2 | 7 |
| 13 | [Animación](#13-animación) | 7 | 7 | 11 |
| 14 | [Partículas y efectos](#14-partículas-y-efectos) | 4 | 3 | 10 |
| 15 | [Shaders](#15-shaders) | 4 | 0 | 5 |
| 16 | [Física en 2D](#16-física-en-2d) | 27 | 0 | 0 |
| 17 | [Física en 3D](#17-física-en-3d) | 26 | 1 | 1 |
| 18 | [Controles](#18-controles) | 18 | 0 | 1 |
| 19 | [Sonido](#19-sonido) | 11 | 2 | 14 |
| 20 | [Menús e interfaz](#20-menús-e-interfaz) | 36 | 0 | 0 |
| 21 | [Objetos y escenas](#21-objetos-y-escenas) | 14 | 0 | 2 |
| 22 | [Personajes e inteligencia](#22-personajes-e-inteligencia) | 17 | 0 | 1 |
| 23 | [Caminos](#23-caminos) | 11 | 0 | 0 |
| 24 | [Piezas de juego](#24-piezas-de-juego) | 30 | 0 | 0 |
| 25 | [Mundos hechos por código](#25-mundos-hechos-por-código) | 5 | 0 | 2 |
| 26 | [Partidas en línea](#26-partidas-en-línea) | 7 | 1 | 16 |
| 27 | [Guardar y datos](#27-guardar-y-datos) | 7 | 1 | 8 |
| 28 | [Video y pantalla](#28-video-y-pantalla) | 2 | 0 | 5 |
| 29 | [Rendimiento y revisión](#29-rendimiento-y-revisión) | 2 | 0 | 8 |
| 30 | [Para vender el juego](#30-para-vender-el-juego) | 0 | 0 | 6 |

## 1. El lenguaje

Lo que se escribe sin importar nada.

| | Nombre | Qué hace | Estado |
|---|---|---|---|
| 1.1 | `Tuples` | Devolver y recibir varios valores juntos: `let (x, y) = f()` | ✅ |
| 1.2 | `DefaultParameters` | Parámetros con valor por defecto: `fn f(a: int = 3)` | ✅ |
| 1.3 | `NamedArguments` | Llamar con nombres: `f(ancho: 3)` | ✅ |
| 1.4 | `Interfaces` | Exigir que un tipo tenga ciertas funciones, y listas que mezclan tipos distintos | ✅ |
| 1.5 | `EnumMethods` | Funciones dentro de un `enum` | ✅ |
| 1.6 | `StaticFunctions` | Funciones de un `struct` que no usan `self`: `Color.red()` | ✅ |
| 1.7 | `IfExpression` | `let a = if x { 1 } else { 2 }` | ✅ |
| 1.8 | `MatchExpression` | `match` que entrega un valor | ✅ |
| 1.9 | `MatchPatterns` | Varios casos juntos, rangos y condiciones: `1, 3:`, `1..5:`, `3 if x:` | ✅ |
| 1.10 | `MultilineText` | Textos de varias líneas, para diálogos y shaders | ✅ |
| 1.11 | `BitOperations` | `&`, `\|`, `^`, `<<`, `>>`, para máscaras y capas | ✅ |
| 1.12 | `HexAndBinary` | Números como `0xFF` y `0b101` | ✅ |
| 1.13 | `ForWithIndex` | `for i, x in lista` | ✅ |
| 1.14 | `ForStep` | Recorrer de a dos, y hacia atrás | ✅ |
| 1.15 | `Coroutines` | Funciones que se pausan y siguen en otro cuadro: escenas, esperas, tutoriales | ✅ |
| 1.16 | `RecursiveTypes` | Un tipo que se contiene a sí mismo: listas enlazadas y árboles | ✅ |
| 1.17 | `OptionalChaining` | `a?.b`, seguir solo si existe | ✅ |
| 1.18 | `CustomIndexing` | Usar `[ ]` en tipos propios | ✅ |
| 1.19 | `Destructuring` | Sacar los campos de un `struct` de una vez | ✅ |
| 1.20 | `CustomErrors` | Errores con tipo propio, no solo un mensaje | ✅ |
| 1.21 | `MethodReferences` | Guardar `objeto.funcion` como valor | ✅ |
| 1.22 | `Defer` | Dejar algo para cuando termine la función | ✅ |
| 1.23 | `LabeledBreak` | Salir de dos ciclos a la vez | ✅ |
| 1.24 | `TypeAliases` | Ponerle otro nombre a un tipo | ✅ |
| 1.25 | `ImportAlias` | `import math as m` | ✅ |
| 1.26 | `StructConstants` | Valores fijos dentro de un `struct` | ✅ |
| 1.27 | `PrivateFields` | Campos que solo usa su propio `struct` | ✅ |
| 1.28 | `FixedArrays` | Listas de tamaño fijo, sin pedir memoria | ✅ |
| 1.29 | `Float32` | Números chicos, para listas enormes y la tarjeta de video | ✅ |
| 1.30 | `Bytes` | Datos binarios que ocupan un byte y no ocho | ✅ |
| 1.31 | `StructOfArrays` | Listas que guardan cada campo por separado: recorrer miles de objetos mucho más rápido | ✅ |
| 1.32 | `Simd` | Cuatro cuentas a la vez | ⬜ 3 |
| 1.33 | `Generators` | Listas que se calculan a medida que se piden | ✅ |
| 1.34 | `CompileTime` | Calcular tablas al compilar | ✅ |
| 1.35 | `NamespacesInFile` | `module`: agrupar código dentro de un archivo | ✅ |
| 1.36 | `ConditionalCompilation` | Código distinto según el sistema, o solo al probar | ✅ |
| 1.37 | `CallbacksToC` | Pasarle a C una función de Vampire | ✅ |
| 1.38 | `GenericTypes` | Funciones y tipos para varios tipos | ✅ |
| 1.39 | `OperatorOverloading` | `+`, `-`, `*`, `/` en tipos propios | ✅ |
| 1.40 | `Closures` | Funciones guardadas como valor | ✅ |
| 1.41 | `PatternMatching` | `match` que obliga a revisar todos los casos de un `enum` | ✅ |
| 1.42 | `OptionalValues` | `T?`, sin valores nulos escondidos | ✅ |
| 1.43 | `ErrorValues` | `T or Error` y `try` | ✅ |
| 1.44 | `Tests` | Bloques `test` dentro del mismo archivo | ✅ |
| 1.45 | `Permissions` | Permisos a la vista en cada archivo | ✅ |
| 1.46 | `HotReload` | `vampire live`: cambiar código con el juego abierto | ✅ |

## 2. Herramientas del lenguaje

Lo que rodea al código. Unity y Godot lo dan hecho.

| | Nombre | Qué hace | Estado |
|---|---|---|---|
| 2.1 | `Installer` | Instalar en Windows, macOS y Linux sin pedir `gcc` ni SDL | ⬜ 1 |
| 2.2 | `ExportGame` | Crear la carpeta o el instalador del juego, con ícono y archivos | ⬜ 1 |
| 2.3 | `CodeFormatter` | Ordenar el código solo | ⬜ 1 |
| 2.4 | `Completion` | Sugerir nombres y mostrar tipos en el editor de código | ⬜ 1 |
| 2.5 | `Debugger` | Detener el programa, ver variables y avanzar de a una línea | ⬜ 1 |
| 2.6 | `Profiler` | Qué parte del juego es lenta, por función y por cuadro | ⬜ 1 |
| 2.7 | `PackageManager` | Usar bibliotecas de otras personas | ⬜ 2 |
| 2.8 | `ExportWeb` | Que el juego corra en un navegador | ⬜ 1 |
| 2.9 | `ExportAndroid` | Crear una app para Android | ⬜ 1 |
| 2.10 | `ExportIos` | Crear una app para iPhone; pide una Mac | ⬜ 2 |
| 2.11 | `ExportConsoles` | PlayStation, Xbox y Nintendo; piden contrato con cada empresa | ⬜ 3 |
| 2.12 | `CrossCompile` | Crear la versión de Windows desde Linux, y al revés | ⬜ 2 |
| 2.13 | `MemoryReport` | Cuánta memoria usa cada cosa, y qué no se suelta | ⬜ 2 |
| 2.14 | `DocGenerator` | Páginas con la documentación de cada biblioteca | ⬜ 2 |
| 2.15 | `CrashReports` | Guardar qué pasó cuando el juego se cierra solo | ⬜ 2 |
| 2.16 | `AssetEmbedding` | Meter dibujos y sonidos dentro del ejecutable | ⬜ 2 |
| 2.17 | `CodeEditorExtension` | Colores, errores y botones en VS Code | 🟡 Falta: publicarla, y sugerencias al escribir |

## 3. Matemática y geometría

| | Nombre | Qué hace | Estado |
|---|---|---|---|
| 3.1 | `Mathf` | Trigonometría, redondeo, mezclas y límites | ✅ [`math`](../lib/math.vamp) |
| 3.2 | `SmoothDamp` | Acercarse suave a un valor, como hacen las cámaras | ✅ [`math`](../lib/math.vamp) |
| 3.3 | `Vector2` | Puntos y direcciones en 2D | ✅ [`geometry`](../lib/geometry.vamp) |
| 3.4 | `Vector3` | Puntos y direcciones en 3D | ✅ [`geometry`](../lib/geometry.vamp) |
| 3.5 | `Vector4` | Cuatro números, para shaders | ✅ [`geometry`](../lib/geometry.vamp) |
| 3.6 | `Vector2Int` | Puntos enteros, para mapas | ✅ [`grid`](../lib/grid.vamp) |
| 3.7 | `Quaternion` | Giros en 3D | ✅ [`geometry`](../lib/geometry.vamp) |
| 3.8 | `Matrix4x4` | Matrices | ✅ [`geometry`](../lib/geometry.vamp) |
| 3.9 | `Transform2D` | Lugar, giro y tamaño en 2D | ✅ [`geometry`](../lib/geometry.vamp) |
| 3.10 | `Transform3D` | Lugar, giro y tamaño en 3D | ✅ [`geometry`](../lib/geometry.vamp) |
| 3.11 | `Rect` | Rectángulos | ✅ [`geometry`](../lib/geometry.vamp) |
| 3.12 | `Bounds` | Cajas en 3D | ✅ [`geometry`](../lib/geometry.vamp) |
| 3.13 | `OrientedBox` | Cajas giradas, y si se tocan | ✅ [`spatial`](../lib/spatial.vamp) |
| 3.14 | `BoundingSphere` | Esferas que envuelven algo | ✅ [`spatial`](../lib/spatial.vamp) |
| 3.15 | `Plane` | Planos | ✅ [`geometry`](../lib/geometry.vamp) |
| 3.16 | `Ray` | Rayos contra planos, esferas, cajas y triángulos | ✅ [`geometry`](../lib/geometry.vamp) |
| 3.17 | `Frustum` | Lo que ve una cámara, y qué queda afuera | ✅ [`spatial`](../lib/spatial.vamp) |
| 3.18 | `Polygon` | Área, triángulos, recortes y envoltura | ✅ [`geometry`](../lib/geometry.vamp) |
| 3.19 | `PolygonBoolean` | Unir, restar y engordar polígonos en 2D | ✅ [`polygon`](../lib/polygon.vamp) |
| 3.20 | `Curve2D` | Caminos curvos en 2D | ✅ [`geometry`](../lib/geometry.vamp) |
| 3.21 | `Curve3D` | Caminos curvos en 3D, con inclinación: rieles, rutas y cables | ✅ [`curves`](../lib/curves.vamp) |
| 3.22 | `BezierCurve` | Curvas de Bézier con manijas | ✅ [`curves`](../lib/curves.vamp) |
| 3.23 | `Voronoi` | Dividir un espacio en celdas: romper vidrios, mapas | ✅ [`polygon`](../lib/polygon.vamp) |
| 3.24 | `Delaunay` | Unir puntos en triángulos parejos | ✅ [`polygon`](../lib/polygon.vamp) |
| 3.25 | `Quadtree` | Encontrar rápido lo que está cerca en 2D | ✅ [`spatial`](../lib/spatial.vamp) |
| 3.26 | `Octree` | Lo mismo en 3D | ✅ [`spatial`](../lib/spatial.vamp) |
| 3.27 | `SpatialHash` | Miles de objetos que se buscan entre sí | ✅ [`spatial`](../lib/spatial.vamp) |
| 3.28 | `RandomNumberGenerator` | Azar que se puede repetir | ✅ [`random`](../lib/random.vamp) |
| 3.29 | `RandomShapes` | Puntos al azar en círculos, esferas y triángulos | ✅ [`random`](../lib/random.vamp) |
| 3.30 | `PoissonDisk` | Puntos al azar que no quedan amontonados | ✅ [`random`](../lib/random.vamp) |
| 3.31 | `Noise` | Ruido para mundos | ✅ [`noise`](../lib/noise.vamp) |
| 3.32 | `CellularNoise` | Ruido de celdas y piedras, y ruido en 3D | ✅ [`noise`](../lib/noise.vamp) |
| 3.33 | `Statistics` | Promedio, mediana y desviación | ✅ [`statistics`](../lib/statistics.vamp) |

## 4. Ventana y sistema

| | Nombre | Qué hace | Estado |
|---|---|---|---|
| 4.1 | `Window` | Abrir, título, tamaño, posición y pantalla completa | ✅ [`window`](../lib/window.vamp) |
| 4.2 | `MultipleWindows` | Varias ventanas a la vez | ✅ [`desktop`](../lib/desktop.vamp) |
| 4.3 | `WindowIcon` | El ícono de la ventana | ✅ [`desktop`](../lib/desktop.vamp) |
| 4.4 | `VSync` | Esperar a la pantalla, o no | ✅ [`window`](../lib/window.vamp) |
| 4.5 | `FrameRateLimit` | Un máximo de cuadros por segundo | ✅ [`window`](../lib/window.vamp) |
| 4.6 | `DisplayList` | Qué pantallas hay, sus tamaños y frecuencias | ✅ [`desktop`](../lib/desktop.vamp) |
| 4.7 | `ResolutionScaling` | Que el juego se vea bien en cualquier tamaño: con franjas, estirado o por puntos enteros | ✅ [`window`](../lib/window.vamp) |
| 4.8 | `SafeArea` | Evitar los bordes redondos y la cámara de un teléfono | ✅ [`desktop`](../lib/desktop.vamp) |
| 4.9 | `HighDpi` | Pantallas de muchos puntos | ✅ [`desktop`](../lib/desktop.vamp) |
| 4.10 | `Cursor` | Forma del cursor | ✅ [`window`](../lib/window.vamp) |
| 4.11 | `CustomCursor` | Un dibujo propio como cursor | ✅ [`desktop`](../lib/desktop.vamp) |
| 4.12 | `Clipboard` | Copiar y pegar texto | ✅ [`window`](../lib/window.vamp) |
| 4.13 | `ClipboardImage` | Copiar y pegar imágenes | ✅ [`desktop`](../lib/desktop.vamp) |
| 4.14 | `FileDialog` | Elegir archivos con la ventana del sistema | ✅ [`window`](../lib/window.vamp) |
| 4.15 | `MessageBox` | Avisos del sistema | ✅ [`desktop`](../lib/desktop.vamp) |
| 4.16 | `DropFiles` | Soltar archivos sobre la ventana | ✅ [`window`](../lib/window.vamp) |
| 4.17 | `OpenUrl` | Abrir una página | ✅ [`window`](../lib/window.vamp) |
| 4.18 | `SystemInfo` | Tarjeta de video, memoria, sistema y núcleos | ✅ [`desktop`](../lib/desktop.vamp) |
| 4.19 | `Battery` | Cuánta batería queda | ✅ [`desktop`](../lib/desktop.vamp) |
| 4.20 | `PreventSleep` | Que la pantalla no se apague | ✅ [`desktop`](../lib/desktop.vamp) |
| 4.21 | `SystemTheme` | Si el equipo usa modo oscuro | ✅ [`desktop`](../lib/desktop.vamp) |
| 4.22 | `SystemTray` | Un ícono junto al reloj | ✅ [`desktop`](../lib/desktop.vamp) |
| 4.23 | `Notifications` | Avisos aunque el juego esté cerrado | ✅ [`desktop`](../lib/desktop.vamp) |
| 4.24 | `CommandLine` | Las opciones con que se abrió | ✅ [`arguments`](../lib/arguments.vamp) |
| 4.25 | `EnvironmentVariables` | Las variables del sistema | ✅ [`desktop`](../lib/desktop.vamp) |
| 4.26 | `SingleInstance` | Que no se abra dos veces | ✅ [`desktop`](../lib/desktop.vamp) |
| 4.27 | `Locale` | El idioma y país del equipo | ✅ [`localization`](../lib/localization.vamp) |

## 5. Dibujo en 2D

| | Nombre | Qué hace | Estado |
|---|---|---|---|
| 5.1 | `Shapes` | Líneas, círculos, polígonos, arcos y anillos | ✅ [`window`](../lib/window.vamp) |
| 5.2 | `RoundedRect` | Rectángulos con esquinas redondas | ✅ [`drawing`](../lib/drawing.vamp) |
| 5.3 | `DashedLine` | Líneas de puntos y rayas | ✅ [`drawing`](../lib/drawing.vamp) |
| 5.4 | `AntialiasedShapes` | Figuras con bordes suaves | ✅ [`window`](../lib/window.vamp) |
| 5.5 | `Polyline` | Líneas con grosor | ✅ [`window`](../lib/window.vamp) |
| 5.6 | `Gradient` | Degradados | ✅ [`drawing`](../lib/drawing.vamp) |
| 5.7 | `Mesh2D` | Triángulos con dibujo y color | ✅ [`window`](../lib/window.vamp) |
| 5.8 | `Texture2D` | Imágenes en PNG, JPG, BMP, TGA y GIF | ✅ [`image`](../lib/image.vamp) |
| 5.9 | `WebpImages` | Leer WebP | ✅ [`image`](../lib/image.vamp) |
| 5.10 | `SvgImages` | Dibujos SVG que se agrandan sin perder calidad | ✅ [`svg`](../lib/svg.vamp) |
| 5.11 | `AnimatedImages` | GIF y PNG con movimiento | ✅ [`image`](../lib/image.vamp) |
| 5.12 | `ImageEditing` | Pintar, recortar, girar y difuminar | ✅ [`image`](../lib/image.vamp) |
| 5.13 | `ImageMasks` | Mezclar dos imágenes con una máscara | ✅ [`image`](../lib/image.vamp) |
| 5.14 | `SaveImages` | Guardar PNG | ✅ [`image`](../lib/image.vamp) |
| 5.15 | `Screenshot` | Capturas de pantalla | ✅ [`image`](../lib/image.vamp) |
| 5.16 | `Sprite` | Un dibujo con escala, giro y color | ✅ [`window`](../lib/window.vamp) |
| 5.17 | `SpriteSheet` | Láminas de cuadros iguales | ✅ [`sprite`](../lib/sprite.vamp) |
| 5.18 | `SpriteAtlas` | Juntar muchos dibujos en una imagen, solo | ✅ [`atlas`](../lib/atlas.vamp) |
| 5.19 | `AsepriteImport` | Leer archivos de Aseprite, con sus etiquetas y capas | ✅ [`atlas`](../lib/atlas.vamp) |
| 5.20 | `AnimatedSprite` | Animación por cuadros | ✅ [`sprite`](../lib/sprite.vamp) |
| 5.21 | `SpriteBatch` | Miles de dibujos de una sola vez | ✅ [`window`](../lib/window.vamp) |
| 5.22 | `NineSlice` | Paneles que se agrandan sin deformarse | ✅ [`window`](../lib/window.vamp) |
| 5.23 | `TiledSprite` | Un dibujo que se repite y se corre | ✅ [`drawing`](../lib/drawing.vamp) |
| 5.24 | `SpriteMask` | Mostrar solo una parte con cualquier forma | ✅ [`drawing`](../lib/drawing.vamp) |
| 5.25 | `SpriteOutline` | Borde alrededor de un dibujo | ✅ [`image`](../lib/image.vamp) |
| 5.26 | `PaletteSwap` | Cambiar los colores de un personaje | ✅ [`image`](../lib/image.vamp) |
| 5.27 | `RenderTexture` | Dibujar en una imagen | ✅ [`window`](../lib/window.vamp) |
| 5.28 | `BlendModes` | Sumar, multiplicar y reemplazar | ✅ [`window`](../lib/window.vamp) |
| 5.29 | `CanvasLayers` | Capas que se mueven distinto y se dibujan en orden | ✅ [`drawing`](../lib/drawing.vamp) |
| 5.30 | `Trail2D` | Estelas detrás de algo que se mueve | ✅ [`drawing`](../lib/drawing.vamp) |
| 5.31 | `Decals2D` | Manchas y marcas que quedan en el piso | ✅ [`drawing`](../lib/drawing.vamp) |
| 5.32 | `DrawStats` | Cuántos dibujos y triángulos se usaron | ✅ [`window`](../lib/window.vamp) |

## 6. Cámara en 2D

| | Nombre | Qué hace | Estado |
|---|---|---|---|
| 6.1 | `Camera2D` | Seguir, acercar y no salir del mapa | ✅ [`camera`](../lib/camera.vamp) |
| 6.2 | `CameraShake` | Temblor | ✅ [`camera`](../lib/camera.vamp) |
| 6.3 | `Parallax` | Fondos lejanos | ✅ [`camera`](../lib/camera.vamp) |
| 6.4 | `CameraRotation` | Girar la vista | ✅ [`camera`](../lib/camera.vamp) |
| 6.5 | `CameraDeadZone` | Una zona donde el personaje se mueve sin mover la cámara | ✅ [`camera`](../lib/camera.vamp) |
| 6.6 | `CameraLookAhead` | Mirar un poco hacia donde se camina | ✅ [`camera`](../lib/camera.vamp) |
| 6.7 | `CameraGroup` | Encuadrar a varios jugadores a la vez | ✅ [`camera`](../lib/camera.vamp) |
| 6.8 | `CameraRooms` | Pasar de una sala a otra | ✅ [`camera`](../lib/camera.vamp) |
| 6.9 | `CameraTransitions` | Pasar suave de una cámara a otra | ✅ [`camera`](../lib/camera.vamp) |
| 6.10 | `SplitScreen` | Pantalla dividida | ✅ [`camera`](../lib/camera.vamp) |
| 6.11 | `PixelPerfectCamera` | Puntos siempre enteros | ✅ [`camera`](../lib/camera.vamp) |

## 7. Luz en 2D

| | Nombre | Qué hace | Estado |
|---|---|---|---|
| 7.1 | `PointLight2D` | Luces redondas con sombra | ✅ [`lighting2d`](../lib/lighting2d.vamp) |
| 7.2 | `SpotLight2D` | Linternas | ✅ [`lighting2d`](../lib/lighting2d.vamp) |
| 7.3 | `AmbientLight2D` | La oscuridad general | ✅ [`lighting2d`](../lib/lighting2d.vamp) |
| 7.4 | `LightTextures2D` | Luces con la forma de un dibujo | ✅ [`lighting2d`](../lib/lighting2d.vamp) |
| 7.5 | `NormalMaps2D` | Dibujos con relieve que reaccionan a la luz | ⬜ 1 |
| 7.6 | `LightLayers` | Que una luz afecte solo a algunos | ✅ [`lighting2d`](../lib/lighting2d.vamp) |
| 7.7 | `SoftShadows2D` | Sombras con bordes suaves | ✅ [`lighting2d`](../lib/lighting2d.vamp) |
| 7.8 | `GlobalSunlight2D` | Sol con sombras largas según la hora | ✅ [`lighting2d`](../lib/lighting2d.vamp) |

## 8. Mapas de casillas

| | Nombre | Qué hace | Estado |
|---|---|---|---|
| 8.1 | `Tilemap` | Mapas hechos con Tiled | ✅ [`tilemap`](../lib/tilemap.vamp) |
| 8.2 | `TilemapEditing` | Poner y quitar casillas durante el juego | ✅ [`tilemap`](../lib/tilemap.vamp) |
| 8.3 | `HexagonalGrid` | Mapas de hexágonos | ✅ [`hexgrid`](../lib/hexgrid.vamp) |
| 8.4 | `IsometricGrid` | Mapas en diagonal | ✅ [`grid`](../lib/grid.vamp) |
| 8.5 | `AutoTile` | Que los bordes se elijan solos | ✅ [`autotile`](../lib/autotile.vamp) |
| 8.6 | `AnimatedTiles` | Casillas que se mueven: agua, antorchas | ✅ [`tilemap`](../lib/tilemap.vamp) |
| 8.7 | `TileCollision` | Casillas que chocan, con cualquier forma | ✅ [`tilemap`](../lib/tilemap.vamp) |
| 8.8 | `TileProperties` | Datos en cada casilla | ✅ [`tilemap`](../lib/tilemap.vamp) |
| 8.9 | `TileChunks` | Mapas enormes que se cargan por partes | ✅ [`streaming`](../lib/streaming.vamp) |
| 8.10 | `LdtkImport` | Leer mapas de LDtk | ✅ [`tilemap`](../lib/tilemap.vamp) |
| 8.11 | `FogOfWar` | Esconder lo que no se ha visto | ✅ [`grid`](../lib/grid.vamp) |
| 8.12 | `FieldOfView` | Qué casillas se ven desde una | ✅ [`grid`](../lib/grid.vamp) |

## 9. Dibujo en 3D

| | Nombre | Qué hace | Estado |
|---|---|---|---|
| 9.1 | `Camera3D` | Perspectiva y sin perspectiva | ✅ [`render3d`](../lib/render3d.vamp) |
| 9.2 | `MeshRenderer` | Dibujar mallas con luz | ✅ [`render3d`](../lib/render3d.vamp) |
| 9.3 | `StandardMaterial` | Color, metal, aspereza y brillo propio | ✅ [`render3d`](../lib/render3d.vamp) |
| 9.4 | `NormalMap` | Relieve en los materiales | ✅ [`render3d`](../lib/render3d.vamp) |
| 9.5 | `RoughnessMap` | Mapas de metal y aspereza | ✅ [`render3d`](../lib/render3d.vamp) |
| 9.6 | `EmissionMap` | Mapas de lo que brilla | ✅ [`render3d`](../lib/render3d.vamp) |
| 9.7 | `AmbientOcclusionMap` | Mapas de rincones oscuros | ✅ [`render3d`](../lib/render3d.vamp) |
| 9.8 | `HeightMap` | Relieve profundo, como ladrillos | ✅ [`render3d`](../lib/render3d.vamp) |
| 9.9 | `ClearCoat` | Barniz, como la pintura de un auto | ✅ [`render3d`](../lib/render3d.vamp) |
| 9.10 | `Subsurface` | Piel, cera y hojas que dejan pasar la luz | ✅ [`render3d`](../lib/render3d.vamp) |
| 9.11 | `Sheen` | Terciopelo y telas | ✅ [`render3d`](../lib/render3d.vamp) |
| 9.12 | `Refraction` | Vidrio y agua que doblan lo que hay detrás | ✅ [`render3d`](../lib/render3d.vamp) |
| 9.13 | `ToonMaterial` | Estilo dibujo animado, con borde | ✅ [`render3d`](../lib/render3d.vamp) |
| 9.14 | `TriplanarMapping` | Texturas en terrenos sin que se estiren | ✅ [`render3d`](../lib/render3d.vamp) |
| 9.15 | `TextureFiltering` | Dibujos lejanos sin ruido | ⬜ 1 |
| 9.16 | `CustomMaterial` | Escribir el shader de un material | ✅ [`render3d`](../lib/render3d.vamp) |
| 9.17 | `Transparency` | Vidrio y humo | ✅ [`render3d`](../lib/render3d.vamp) |
| 9.18 | `DirectionalLight` | Sol con sombras | ✅ [`render3d`](../lib/render3d.vamp) |
| 9.19 | `CascadedShadows` | Sombras nítidas de cerca y de lejos | ✅ [`render3d`](../lib/render3d.vamp) |
| 9.20 | `PointLight` | Luces con alcance | ✅ [`render3d`](../lib/render3d.vamp) |
| 9.21 | `PointLightShadows` | Sombras de lámparas y linternas | ✅ [`render3d`](../lib/render3d.vamp) |
| 9.22 | `SpotLight` | Focos | ✅ [`render3d`](../lib/render3d.vamp) |
| 9.23 | `AreaLight` | Luces con tamaño | ✅ [`render3d`](../lib/render3d.vamp) |
| 9.24 | `ManyLights` | Más de ocho luces a la vez | ✅ [`render3d`](../lib/render3d.vamp) |
| 9.25 | `LightCookies` | Proyectar un dibujo con una luz | ✅ [`render3d`](../lib/render3d.vamp) |
| 9.26 | `LightLayers3D` | Que una luz afecte solo a algunos objetos | ✅ [`render3d`](../lib/render3d.vamp) |
| 9.27 | `Sky` | Cielo con degradado, sol o una foto | ✅ [`render3d`](../lib/render3d.vamp) |
| 9.28 | `DayNightCycle` | El sol, el cielo y la luz según la hora | ✅ [`sky`](../lib/sky.vamp) |
| 9.29 | `PhysicalSky` | Cielo real, con atmósfera y atardeceres | ✅ [`render3d`](../lib/render3d.vamp) |
| 9.30 | `Clouds` | Nubes que se mueven | ✅ [`render3d`](../lib/render3d.vamp) |
| 9.31 | `Stars` | Estrellas y luna | ✅ [`render3d`](../lib/render3d.vamp) |
| 9.32 | `Fog` | Niebla por distancia y altura | ✅ [`render3d`](../lib/render3d.vamp) |
| 9.33 | `VolumetricFog` | Rayos de luz en la niebla | ✅ [`post`](../lib/post.vamp) |
| 9.34 | `ReflectionProbe` | Reflejos del lugar | ✅ [`render3d`](../lib/render3d.vamp) |
| 9.35 | `ScreenSpaceReflections` | Reflejos en pisos mojados | ✅ [`post`](../lib/post.vamp) |
| 9.36 | `PlanarReflections` | Espejos y agua quieta perfectos | ✅ [`render3d`](../lib/render3d.vamp) |
| 9.37 | `WaterSurface` | Agua con olas, espuma y profundidad | ⬜ 1 |
| 9.38 | `AmbientOcclusion` | Oscurecer rincones en vivo | ✅ [`post`](../lib/post.vamp) |
| 9.39 | `GlobalIllumination` | Luz que rebota en vivo | ✅ [`render3d`](../lib/render3d.vamp) |
| 9.40 | `BakedLighting` | Luz calculada de antemano | 🟡 [`light_baker`](../lib/light_baker.vamp). Falta: guardarla en una imagen, y no solo en las esquinas |
| 9.41 | `LightProbes` | Luz de antemano para lo que se mueve | ✅ [`render3d`](../lib/render3d.vamp) |
| 9.42 | `HdrRendering` | Luces más fuertes que la pantalla | ✅ [`post`](../lib/post.vamp) |
| 9.43 | `Tonemapping` | Elegir cómo se ven los brillos | ✅ [`post`](../lib/post.vamp) |
| 9.44 | `AntiAliasing` | Bordes suaves | ✅ [`post`](../lib/post.vamp) |
| 9.45 | `Bloom` | Brillo alrededor de lo fuerte | ✅ [`shader`](../lib/shader.vamp) |
| 9.46 | `DepthOfField` | Desenfocar lo que está lejos | ✅ [`post`](../lib/post.vamp) |
| 9.47 | `MotionBlur` | Estela al moverse rápido | ✅ [`post`](../lib/post.vamp) |
| 9.48 | `ColorGrading` | Brillo, contraste y tono | ✅ [`post`](../lib/post.vamp) |
| 9.49 | `LensFlare` | Destellos | ✅ [`render3d`](../lib/render3d.vamp) |
| 9.50 | `Outline3D` | Borde alrededor de lo elegido | ✅ [`render3d`](../lib/render3d.vamp) |
| 9.51 | `Instancing` | Miles de copias | ✅ [`render3d`](../lib/render3d.vamp) |
| 9.52 | `LevelOfDetail` | Menos detalle de lejos | ✅ [`render3d`](../lib/render3d.vamp) |
| 9.53 | `FrustumCulling` | No dibujar lo que no se ve | ✅ [`render3d`](../lib/render3d.vamp) |
| 9.54 | `OcclusionCulling` | No dibujar lo tapado | ✅ [`render3d`](../lib/render3d.vamp) |
| 9.55 | `Billboard` | Dibujos que miran a la cámara | ✅ [`render3d`](../lib/render3d.vamp) |
| 9.56 | `Decal` | Manchas y agujeros sobre lo que haya | ✅ [`mesh`](../lib/mesh.vamp) |
| 9.57 | `Trail3D` | Estelas de espadas y naves | ✅ [`lines3d`](../lib/lines3d.vamp) |
| 9.58 | `Line3D` | Líneas en 3D, para apuntar y para revisar | ✅ [`lines3d`](../lib/lines3d.vamp) |
| 9.59 | `Text3D` | Letras con volumen | ⬜ 2 |
| 9.60 | `WorldSpaceUi` | Menús dentro del mundo | ⬜ 2 |
| 9.61 | `Portal` | Ver otro lugar a través de una puerta | ⬜ 3 |
| 9.62 | `MultipleCameras` | Varias vistas a la vez: espejos, mapas y seguridad | ✅ [`render3d`](../lib/render3d.vamp) |
| 9.63 | `VulkanBackend` | Usar la tarjeta moderna: Vulkan, Metal y DirectX 12 | ⬜ 3 |
| 9.64 | `RayTracing` | Luz calculada rayo por rayo | ⬜ 3 |
| 9.65 | `Upscaling` | Dibujar chico y agrandar con calidad: DLSS, FSR | ✅ [`post`](../lib/post.vamp) |

## 10. Cámaras en 3D

| | Nombre | Qué hace | Estado |
|---|---|---|---|
| 10.1 | `OrbitCamera` | Girar alrededor de algo | ✅ [`render3d`](../lib/render3d.vamp) |
| 10.2 | `FirstPersonCamera` | Mirar desde los ojos | ✅ [`render3d`](../lib/render3d.vamp) |
| 10.3 | `ThirdPersonCamera` | Seguir desde atrás sin meterse en los muros | ✅ [`first_person`](../lib/first_person.vamp) |
| 10.4 | `FollowCamera3D` | Seguir suave, con zona libre | ✅ [`camera3d`](../lib/camera3d.vamp) |
| 10.5 | `CameraShake3D` | Temblor en 3D | ✅ [`camera3d`](../lib/camera3d.vamp) |
| 10.6 | `CameraBlend` | Pasar de una cámara a otra | ✅ [`camera3d`](../lib/camera3d.vamp) |
| 10.7 | `CameraRail` | Cámara que corre por un riel | ✅ [`camera3d`](../lib/camera3d.vamp) |
| 10.8 | `PhysicalCamera` | Lente, apertura y foco como una cámara real | ✅ [`camera3d`](../lib/camera3d.vamp) |

## 11. Mallas y modelos

| | Nombre | Qué hace | Estado |
|---|---|---|---|
| 11.1 | `Mesh` | Puntos, normales, colores y triángulos | ✅ [`mesh`](../lib/mesh.vamp) |
| 11.2 | `PrimitiveMeshes` | Cajas, esferas, conos y rosquillas | ✅ [`mesh`](../lib/mesh.vamp) |
| 11.3 | `MeshExtrude` | Darle altura a un dibujo | ✅ [`mesh`](../lib/mesh.vamp) |
| 11.4 | `MeshLathe` | Girar un contorno | ✅ [`mesh`](../lib/mesh.vamp) |
| 11.5 | `MeshTube` | Tubos que siguen un camino | ✅ [`mesh`](../lib/mesh.vamp) |
| 11.6 | `MeshSweep` | Cualquier forma a lo largo de un camino: rutas y rieles | ✅ [`mesh_tools`](../lib/mesh_tools.vamp) |
| 11.7 | `MeshBoolean` | Unir, restar y partir | ✅ [`csg`](../lib/csg.vamp) |
| 11.8 | `MeshSimplify` | Menos triángulos | ✅ [`mesh_tools`](../lib/mesh_tools.vamp) |
| 11.9 | `MeshSubdivide` | Más triángulos, y superficies suaves | ✅ [`mesh_tools`](../lib/mesh_tools.vamp) |
| 11.10 | `MeshTangents` | Lo que necesita el relieve | ✅ [`mesh_tools`](../lib/mesh_tools.vamp) |
| 11.11 | `MeshUnwrap` | Repartir una malla en un dibujo, sola | ✅ [`mesh_tools`](../lib/mesh_tools.vamp) |
| 11.12 | `MeshBevel` | Redondear cantos | ✅ [`mesh_tools`](../lib/mesh_tools.vamp) |
| 11.13 | `SplitMaterials` | Varios materiales en una malla | ✅ [`mesh_tools`](../lib/mesh_tools.vamp) |
| 11.14 | `GltfImport` | Modelos glTF con animaciones | ✅ [`model3d`](../lib/model3d.vamp) |
| 11.15 | `GltfExport` | Guardar modelos glTF | ⬜ 2 |
| 11.16 | `FbxImport` | Modelos FBX | ⬜ 2 |
| 11.17 | `ObjImport` | Modelos OBJ | 🟡 [`mesh`](../lib/mesh.vamp). Falta: sus colores y texturas |
| 11.18 | `MorphTargets` | Caras y formas que cambian | ⬜ 1 |
| 11.19 | `VoxelMesh` | Mundos de cubos, como Minecraft | ✅ [`voxel`](../lib/voxel.vamp) |
| 11.20 | `MarchingCubes` | Terrenos con cuevas que se cavan | ✅ [`voxel`](../lib/voxel.vamp) |
| 11.21 | `Fracture` | Romper algo en pedazos | ✅ [`physics3d_kit`](../lib/physics3d_kit.vamp) |
| 11.22 | `RopeMesh` | Cuerdas y cables con grosor | 🟡 [`softbody`](../lib/softbody.vamp). Falta: hoy se unen `softbody` y `tube` |

## 12. Terreno y naturaleza

| | Nombre | Qué hace | Estado |
|---|---|---|---|
| 12.1 | `Terrain` | Esculpir, pintar y alisar | ✅ [`terrain`](../lib/terrain.vamp) |
| 12.2 | `TerrainTextures` | Dibujos mezclados sobre el terreno | ⬜ 1 |
| 12.3 | `TerrainHoles` | Huecos para cuevas y túneles | ⬜ 2 |
| 12.4 | `TerrainLod` | Terrenos enormes con detalle según la distancia | 🟡 [`terrain`](../lib/terrain.vamp). Falta: que se haga solo y sin costuras |
| 12.5 | `HydraulicErosion` | Ríos y valles tallados por el agua | 🟡 [`terrain`](../lib/terrain.vamp). Falta: hoy solo se desmorona |
| 12.6 | `Scatter` | Repartir árboles y piedras | ✅ [`terrain`](../lib/terrain.vamp) |
| 12.7 | `Grass` | Pasto con viento | ✅ [`render3d`](../lib/render3d.vamp) |
| 12.8 | `InteractiveGrass` | Pasto que se dobla al pisarlo | ⬜ 2 |
| 12.9 | `TreeGenerator` | Árboles hechos por código | ⬜ 2 |
| 12.10 | `Roads` | Caminos que se amoldan al terreno | ⬜ 2 |
| 12.11 | `Rivers` | Ríos con corriente | ⬜ 2 |
| 12.12 | `Ocean` | Mar con olas | ⬜ 2 |
| 12.13 | `Weather` | Lluvia, nieve, viento y truenos juntos | ✅ [`sky`](../lib/sky.vamp) |
| 12.14 | `Biomes` | Zonas distintas según altura y humedad | ✅ [`worldgen`](../lib/worldgen.vamp) |
| 12.15 | `InfiniteWorld` | Un mundo que se crea al avanzar | ✅ [`streaming`](../lib/streaming.vamp) |

## 13. Animación

| | Nombre | Qué hace | Estado |
|---|---|---|---|
| 13.1 | `AnimationClip` | Momentos clave y curvas | 🟡 [`animation`](../lib/animation.vamp). Falta: animar cualquier valor, no solo lugares |
| 13.2 | `AnimationPlayer` | Reproducir y mezclar | 🟡 [`animation`](../lib/animation.vamp). Falta: cola, al revés y por tramos |
| 13.3 | `AnimationEvents` | Avisos en un momento | ✅ [`animation`](../lib/animation.vamp) |
| 13.4 | `AnimatorController` | Estados con parámetros y transiciones solas | 🟡 [`state_machine`](../lib/state_machine.vamp). Falta: hoy se unen a mano `state_machine` y `animation` |
| 13.5 | `BlendTree` | Mezclar según la velocidad | 🟡 [`animation`](../lib/animation.vamp). Falta: en dos direcciones |
| 13.6 | `AnimationLayers` | Piernas que corren y brazos que apuntan | 🟡 [`animation`](../lib/animation.vamp). Falta: con máscara por parte |
| 13.7 | `AdditiveAnimation` | Sumar gestos | ✅ [`animation`](../lib/animation.vamp) |
| 13.8 | `RootMotion` | Que la animación mueva al personaje | ⬜ 1 |
| 13.9 | `SkeletalAnimation3D` | Esqueletos en 3D | ✅ [`model3d`](../lib/model3d.vamp) |
| 13.10 | `SkeletalAnimation2D` | Esqueletos en 2D con dibujos | 🟡 [`animation`](../lib/animation.vamp). Falta: piel que se deforma |
| 13.11 | `SpineImport` | Leer personajes de Spine y DragonBones | ⬜ 2 |
| 13.12 | `AnimationRetargeting` | Usar una animación en otro personaje | ⬜ 1 |
| 13.13 | `InverseKinematics` | Alcanzar un punto | ✅ [`animation`](../lib/animation.vamp) |
| 13.14 | `FootPlacement` | Pies que se apoyan en el terreno | ⬜ 1 |
| 13.15 | `LookAtIk` | Mirar a un punto | ✅ [`model3d`](../lib/model3d.vamp) |
| 13.16 | `AimConstraint` | Seguir, copiar y limitar giros | ⬜ 2 |
| 13.17 | `SpringBones` | Pelo y colas que rebotan | 🟡 [`model3d`](../lib/model3d.vamp). Falta: hoy se unen `softbody` y `follow` |
| 13.18 | `ProceduralWalk` | Caminar sin animación: arañas y robots | ⬜ 2 |
| 13.19 | `MotionMatching` | Elegir solo el mejor movimiento | ⬜ 3 |
| 13.20 | `Tween` | Transiciones | ✅ [`tween`](../lib/tween.vamp) |
| 13.21 | `TweenSequence` | Varias transiciones en fila o juntas | ⬜ 1 |
| 13.22 | `Spring` | Resortes | ✅ [`tween`](../lib/tween.vamp) |
| 13.23 | `Timeline` | Escenas con cámaras, voces y animaciones en una línea de tiempo | ⬜ 1 |
| 13.24 | `LipSync` | Boca que sigue la voz | ⬜ 2 |
| 13.25 | `AnimationRecording` | Grabar movimientos y repetirlos | ⬜ 2 |

## 14. Partículas y efectos

| | Nombre | Qué hace | Estado |
|---|---|---|---|
| 14.1 | `ParticleSystem2D` | Partículas en 2D | ✅ [`particles`](../lib/particles.vamp) |
| 14.2 | `ParticleSystem3D` | Partículas en 3D con fuerzas y choques | ✅ [`particles3d`](../lib/particles3d.vamp) |
| 14.3 | `ParticleTextures` | Un dibujo o animación por partícula en 2D | ⬜ 1 |
| 14.4 | `ParticleCurves` | Tamaño y velocidad con curvas propias | ⬜ 1 |
| 14.5 | `ParticleShapes` | Nacer en cualquier forma o malla | 🟡 [`particles3d`](../lib/particles3d.vamp). Falta: mallas y bordes |
| 14.6 | `SubEmitters` | Partículas que lanzan otras | 🟡 [`particles3d`](../lib/particles3d.vamp). Falta: hoy a mano con `ended` |
| 14.7 | `ParticleTrails` | Estelas en cada partícula | ⬜ 2 |
| 14.8 | `ParticleLights` | Partículas que alumbran | ⬜ 2 |
| 14.9 | `GpuParticles` | Millones, en la tarjeta de video | ⬜ 2 |
| 14.10 | `EffectPresets` | Explosión, magia, sangre, polvo, curación y más, listos | 🟡 [`particles`](../lib/particles.vamp). Falta: muy pocos todavía |
| 14.11 | `Lightning` | Rayos y electricidad | ⬜ 2 |
| 14.12 | `Beam` | Láseres | ⬜ 2 |
| 14.13 | `Shockwave` | Ondas que deforman la imagen | ⬜ 2 |
| 14.14 | `Dissolve` | Algo que se deshace | ✅ [`shader`](../lib/shader.vamp) |
| 14.15 | `HitStop` | Congelar un instante al golpear | ✅ [`game_loop`](../lib/game_loop.vamp) |
| 14.16 | `ScreenFlash` | Destellos y fundidos de pantalla | ⬜ 1 |
| 14.17 | `ScreenTransitions` | Cortinas, círculos y formas entre escenas | ⬜ 1 |

## 15. Shaders

| | Nombre | Qué hace | Estado |
|---|---|---|---|
| 15.1 | `CustomShader` | Efectos propios sobre una imagen | ✅ [`shader`](../lib/shader.vamp) |
| 15.2 | `PostProcessChain` | Varios efectos en fila, sin armarlo a mano | ✅ [`post`](../lib/post.vamp) |
| 15.3 | `ShaderOnSprite` | Un efecto en un solo dibujo | ⬜ 1 |
| 15.4 | `VertexShader` | Mover los puntos de una malla con código | ✅ [`render3d`](../lib/render3d.vamp) |
| 15.5 | `ShaderUniforms` | Pasarle valores | ✅ [`shader`](../lib/shader.vamp) |
| 15.6 | `ShaderLibrary` | Ruido, formas y colores listos para usar | ⬜ 2 |
| 15.7 | `VisualShader` | Armar efectos con cajas y cables | ⬜ 3 |
| 15.8 | `ComputeShader` | Cálculos en la tarjeta de video | ⬜ 3 |
| 15.9 | `ShaderHotReload` | Ver el cambio al guardar | ⬜ 2 |

## 16. Física en 2D

| | Nombre | Qué hace | Estado |
|---|---|---|---|
| 16.1 | `RigidBody2D` | Cuerpos con masa, giro y rebote | ✅ [`physics2d`](../lib/physics2d.vamp) |
| 16.2 | `ColliderShapes2D` | Círculo, caja, cápsula y polígono | ✅ [`physics2d`](../lib/physics2d.vamp) |
| 16.3 | `CompoundCollider2D` | Varias formas en un cuerpo | ✅ [`physics2d`](../lib/physics2d.vamp) |
| 16.4 | `EdgeCollider2D` | Líneas y cadenas, para terrenos | ✅ [`physics2d`](../lib/physics2d.vamp) |
| 16.5 | `Triggers2D` | Zonas que avisan | ✅ [`physics2d`](../lib/physics2d.vamp) |
| 16.6 | `CollisionEvents2D` | Quién chocó, dónde y con cuánta fuerza | ✅ [`physics2d`](../lib/physics2d.vamp) |
| 16.7 | `CollisionLayers` | Qué choca con qué | ✅ [`physics2d`](../lib/physics2d.vamp) |
| 16.8 | `CollisionExceptions` | Que dos cuerpos en particular no choquen | ✅ [`physics2d`](../lib/physics2d.vamp) |
| 16.9 | `OneWayPlatform` | Plataformas de un sentido | ✅ [`physics2d`](../lib/physics2d.vamp) |
| 16.10 | `MovingPlatform` | Plataformas que llevan | ✅ [`physics2d`](../lib/physics2d.vamp) |
| 16.11 | `Conveyor` | Cintas | ✅ [`physics2d`](../lib/physics2d.vamp) |
| 16.12 | `CharacterBody2D` | Personaje que camina y resbala | ✅ [`physics2d`](../lib/physics2d.vamp) |
| 16.13 | `Joints2D` | Bisagra, soldadura, resorte y riel | ✅ [`physics2d`](../lib/physics2d.vamp) |
| 16.14 | `WheelJoint2D` | Ruedas con amortiguador | ✅ [`physics2d`](../lib/physics2d.vamp) |
| 16.15 | `MouseJoint` | Arrastrar cuerpos con el ratón | ✅ [`physics2d`](../lib/physics2d.vamp) |
| 16.16 | `ForceZones2D` | Viento, agua e imanes | ✅ [`physics2d`](../lib/physics2d.vamp) |
| 16.17 | `Raycast2D` | Rayos | ✅ [`physics2d`](../lib/physics2d.vamp) |
| 16.18 | `ShapeCast2D` | Barrer una forma | ✅ [`physics2d`](../lib/physics2d.vamp) |
| 16.19 | `Overlap2D` | Qué hay en un lugar | ✅ [`physics2d`](../lib/physics2d.vamp) |
| 16.20 | `SleepingBodies` | Que lo quieto no gaste | ✅ [`physics2d`](../lib/physics2d.vamp) |
| 16.21 | `ContinuousCollision` | Que lo rápido no atraviese | ✅ [`physics2d`](../lib/physics2d.vamp) |
| 16.22 | `PhysicsInterpolation` | Movimiento suave aunque la física vaya más lenta | ✅ [`game_loop`](../lib/game_loop.vamp) |
| 16.23 | `Destruction2D` | Romper dibujos en pedazos | ✅ [`physics2d_kit`](../lib/physics2d_kit.vamp) |
| 16.24 | `Water2D` | Agua con olas y salpicaduras | ✅ [`physics2d_kit`](../lib/physics2d_kit.vamp) |
| 16.25 | `Rope2D` | Cuerdas en 2D | ✅ [`physics2d_kit`](../lib/physics2d_kit.vamp) |
| 16.26 | `SoftBody2D` | Cuerpos blandos en 2D | ✅ [`physics2d_kit`](../lib/physics2d_kit.vamp) |
| 16.27 | `Ragdoll2D` | Muñecos en 2D | ✅ [`physics2d_kit`](../lib/physics2d_kit.vamp) |

## 17. Física en 3D

| | Nombre | Qué hace | Estado |
|---|---|---|---|
| 17.1 | `RigidBody3D` | Cuerpos con masa y giro | ✅ [`physics3d`](../lib/physics3d.vamp) |
| 17.2 | `ColliderShapes3D` | Esfera, caja, cápsula, envoltura y malla fija | ✅ [`physics3d`](../lib/physics3d.vamp) |
| 17.3 | `CylinderCollider` | Cilindros y conos exactos | ✅ [`physics3d`](../lib/physics3d.vamp) |
| 17.4 | `HeightfieldCollider` | Terrenos sin gastar memoria | ✅ [`physics3d`](../lib/physics3d.vamp) |
| 17.5 | `CompoundCollider3D` | Varias formas en un cuerpo | ✅ [`physics3d`](../lib/physics3d.vamp) |
| 17.6 | `ConvexDecomposition` | Partir una forma con entradas en varias sin ellas | ✅ [`physics3d_kit`](../lib/physics3d_kit.vamp) |
| 17.7 | `CollisionEvents3D` | Entrar, seguir y salir | ✅ [`physics3d`](../lib/physics3d.vamp) |
| 17.8 | `AxisLocks` | Impedir moverse o girar en un eje | ✅ [`physics3d`](../lib/physics3d.vamp) |
| 17.9 | `CenterOfMass` | Elegir el centro de masa | ✅ [`physics3d`](../lib/physics3d.vamp) |
| 17.10 | `CharacterController` | Personaje con escalones | ✅ [`first_person`](../lib/first_person.vamp) |
| 17.11 | `Joints3D` | Bola, cono, bisagra, resorte y riel | ✅ [`physics3d`](../lib/physics3d.vamp) |
| 17.12 | `ConfigurableJoint` | Límites y motores en cada eje | ✅ [`physics3d`](../lib/physics3d.vamp) |
| 17.13 | `Vehicle` | Auto con suspensión | ✅ [`physics3d`](../lib/physics3d.vamp) |
| 17.14 | `AdvancedVehicle` | Cambios, motor, freno de mano y derrape | ✅ [`vehicles`](../lib/vehicles.vamp) |
| 17.15 | `Motorcycle` | Motos y bicicletas | ✅ [`vehicles`](../lib/vehicles.vamp) |
| 17.16 | `Boat` | Barcos que flotan en olas | ✅ [`vehicles`](../lib/vehicles.vamp) |
| 17.17 | `Aircraft` | Aviones y helicópteros | ✅ [`vehicles`](../lib/vehicles.vamp) |
| 17.18 | `Ragdoll` | Muñecos que caen | ✅ [`physics3d`](../lib/physics3d.vamp) |
| 17.19 | `ActiveRagdoll` | Muñecos que intentan pararse | ✅ [`physics3d_kit`](../lib/physics3d_kit.vamp) |
| 17.20 | `Cloth` | Telas | 🟡 [`softbody`](../lib/softbody.vamp). Falta: que choque consigo misma |
| 17.21 | `SoftBody` | Cuerpos blandos | ✅ [`softbody`](../lib/softbody.vamp) |
| 17.22 | `Buoyancy` | Flotar | ✅ [`physics3d`](../lib/physics3d.vamp) |
| 17.23 | `Explosion` | Empujar alrededor | ✅ [`physics3d`](../lib/physics3d.vamp) |
| 17.24 | `Raycast3D` | Rayos | ✅ [`physics3d`](../lib/physics3d.vamp) |
| 17.25 | `GravityFields` | Planetas con su propia gravedad | ✅ [`physics3d`](../lib/physics3d.vamp) |
| 17.26 | `FluidSimulation` | Líquidos | ✅ [`fluid`](../lib/fluid.vamp) |
| 17.27 | `MultithreadedPhysics` | Repartir la física en varios núcleos | ✅ [`physics3d_kit`](../lib/physics3d_kit.vamp) |
| 17.28 | `DeterministicPhysics` | El mismo resultado en todos los equipos | ⬜ 2 |

## 18. Controles

| | Nombre | Qué hace | Estado |
|---|---|---|---|
| 18.1 | `Keyboard` | Teclas | ✅ [`window`](../lib/window.vamp) |
| 18.2 | `Mouse` | Ratón, rueda y captura | ✅ [`window`](../lib/window.vamp) |
| 18.3 | `Gamepad` | Mandos y vibración | ✅ [`window`](../lib/window.vamp) |
| 18.4 | `GamepadLights` | La luz de color del mando | ✅ [`desktop`](../lib/desktop.vamp) |
| 18.5 | `AdaptiveTriggers` | Gatillos con resistencia | ✅ [`desktop`](../lib/desktop.vamp) |
| 18.6 | `GamepadIcons` | Mostrar el botón correcto de cada mando | ✅ [`input`](../lib/input.vamp) |
| 18.7 | `Touch` | Dedos en la pantalla | ✅ [`window`](../lib/window.vamp) |
| 18.8 | `Gestures` | Deslizar, pellizcar, doble toque y mantener | ✅ [`touch_controls`](../lib/touch_controls.vamp) |
| 18.9 | `VirtualJoystick` | Palanca y botones en la pantalla | ✅ [`touch_controls`](../lib/touch_controls.vamp) |
| 18.10 | `GyroAim` | Apuntar inclinando el mando | ✅ [`gyro`](../lib/gyro.vamp) |
| 18.11 | `Pen` | Lápiz con presión | ✅ [`window`](../lib/window.vamp) |
| 18.12 | `InputActions` | Acciones que no dependen de la tecla | ✅ [`input`](../lib/input.vamp) |
| 18.13 | `RebindControls` | Que el jugador elija sus teclas | ✅ [`input`](../lib/input.vamp) |
| 18.14 | `InputCombos` | Dos teclas juntas, y secuencias de pelea | ✅ [`input_actions`](../lib/input_actions.vamp) |
| 18.15 | `InputBuffer` | Aceptar un salto apretado un poco antes | ✅ [`input_actions`](../lib/input_actions.vamp) |
| 18.16 | `HoldAndTap` | Mantener, tocar y tocar dos veces | ✅ [`input_actions`](../lib/input_actions.vamp) |
| 18.17 | `LocalMultiplayer` | Que cada jugador use su mando, y entre apretando un botón | ✅ [`local_players`](../lib/local_players.vamp) |
| 18.18 | `InputRecording` | Grabar y repetir una partida | ✅ [`input_recording`](../lib/input_recording.vamp) |
| 18.19 | `Midi` | Instrumentos MIDI | ⬜ 3 |

## 19. Sonido

| | Nombre | Qué hace | Estado |
|---|---|---|---|
| 19.1 | `AudioPlayer` | Volumen, tono, lado y repetición | ✅ [`audio`](../lib/audio.vamp) |
| 19.2 | `AudioFormats` | WAV, OGG y MP3 | ✅ [`audio`](../lib/audio.vamp) |
| 19.3 | `AudioFormatsExtra` | FLAC y Opus | ⬜ 3 |
| 19.4 | `AudioBuses` | Canales con volumen y efectos | ✅ [`audio`](../lib/audio.vamp) |
| 19.5 | `AudioEffects` | Eco, sala, filtros, coro y más | ✅ [`audio`](../lib/audio.vamp) |
| 19.6 | `Ducking` | Bajar la música cuando alguien habla | ⬜ 1 |
| 19.7 | `SpatialAudio2D` | Sonido según el lugar | ✅ [`audio`](../lib/audio.vamp) |
| 19.8 | `SpatialAudio3D` | Sonido según el lugar en 3D | ✅ [`audio`](../lib/audio.vamp) |
| 19.9 | `Hrtf` | Oír si algo está arriba o atrás, con audífonos | ⬜ 2 |
| 19.10 | `AudioOcclusion` | Sonido apagado detrás de un muro | ⬜ 1 |
| 19.11 | `ReverbZones` | Cuevas y salas con su propio eco | ⬜ 1 |
| 19.12 | `DopplerEffect` | Sirenas que pasan | 🟡 [`audio`](../lib/audio.vamp). Falta: en 3D |
| 19.13 | `Surround` | Cinco parlantes o más | ⬜ 3 |
| 19.14 | `AdaptiveMusic` | Capas que entran y salen | ✅ [`music`](../lib/music.vamp) |
| 19.15 | `MusicTransitions` | Cambiar de canción justo en el compás | 🟡 [`music`](../lib/music.vamp). Falta: hacerlo solo |
| 19.16 | `SoundVariations` | El mismo efecto, distinto cada vez | ✅ [`music`](../lib/music.vamp) |
| 19.17 | `SoundPriority` | Cuál se corta si suenan demasiados | ⬜ 2 |
| 19.18 | `SynthEffects` | Crear efectos con código | ✅ [`audio`](../lib/audio.vamp) |
| 19.19 | `Sequencer` | Componer música con notas | ⬜ 2 |
| 19.20 | `MidiPlayer` | Tocar archivos MIDI | ⬜ 3 |
| 19.21 | `AudioAnalysis` | Ver las frecuencias | ✅ [`audio`](../lib/audio.vamp) |
| 19.22 | `Microphone` | Micrófono | ✅ [`audio`](../lib/audio.vamp) |
| 19.23 | `VoiceChat` | Hablar entre jugadores | ⬜ 2 |
| 19.24 | `TextToSpeech` | Voz a partir de texto | ⬜ 2 |
| 19.25 | `SpeechRecognition` | Entender lo que dice el jugador | ⬜ 3 |
| 19.26 | `OutputDevices` | Elegir parlantes o audífonos | ⬜ 2 |
| 19.27 | `Subtitles` | Subtítulos que siguen a la voz | ⬜ 1 |

## 20. Menús e interfaz

| | Nombre | Qué hace | Estado |
|---|---|---|---|
| 20.1 | `Button` | Botones | ✅ [`ui`](../lib/ui.vamp) |
| 20.2 | `Slider` | Barras que se arrastran | ✅ [`ui`](../lib/ui.vamp) |
| 20.3 | `Toggle` | Casillas | ✅ [`ui`](../lib/ui.vamp) |
| 20.4 | `TextField` | Campos de texto | ✅ [`ui`](../lib/ui.vamp) |
| 20.5 | `TextArea` | Texto de varias líneas | ✅ [`text_editor`](../lib/text_editor.vamp) |
| 20.6 | `Dropdown` | Listas que se abren | ✅ [`ui`](../lib/ui.vamp) |
| 20.7 | `Tabs` | Pestañas | ✅ [`ui`](../lib/ui.vamp) |
| 20.8 | `ScrollView` | Listas largas | ✅ [`ui`](../lib/ui.vamp) |
| 20.9 | `VirtualList` | Listas de miles de filas sin trabarse | ✅ [`ui`](../lib/ui.vamp) |
| 20.10 | `Table` | Tablas | ✅ [`ui`](../lib/ui.vamp) |
| 20.11 | `TreeView` | Árboles | ✅ [`ui`](../lib/ui.vamp) |
| 20.12 | `MenuBar` | Menús arriba y con botón derecho | ✅ [`ui`](../lib/ui.vamp) |
| 20.13 | `Dialog` | Preguntas | ✅ [`ui`](../lib/ui.vamp) |
| 20.14 | `Tooltip` | Ayudas al pasar el ratón | ✅ [`ui`](../lib/ui.vamp) |
| 20.15 | `ColorPicker` | Elegir colores | ✅ [`ui`](../lib/ui.vamp) |
| 20.16 | `ProgressBar` | Barras de vida y carga | ✅ [`ui`](../lib/ui.vamp) |
| 20.17 | `RadialProgress` | Barras redondas y tiempos de espera | ✅ [`drawing`](../lib/drawing.vamp) |
| 20.18 | `DragAndDrop` | Arrastrar y soltar | ✅ [`ui`](../lib/ui.vamp) |
| 20.19 | `RichText` | Texto con formato | ✅ [`richtext`](../lib/richtext.vamp) |
| 20.20 | `Layouts` | Filas, columnas y cuadrículas que se acomodan solas | ✅ [`layout`](../lib/layout.vamp) |
| 20.21 | `Anchors` | Pegar algo a una esquina en cualquier pantalla | ✅ [`layout`](../lib/layout.vamp) |
| 20.22 | `Themes` | Cambiar todos los colores y formas | ✅ [`ui`](../lib/ui.vamp) |
| 20.23 | `UiAnimations` | Menús que entran y salen con gracia | ✅ [`ui`](../lib/ui.vamp) |
| 20.24 | `GamepadNavigation` | Manejar los menús con el mando, en todas direcciones | ✅ [`ui`](../lib/ui.vamp) |
| 20.25 | `Hud` | Corazones, munición, brújula y puntajes listos | ✅ [`hud`](../lib/hud.vamp) |
| 20.26 | `Minimap` | Mapa chico | ✅ [`hud`](../lib/hud.vamp) |
| 20.27 | `WorldMarkers` | Flechas hacia lo que está fuera de la pantalla | ✅ [`hud`](../lib/hud.vamp) |
| 20.28 | `FloatingText` | Números de daño que suben | ✅ [`hud`](../lib/hud.vamp) |
| 20.29 | `Toasts` | Avisos que aparecen y se van | ✅ [`hud`](../lib/hud.vamp) |
| 20.30 | `RadialMenu` | Rueda para elegir armas | ✅ [`hud`](../lib/hud.vamp) |
| 20.31 | `Charts` | Gráficos de líneas y barras | ✅ [`charts`](../lib/charts.vamp) |
| 20.32 | `Accessibility` | Lector de pantalla, texto grande y colores para daltónicos | ✅ [`accessibility`](../lib/accessibility.vamp) |
| 20.33 | `LargeFonts` | Que falte una letra y se busque en otra tipografía | ✅ [`font`](../lib/font.vamp) |
| 20.34 | `Emoji` | Dibujitos de colores en el texto | ✅ [`font`](../lib/font.vamp) |
| 20.35 | `ComplexScripts` | Árabe, hindi y escritura de derecha a izquierda | ✅ [`shaping`](../lib/shaping.vamp) |
| 20.36 | `SdfFonts` | Letras nítidas a cualquier tamaño | ✅ [`font`](../lib/font.vamp) |

## 21. Objetos y escenas

| | Nombre | Qué hace | Estado |
|---|---|---|---|
| 21.1 | `SceneTree` | Objetos dentro de otros | ✅ [`scene`](../lib/scene.vamp) |
| 21.2 | `SceneTree3D` | Lo mismo en 3D | ✅ [`scene3d`](../lib/scene3d.vamp) |
| 21.3 | `Prefabs` | Moldes de los que se sacan copias | ✅ [`scene_file`](../lib/scene_file.vamp) |
| 21.4 | `SceneFiles` | Guardar y abrir escenas | ✅ [`scene_file`](../lib/scene_file.vamp) |
| 21.5 | `SceneManager` | Cambiar de escena, con carga y transición | ✅ [`scene_manager`](../lib/scene_manager.vamp) |
| 21.6 | `ComponentSystem` | Armar objetos con piezas: miles de una vez, muy rápido | ✅ [`entities`](../lib/entities.vamp) |
| 21.7 | `Groups` | Grupos y etiquetas | ✅ [`scene`](../lib/scene.vamp) |
| 21.8 | `Signals` | Avisar a otros sin conocerlos | ✅ [`signals`](../lib/signals.vamp) |
| 21.9 | `ObjectPool` | Reusar balas y enemigos en vez de crearlos | ✅ [`object_pool`](../lib/object_pool.vamp) |
| 21.10 | `FixedTimestep` | Pasos iguales para el juego, aunque la pantalla vaya a otro ritmo | ✅ [`game_loop`](../lib/game_loop.vamp) |
| 21.11 | `TimeScale` | Cámara lenta y pausa | ✅ [`game_loop`](../lib/game_loop.vamp) |
| 21.12 | `AsyncLoading` | Cargar mientras se ve una pantalla de espera | ⬜ 1 |
| 21.13 | `AssetManager` | Cargar cada archivo una sola vez y soltarlo | ⬜ 1 |
| 21.14 | `WorldStreaming` | Cargar y soltar partes del mundo al caminar | ✅ [`streaming`](../lib/streaming.vamp) |
| 21.15 | `UndoSystem` | Deshacer y rehacer, para editores | ✅ [`undo`](../lib/undo.vamp) |
| 21.16 | `Blueprint` | Describir objetos en un archivo de texto | ✅ [`blueprint`](../lib/blueprint.vamp) |

## 22. Personajes e inteligencia

| | Nombre | Qué hace | Estado |
|---|---|---|---|
| 22.1 | `Personality` | Carácter, emociones y recuerdos | ✅ [`npc`](../lib/npc.vamp) |
| 22.2 | `Dialogue` | Conversaciones con opciones, condiciones y consecuencias | ✅ [`dialogue`](../lib/dialogue.vamp) |
| 22.3 | `Quests` | Misiones con pasos | ✅ [`quest`](../lib/quest.vamp) |
| 22.4 | `BehaviorTree` | Árboles de decisiones | ✅ [`behavior_tree`](../lib/behavior_tree.vamp) |
| 22.5 | `UtilityAi` | Elegir lo que más conviene | ✅ [`behavior`](../lib/behavior.vamp) |
| 22.6 | `GoalPlanner` | Planear pasos hacia una meta | ✅ [`behavior`](../lib/behavior.vamp) |
| 22.7 | `StateMachine` | Estados | ✅ [`state_machine`](../lib/state_machine.vamp) |
| 22.8 | `Steering` | Perseguir, huir, esquivar y andar en grupo | ✅ [`behavior`](../lib/behavior.vamp) |
| 22.9 | `Steering3D` | Lo mismo en 3D: peces y naves | ✅ [`behavior3d`](../lib/behavior3d.vamp) |
| 22.10 | `Senses` | Ver y oír | ✅ [`behavior`](../lib/behavior.vamp) |
| 22.11 | `Senses3D` | Ver y oír en 3D | ✅ [`behavior3d`](../lib/behavior3d.vamp) |
| 22.12 | `AiMemory` | Recordar dónde vio al jugador | ✅ [`tactics`](../lib/tactics.vamp) |
| 22.13 | `SquadTactics` | Rodear, cubrirse y turnarse | ✅ [`tactics`](../lib/tactics.vamp) |
| 22.14 | `CoverPoints` | Buscar dónde protegerse | ✅ [`tactics`](../lib/tactics.vamp) |
| 22.15 | `CombatDirector` | Que los enemigos ataquen de a pocos | ✅ [`spawner`](../lib/spawner.vamp) |
| 22.16 | `Crowds` | Multitudes | ✅ [`crowd`](../lib/crowd.vamp) |
| 22.17 | `Schedules` | Qué hace cada habitante a cada hora | ✅ [`schedule`](../lib/schedule.vamp) |
| 22.18 | `NeuralNetworks` | Personajes que aprenden | ⬜ 3 |

## 23. Caminos

| | Nombre | Qué hace | Estado |
|---|---|---|---|
| 23.1 | `AStar` | El camino más corto en casillas | ✅ [`grid`](../lib/grid.vamp) |
| 23.2 | `NavMesh` | Zonas por donde caminar | ✅ [`navigation`](../lib/navigation.vamp) |
| 23.3 | `NavMesh3D` | Pisos, escaleras y rampas, a partir del nivel | ✅ [`navigation3d`](../lib/navigation3d.vamp) |
| 23.4 | `NavMeshAgent` | Caminar solo, girar y frenar | ✅ [`crowd`](../lib/crowd.vamp) |
| 23.5 | `NavMeshObstacle` | Obstáculos que aparecen y se mueven | ✅ [`navigation3d`](../lib/navigation3d.vamp) |
| 23.6 | `NavMeshAreas` | Zonas que cuestan más o que solo algunos pisan | ✅ [`navigation3d`](../lib/navigation3d.vamp) |
| 23.7 | `OffMeshLinks` | Saltos y portales | ✅ [`navigation`](../lib/navigation.vamp) |
| 23.8 | `CrowdAvoidance` | Esquivarse sin chocar | ✅ [`crowd`](../lib/crowd.vamp) |
| 23.9 | `FlowField` | Guiar a miles | ✅ [`navigation`](../lib/navigation.vamp) |
| 23.10 | `HierarchicalPaths` | Caminos en mapas enormes | ✅ [`regions`](../lib/regions.vamp) |
| 23.11 | `PatrolRoutes` | Rondas | ✅ [`crowd`](../lib/crowd.vamp) |

## 24. Piezas de juego

Lo que Unity y Godot no traen y todos terminan escribiendo. Aquí podemos ganarles.

| | Nombre | Qué hace | Estado |
|---|---|---|---|
| 24.1 | `PlatformerController` | Personaje de plataformas completo: salto justo, muros y agarre | ✅ [`platformer`](../lib/platformer.vamp) |
| 24.2 | `TopDownController` | Personaje visto desde arriba | ✅ [`topdown`](../lib/topdown.vamp) |
| 24.3 | `FirstPersonController` | Personaje en primera persona | ✅ [`first_person`](../lib/first_person.vamp) |
| 24.4 | `ThirdPersonController` | Personaje en tercera persona | ✅ [`first_person`](../lib/first_person.vamp) |
| 24.5 | `Health` | Vida, escudos, daño por tipo y curación | ✅ [`health`](../lib/health.vamp) |
| 24.6 | `Hitboxes` | Zonas que golpean y que reciben | ✅ [`combat`](../lib/combat.vamp) |
| 24.7 | `Projectiles` | Balas, flechas y misiles | ✅ [`combat`](../lib/combat.vamp) |
| 24.8 | `Weapons` | Armas, munición, recarga y dispersión | ✅ [`combat`](../lib/combat.vamp) |
| 24.9 | `MeleeCombos` | Golpes encadenados | ✅ [`combat`](../lib/combat.vamp) |
| 24.10 | `Abilities` | Habilidades con costo, espera y efectos | ✅ [`ability`](../lib/ability.vamp) |
| 24.11 | `StatusEffects` | Veneno, fuego, lentitud y mejoras | ✅ [`ability`](../lib/ability.vamp) |
| 24.12 | `Stats` | Fuerza, defensa y suerte, con objetos que las cambian | ✅ [`stats`](../lib/stats.vamp) |
| 24.13 | `Leveling` | Experiencia y niveles | ✅ [`stats`](../lib/stats.vamp) |
| 24.14 | `Inventory` | Objetos, pilas, peso y equipo | ✅ [`inventory`](../lib/inventory.vamp) |
| 24.15 | `Crafting` | Recetas | ✅ [`inventory`](../lib/inventory.vamp) |
| 24.16 | `LootTables` | Premios al azar con rarezas | ✅ [`inventory`](../lib/inventory.vamp) |
| 24.17 | `Shop` | Tiendas y monedas | ✅ [`inventory`](../lib/inventory.vamp) |
| 24.18 | `Checkpoints` | Puntos donde se vuelve | ✅ [`quest`](../lib/quest.vamp) |
| 24.19 | `Achievements` | Logros | ✅ [`quest`](../lib/quest.vamp) |
| 24.20 | `Tutorials` | Ayudas paso a paso | ✅ [`quest`](../lib/quest.vamp) |
| 24.21 | `WaveSpawner` | Oleadas de enemigos | ✅ [`spawner`](../lib/spawner.vamp) |
| 24.22 | `DifficultyScaling` | Dificultad que se ajusta sola | ✅ [`spawner`](../lib/spawner.vamp) |
| 24.23 | `TurnSystem` | Juegos por turnos | ✅ [`turns`](../lib/turns.vamp) |
| 24.24 | `CardGame` | Mazos, manos y descarte | ✅ [`cards`](../lib/cards.vamp) |
| 24.25 | `BoardGame` | Tableros y fichas | ✅ [`board`](../lib/board.vamp) |
| 24.26 | `MatchThree` | Unir tres | ✅ [`board`](../lib/board.vamp) |
| 24.27 | `RhythmGame` | Notas a tiempo | ✅ [`rhythm`](../lib/rhythm.vamp) |
| 24.28 | `BuildingSystem` | Construir con piezas que encajan | ✅ [`building`](../lib/building.vamp) |
| 24.29 | `Farming` | Cultivos y estaciones | ✅ [`building`](../lib/building.vamp) |
| 24.30 | `RacingSystem` | Vueltas, posiciones y atajos | ✅ [`racing`](../lib/racing.vamp) |

## 25. Mundos hechos por código

| | Nombre | Qué hace | Estado |
|---|---|---|---|
| 25.1 | `DungeonGenerator` | Cuevas y salas conectadas | ✅ [`worldgen`](../lib/worldgen.vamp) |
| 25.2 | `MazeGenerator` | Laberintos | ✅ [`worldgen`](../lib/worldgen.vamp) |
| 25.3 | `WaveFunctionCollapse` | Mapas que encajan a partir de un ejemplo | ✅ [`worldgen`](../lib/worldgen.vamp) |
| 25.4 | `CityGenerator` | Calles y edificios | ✅ [`worldgen`](../lib/worldgen.vamp) |
| 25.5 | `NameGenerator` | Nombres | ✅ [`worldgen`](../lib/worldgen.vamp) |
| 25.6 | `GrammarGenerator` | Textos, misiones y objetos a partir de reglas | ⬜ 2 |
| 25.7 | `LSystem` | Plantas que se ramifican | ⬜ 2 |

## 26. Partidas en línea

| | Nombre | Qué hace | Estado |
|---|---|---|---|
| 26.1 | `Server` | Abrir una partida | ✅ [`network`](../lib/network.vamp) |
| 26.2 | `ReliableMessages` | Mensajes completos y en orden | ✅ [`network`](../lib/network.vamp) |
| 26.3 | `UnreliableMessages` | Mensajes rápidos | ✅ [`network`](../lib/network.vamp) |
| 26.4 | `ReliableUdp` | Rápidos y seguros a la vez | ⬜ 1 |
| 26.5 | `EncryptedConnection` | Partidas cifradas | ✅ [`network`](../lib/network.vamp) |
| 26.6 | `RemoteCalls` | Llamar una función en otro equipo | ⬜ 1 |
| 26.7 | `StateSync` | Que los objetos se copien solos entre equipos | ⬜ 1 |
| 26.8 | `SnapshotInterpolation` | Movimiento suave | ✅ [`replication`](../lib/replication.vamp) |
| 26.9 | `ClientPrediction` | Moverse sin esperar al servidor | ✅ [`replication`](../lib/replication.vamp) |
| 26.10 | `LagCompensation` | Que cuente el tiro que se vio | ⬜ 1 |
| 26.11 | `RollbackNetcode` | Juegos de pelea en línea | ⬜ 2 |
| 26.12 | `InterestManagement` | Enviar solo lo cercano | ⬜ 2 |
| 26.13 | `Lobby` | Salas, listo y comenzar | ⬜ 1 |
| 26.14 | `Matchmaking` | Buscar rivales parecidos | ⬜ 2 |
| 26.15 | `LanDiscovery` | Encontrar partidas en la misma casa | ⬜ 1 |
| 26.16 | `NatPunch` | Conectarse sin abrir puertos | 🟡 [`port_mapping`](../lib/port_mapping.vamp). Falta: cuando el router no ayuda |
| 26.17 | `RelayServer` | Un servidor que reparte mensajes | ⬜ 2 |
| 26.18 | `WebSocket` | Navegadores | ✅ [`websocket`](../lib/websocket.vamp) |
| 26.19 | `Chat` | Conversación con filtro de palabras | ⬜ 2 |
| 26.20 | `Leaderboards` | Tablas de puntajes | ⬜ 1 |
| 26.21 | `CloudSave` | Partidas guardadas en internet | ⬜ 2 |
| 26.22 | `PlayerAccounts` | Cuentas | ⬜ 2 |
| 26.23 | `NetworkSimulator` | Probar con mala conexión | ⬜ 1 |
| 26.24 | `SteamIntegration` | Logros, amigos e invitaciones de Steam | ⬜ 1 |

## 27. Guardar y datos

| | Nombre | Qué hace | Estado |
|---|---|---|---|
| 27.1 | `SaveGame` | Partidas guardadas | ✅ [`savegame`](../lib/savegame.vamp) |
| 27.2 | `SaveAnything` | Guardar cualquier `struct` sin escribir cómo | ⬜ 1 |
| 27.3 | `AutoSave` | Guardar solo, sin perder nada si se corta la luz | 🟡 [`savegame`](../lib/savegame.vamp). Falta: que se haga solo |
| 27.4 | `SaveVersions` | Abrir partidas de versiones viejas | ⬜ 1 |
| 27.5 | `Settings` | Gráficos, sonido y teclas del jugador | ⬜ 1 |
| 27.6 | `Json` | JSON | ✅ [`json`](../lib/json.vamp) |
| 27.7 | `Csv` | Tablas | ✅ [`csv`](../lib/csv.vamp) |
| 27.8 | `BinaryFormat` | Guardar en pocos bytes | ✅ [`binary`](../lib/binary.vamp) |
| 27.9 | `Yaml` | YAML y TOML | ⬜ 2 |
| 27.10 | `Sqlite` | Bases de datos | ⬜ 2 |
| 27.11 | `Encryption` | Cifrar partidas | ✅ [`encryption`](../lib/encryption.vamp) |
| 27.12 | `Compression` | Comprimir | ✅ [`compression`](../lib/compression.vamp) |
| 27.13 | `FileWatcher` | Saber que un archivo cambió | ⬜ 2 |
| 27.14 | `Localization` | Varios idiomas | ✅ [`localization`](../lib/localization.vamp) |
| 27.15 | `LocalizedAssets` | Voces y dibujos por idioma | ⬜ 2 |
| 27.16 | `Mods` | Que otros agreguen cosas al juego | ⬜ 2 |

## 28. Video y pantalla

| | Nombre | Qué hace | Estado |
|---|---|---|---|
| 28.1 | `VideoPlayer` | Películas MPEG-1 | ✅ [`video`](../lib/video.vamp) |
| 28.2 | `VideoFormats` | WebM y MP4 | ⬜ 2 |
| 28.3 | `Webcam` | Cámara web | ✅ [`video`](../lib/video.vamp) |
| 28.4 | `VideoRecording` | Grabar el juego en un video | ⬜ 2 |
| 28.5 | `GifRecording` | Grabar un GIF corto para compartir | ⬜ 2 |
| 28.6 | `VirtualReality` | Visores y manos | ⬜ 3 |
| 28.7 | `AugmentedReality` | Objetos sobre la cámara del teléfono | ⬜ 3 |

## 29. Rendimiento y revisión

| | Nombre | Qué hace | Estado |
|---|---|---|---|
| 29.1 | `FpsCounter` | Cuadros por segundo en pantalla | ⬜ 1 |
| 29.2 | `InGameProfiler` | Qué tarda, a la vista en el juego | ⬜ 1 |
| 29.3 | `DebugDraw` | Ver choques, caminos y rayos | ⬜ 1 |
| 29.4 | `DevConsole` | Escribir órdenes dentro del juego | ⬜ 1 |
| 29.5 | `Inspector` | Ver y cambiar valores en vivo | ⬜ 1 |
| 29.6 | `Logging` | Registro | ✅ [`logging`](../lib/logging.vamp) |
| 29.7 | `JobSystem` | Repartir trabajo entre núcleos | ✅ [`parallel`](../lib/parallel.vamp) |
| 29.8 | `JobDependencies` | Tareas que esperan a otras | ⬜ 2 |
| 29.9 | `AutomatedPlaytests` | Pruebas que juegan solas | ⬜ 2 |
| 29.10 | `ScreenshotTests` | Avisar si algo se ve distinto | ⬜ 2 |

## 30. Para vender el juego

Unity los da como servicios. Varios necesitan cuentas con otras empresas.

| | Nombre | Qué hace | Estado |
|---|---|---|---|
| 30.1 | `InAppPurchases` | Compras dentro del juego | ⬜ 3 |
| 30.2 | `Ads` | Avisos | ⬜ 3 |
| 30.3 | `Analytics` | Saber dónde abandonan los jugadores, con su permiso | ⬜ 3 |
| 30.4 | `RemoteConfig` | Cambiar valores sin publicar de nuevo | ⬜ 3 |
| 30.5 | `PushNotifications` | Avisos al teléfono | ⬜ 3 |
| 30.6 | `SplashScreen` | La pantalla del comienzo | ⬜ 1 |
