# Qué falta

La versión 0.1 alcanza para programas de consola con funciones, listas, diccionarios, textos y archivos. Este es el orden previsto; puede cambiar según lo que muestre el uso.

## Lenguaje

- [ ] Funciones que sirven para varios tipos
- [ ] Constantes fuera de las funciones
- [ ] `module`: agrupar código bajo un nombre dentro de un archivo
- [ ] `unsafe`: control manual de memoria
- [ ] Usar bibliotecas escritas en C
- [ ] Decidir el uso de `sisi`, `noir`, `rex` y `vampire`

## Biblioteca

- [ ] `.upper()` y `.lower()` que respeten tildes y otros alfabetos
- [ ] `.sorted()` por un campo
- [ ] Fecha y hora, números al azar
- [ ] Permiso `net` para usar la red
- [ ] Permisos más finos, como leer archivos sin poder escribirlos

## Herramienta

- [ ] Recordar entre una revisión y otra las funciones que no cambiaron
- [ ] Informar varios errores de sintaxis a la vez
- [ ] Reemplazar archivos reales por unos de prueba dentro de un `test`
- [ ] Ordenar el código automáticamente
- [ ] Publicar la extensión en la tienda de VS Code
- [ ] Que la extensión complete nombres, muestre tipos y salte a la definición
- [ ] Descargas listas para Linux, macOS y Windows

## Límites conocidos

- La primera ejecución después de cada cambio espera a gcc o clang, unas 100 milésimas de segundo.
- `.remove(0)` y `.contains()` recorren la lista completa.
- `len(texto)` cuenta las letras una por una.
