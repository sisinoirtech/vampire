# Hacia dónde va Vampire

La meta es que cualquiera pueda hacer un videojuego rápido en un lenguaje fácil de leer. Se avanza por módulos, y cada uno termina con una prueba concreta: si no la pasa, no se sigue con el próximo. Las librerías van aparte y crecen con ellos: [aquí](bibliotecas.md) está cuáles hay y cuáles faltan. La [lista completa](lista.md) junta todo lo que se quiere agregar para juegos, numerado.

Dos reglas valen para todos:

- **Lo que no se usa no pesa.** La biblioteca puede crecer sin límite, pero cada programa lleva solo las funciones que usa.
- **La velocidad no se negocia.** Se mide en cada módulo, tanto al revisar el código como al ejecutarlo.

| | Módulo | Prueba | Estado |
|---|---|---|---|
| 1 | Lenguaje completo | Escribir bibliotecas útiles solo en Vampire | Listo |
| 2 | Puente con C | Abrir una ventana con SDL | Listo |
| 3 | Juegos | Un personaje isométrico camina, choca y recoge un objeto | [Listo](../examples/isometrico.vamp); se sigue ampliando |
| 4 | Velocidad | Ver un cambio en el juego en menos de 50 ms | Listo |
| 5 | Instalar y compartir | Alguien nuevo ejecuta su primer programa en 5 minutos | |
| 6 | Conexión | Una tabla de puntajes en línea | |
| 7 | Web | El sitio de Vampire hecho en Vampire | |
| 8 | Sistema | Un programa que arranca sin sistema operativo | |
| 9 | `noir`, el motor | Crear un juego simple sin escribir código | |

## 1. Lenguaje completo

- [x] Funciones para varios tipos, con condiciones
- [x] Funciones como valores
- [x] Valores fijos fuera de las funciones
- [x] Operadores para `struct`
- [x] Primeras bibliotecas: `math`, `geometry`, `random`, `priority_queue` y `grid`

## 2. Puente con C

- [x] Llamar funciones de bibliotecas y archivos escritos en C
- [x] `unsafe`: marcar el código que puede dañar la memoria
- [x] Un permiso para los programas que usan C
- [ ] Pasarle a C una función de Vampire

## 3. Juegos

- [x] Ventana, figuras, teclado y ratón
- [x] Mandos, y acciones que no dependen de la tecla
- [x] Imágenes PNG, láminas, animaciones y cámara
- [x] Efectos y música en WAV
- [x] Letras simples con tildes
- [x] Tipografías TTF y OTF
- [x] Música en OGG, canales y efectos de sonido
- [x] Luces y sombras, lienzos y edición de imágenes
- [x] Física: choques, gravedad, rebotes y empujes
- [x] Física: cuerpos que giran, uniones y personajes
- [x] Caminos por zonas, árbol de objetos, momentos clave y esqueletos
- [x] 3D: mallas, luces, sombras, materiales, física y modelos glTF
- [x] Efectos sobre la imagen
- [x] Miles de objetos iguales, reflejos, terrenos, telas y luz calculada de antemano
- [x] Video, micrófono, MP3 y música que cambia con el juego
- [x] Texto con formato, tablas, árboles y ventanas del sistema
- [x] Guardar y cargar partidas
- [x] Mapas hechos con Tiled
- [x] Menús, partículas, transiciones e idiomas
- [x] Personajes con personalidad

## 4. Velocidad

- [x] Recompilar solo las funciones que cambiaron
- [x] Cambiar código con el juego abierto: `vampire live`
- [ ] Compilar para probar sin `gcc`
- [ ] Listas que guardan cada campo por separado

## 5. Instalar y compartir

- [ ] Instaladores para Windows, macOS y Linux que no pidan nada más, con SDL incluido
- [ ] Usar bibliotecas de otras personas
- [ ] Publicar la extensión de VS Code, con nombres sugeridos y tipos a la vista
- [ ] Ordenar el código automáticamente

## 6. Conexión

- [x] Permiso `net` y peticiones a internet
- [x] JSON y fechas
- [x] Conexiones directas, cifradas, y con navegadores
- [x] Tareas en paralelo

## 9. `noir`, el motor

Un programa para crear videojuegos, hecho en Vampire, con las bibliotecas que ya existen. [Aquí](motores.md) está lo que tiene Unity y Godot, y qué parte le toca.

Será **modular**: un núcleo pequeño, y cada parte aparte. Cada módulo se podrá usar, cambiar o quitar sin tocar los demás, y un juego solo llevará los que usa.

- [ ] Núcleo: abrir un proyecto, cargar módulos y avisarles lo que pasa
- [ ] Módulo de escenas, sobre `scene`
- [ ] Módulo de mapas, sobre `tilemap`
- [ ] Módulo de personajes, sobre `npc` y `behavior`
- [ ] Módulo de animación, sobre `animation`
- [ ] Módulo 3D

## Pendientes sin módulo

- [ ] Informar varios errores de sintaxis a la vez
- [ ] Reemplazar archivos reales por unos de prueba dentro de un `test`
- [ ] Permisos más finos, como leer archivos sin poder escribirlos
- [ ] `module`: agrupar código bajo un nombre dentro de un archivo
- [ ] Decidir el uso de `sisi`, `rex` y `vampire`

## Límites conocidos

- Con `vampire live`, un cambio en `molly` o en los campos de un `struct` abre el programa de nuevo.
- `.remove(0)` y `.contains()` recorren la lista completa.
- `len(texto)` cuenta las letras una por una.
- Una función guardada como valor no puede cambiar las variables de afuera.
