#include "puente.h"
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

int8_t chico(int8_t n) { return n; }
uint8_t byte(uint8_t n) { return n; }
uint32_t mayor32(void) { return UINT32_MAX; }
uint64_t enorme(bool demasiado) { return demasiado ? UINT64_MAX : 7; }
float mitad(float x) { return x / 2; }
bool contrario(bool b) { return !b; }
const char *igual(const char *s) { return s; }
const char *quizas(const char *s) { return s && *s ? s : NULL; }
int64_t largo(const char *s) { return s ? (int64_t)strlen(s) : -1; }
int64_t suma(const int64_t *xs, int64_t n) {
    int64_t t = BASE;
    for (int64_t i = 0; i < n; i++) t += xs[i];
    return t;
}
double promedio(const double *xs, int64_t n) {
    double t = 0;
    for (int64_t i = 0; i < n; i++) t += xs[i];
    return n ? t / n : 0;
}
struct Caja { int64_t valor; };
void *crear(int64_t valor) {
    struct Caja *c = malloc(sizeof *c);
    c->valor = valor;
    return c;
}
int64_t leer(struct Caja *c) { return c->valor; }
void soltar(struct Caja *c) { free(c); }
void *nada(void) { return NULL; }
bool es_nulo(void *p) { return p == NULL; }
void escribir(const char *s) {
    puts(s);
    fflush(stdout);
}
/* Un nombre que también usa la biblioteca de Vampire. */
int64_t vp_print(int64_t a) { return a + 1; }
