/* Lo que el C para Windows espera encontrar y su biblioteca vieja no trae. Solo lo
 * usa el código nativo, que se une a `msvcrt.dll`. */
#include <math.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

int _CRT_MT = 1;
void __mingw_raise_matherr(int a, const char *b, double c, double d, double e) { (void)a, (void)b, (void)c, (void)d, (void)e; }
int __mingwthr_key_dtor(unsigned long key, void (*f)(void *)) { return (void)key, (void)f, 0; }
__declspec(dllimport) FILE *__cdecl __iob_func(void);
#undef __acrt_iob_func
FILE *__cdecl __acrt_iob_func(unsigned i) { return &__iob_func()[i]; }
int __cdecl atexit(void(__cdecl *f)(void)) { return _onexit((_onexit_t)f) ? 0 : -1; }
long long strtoll(const char *s, char **end, int base) { return _strtoi64(s, end, base); }
unsigned long long strtoull(const char *s, char **end, int base) { return _strtoui64(s, end, base); }
#undef strdup
char *strdup(const char *s) { return _strdup(s); }
double nextafter(double a, double b) { return _nextafter(a, b); }
/* A través de un puntero: si no, el compilador las junta y se llamaría a sí misma. */
void sincos(double x, double *s, double *c) {
    double (*volatile sine)(double) = sin, (*volatile cosine)(double) = cos;
    *s = sine(x), *c = cosine(x);
}
void sincosf(float x, float *s, float *c) {
    double a, b;
    sincos(x, &a, &b);
    *s = (float)a, *c = (float)b;
}
