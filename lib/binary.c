/* Los bits de un número con decimales, y al revés. */
#include <stdint.h>
#include <string.h>

int64_t bin_from_float(double x) {
    int64_t n;
    memcpy(&n, &x, 8);
    return n;
}
double bin_to_float(int64_t n) {
    double x;
    memcpy(&x, &n, 8);
    return x;
}
int64_t bin_from_float32(double x) {
    float f = (float)x;
    uint32_t n;
    memcpy(&n, &f, 4);
    return n;
}
double bin_to_float32(int64_t n) {
    uint32_t u = (uint32_t)n;
    float f;
    memcpy(&f, &u, 4);
    return f;
}
