#include <stdint.h>

/* Llama a una función de Vampire por cada número, y suma lo que entrega. */
int64_t sumar_cada(const uint8_t *datos, int64_t n, int64_t (*f)(void *, int64_t), void *env) {
    int64_t total = 0;
    for (int64_t i = 0; i < n; i++) total += f(env, datos[i]);
    return total;
}

float mayor(const float *datos, int64_t n) {
    float m = datos[0];
    for (int64_t i = 1; i < n; i++) m = datos[i] > m ? datos[i] : m;
    return m;
}
