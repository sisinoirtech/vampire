/* Lee como texto un archivo que viene con el juego. */
#include "asset.h"

/* NULL si no se puede. Vale hasta el próximo pedido de la misma tarea. */
const char *read_asset(const char *path) {
    static _Thread_local char *text;
    size_t len;
    uint8_t *data = asset_read(path, &len);
    free(text), text = NULL;
    if (!data) return NULL;
    text = malloc(len + 1);
    if (text) memcpy(text, data, len), text[len] = 0;
    free(data);
    return text;
}
