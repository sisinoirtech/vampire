/* Llamadas a funciones de C declaradas en `extern`. */
#include <stdbool.h>
#include <stdint.h>

/* El nombre de una función como lo ve el enlazador: en macOS lleva un `_`. */
#define VP_STRING(a) #a
#define VP_JOIN(a, b) VP_STRING(a) b
#define VP_SYMBOL(name) VP_JOIN(__USER_LABEL_PREFIX__, name)

