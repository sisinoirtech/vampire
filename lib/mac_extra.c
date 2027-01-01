/* Lo que las partes en C necesitan en una Mac y el sistema no trae: las variables que
   son propias de cada hilo. */
#include <pthread.h>
#include <stdint.h>
#include <stdlib.h>
#include <string.h>

typedef struct {
    size_t size, align;
    /* Qué número le tocó, contado desde uno. */
    uintptr_t index;
    void *first;
} Control;

typedef struct {
    uintptr_t count;
    void *all[];
} Table;

static pthread_mutex_t door = PTHREAD_MUTEX_INITIALIZER;
static pthread_once_t once = PTHREAD_ONCE_INIT;
static pthread_key_t key;
static uintptr_t used;

static void drop(void *p) {
    Table *t = p;
    for (uintptr_t i = 0; i < t->count; i++) free(t->all[i]);
    free(t);
}

static void begin(void) { pthread_key_create(&key, drop); }

void *__emutls_get_address(Control *c) {
    pthread_once(&once, begin);
    uintptr_t n = __atomic_load_n(&c->index, __ATOMIC_ACQUIRE);
    if (!n) {
        pthread_mutex_lock(&door);
        n = c->index;
        if (!n) {
            n = ++used;
            __atomic_store_n(&c->index, n, __ATOMIC_RELEASE);
        }
        pthread_mutex_unlock(&door);
    }
    Table *t = pthread_getspecific(key);
    if (!t || t->count < n) {
        uintptr_t old = t ? t->count : 0, more = n + 16;
        t = realloc(t, sizeof(Table) + more * sizeof(void *));
        if (!t) abort();
        memset(t->all + old, 0, (more - old) * sizeof(void *));
        t->count = more;
        pthread_setspecific(key, t);
    }
    void **p = &t->all[n - 1];
    if (!*p) {
        size_t align = c->align < sizeof(void *) ? sizeof(void *) : c->align;
        if (posix_memalign(p, align, c->size)) abort();
        if (c->first) memcpy(*p, c->first, c->size);
        else memset(*p, 0, c->size);
    }
    return *p;
}
