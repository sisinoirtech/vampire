/* Matemática que da exactamente lo mismo en todos los equipos. La de cada sistema
 * se equivoca distinto en la última cifra, y con eso dos partidas iguales se
 * separan. Es la de FreeBSD, abreviada:
 *
 * Copyright (C) 1993 by Sun Microsystems, Inc. All rights reserved.
 * Developed at SunPro, a Sun Microsystems, Inc. business.
 * Permission to use, copy, modify, and distribute this software is freely
 * granted, provided that this notice is preserved. */

static uint64_t vm_bits(double x) {
    uint64_t n;
    memcpy(&n, &x, 8);
    return n;
}

static double vm_from(uint64_t n) {
    double x;
    memcpy(&x, &n, 8);
    return x;
}

static uint32_t vm_high(double x) { return (uint32_t)(vm_bits(x) >> 32); }

static uint32_t vm_low(double x) { return (uint32_t)vm_bits(x); }

static double vm_with_high(double x, uint32_t high) { return vm_from((uint64_t)high << 32 | vm_low(x)); }

static double vm_cut(double x) { return vm_from(vm_bits(x) & 0xFFFFFFFF00000000u); }

static double vm_scale(double x, int32_t n) {
    /* En dos pasos: el resultado puede ser de los más chicos que hay. */
    while (n < -1000) x *= 0x1p-1000, n += 1000;
    return x * vm_from((uint64_t)(n + 1023) << 52);
}

/* Quita vueltas de un cuarto; entrega cuántas, y lo que queda en dos partes. */
static int32_t vm_quarter(double x, double *y) {
    if (fabs(x) > 1647099.0) x = fmod(x, 6.283185307179586);
    double n = floor(x * 0.6366197723675814 + 0.5), r = x - n * 1.5707963267341256, w = n * 6.077100506506192e-11;
    /* La resta borra cifras: si fueron muchas, se afina. */
    y[0] = r - w;
    int32_t before = (int32_t)(vm_high(x) >> 20 & 0x7ff);
    if (before - (int32_t)(vm_high(y[0]) >> 20 & 0x7ff) > 16) {
        double t = r;
        w = n * 6.077100506303966e-11, r = t - w, w = n * 2.0222662487959506e-21 - ((t - r) - w), y[0] = r - w;
        if (before - (int32_t)(vm_high(y[0]) >> 20 & 0x7ff) > 49)
            t = r, w = n * 2.0222662487111665e-21, r = t - w, w = n * 8.4784276603689e-32 - ((t - r) - w), y[0] = r - w;
    }
    y[1] = (r - y[0]) - w;
    return (int32_t)n;
}

static double vm_sin_part(double x, double y) {
    double z = x * x, w = z * z, v = z * x;
    double r = 8.33333333332248946124e-03 + z * (-1.98412698298579493134e-04 + z * 2.75573137070700676789e-06) +
               z * w * (-2.50507602534068634195e-08 + z * 1.58969099521155010221e-10);
    return x - ((z * (0.5 * y - v * r) - y) - v * -1.66666666666666324348e-01);
}

static double vm_cos_part(double x, double y) {
    double z = x * x, w = z * z, h = 0.5 * z;
    double r =
        z * (4.16666666666666019037e-02 + z * (-1.38888888888741095749e-03 + z * 2.48015872894767294178e-05)) +
        w * w * (-2.75573143513906633035e-07 + z * (2.08757232129817482790e-09 + z * -1.13596475577881948265e-11));
    w = 1 - h;
    return w + (((1 - w) - h) + (z * r - x * y));
}

static double vm_sin(double x) {
    double y[2];
    if (fabs(x) <= 0.7853981633974483) return fabs(x) < 7.450580596923828e-9 ? x : vm_sin_part(x, 0);
    if (!(fabs(x) <= 1.7976931348623157e308)) return x - x;
    int32_t n = vm_quarter(x, y);
    double v = n & 1 ? vm_cos_part(y[0], y[1]) : vm_sin_part(y[0], y[1]);
    return n & 2 ? -v : v;
}

static double vm_cos(double x) {
    double y[2];
    if (fabs(x) <= 0.7853981633974483) return vm_cos_part(x, 0);
    if (!(fabs(x) <= 1.7976931348623157e308)) return x - x;
    int32_t n = vm_quarter(x, y) & 3;
    double v = n & 1 ? vm_sin_part(y[0], y[1]) : vm_cos_part(y[0], y[1]);
    return n == 1 || n == 2 ? -v : v;
}

static double vm_atan(double x) {
    static const double atanhi[] = {4.63647609000806093515e-01, 7.85398163397448278999e-01, 9.82793723247329054082e-01,
                                    1.57079632679489655800e+00};
    static const double atanlo[] = {2.26987774529616870924e-17, 3.06161699786838301793e-17, 1.39033110312309984516e-17,
                                    6.12323399573676603587e-17};
    static const double aT[] = {3.33333333333329318027e-01,  -1.99999999998764832476e-01, 1.42857142725034663711e-01,
                                -1.11111104054623557880e-01, 9.09088713343650656196e-02,  -7.69187620504482999495e-02,
                                6.66107313738753120669e-02,  -5.83357013379057348645e-02, 4.97687799461593236017e-02,
                                -3.65315727442169155270e-02, 1.62858201153657823623e-02};
    double w, s1, s2, z;
    int32_t ix, hx, id;
    (hx = vm_high(x));
    ix = hx & 0x7fffffff;
    if (ix >= 0x44100000) {
        uint32_t low;
        low = vm_low(x);
        if (ix > 0x7ff00000 || (ix == 0x7ff00000 && (low != 0))) return x + x;
        if (hx > 0)
            return atanhi[3] + atanlo[3];
        else
            return -atanhi[3] - atanlo[3];
    }
    if (ix < 0x3fdc0000) {
        if (ix < 0x3e400000) {
            if (1.0e300 + x > 1.0) return x;
        }
        id = -1;
    } else {
        x = fabs(x);
        if (ix < 0x3ff30000) {
            if (ix < 0x3fe60000) {
                id = 0;
                x = (2.0 * x - 1.0) / (2.0 + x);
            } else {
                id = 1;
                x = (x - 1.0) / (x + 1.0);
            }
        } else {
            if (ix < 0x40038000) {
                id = 2;
                x = (x - 1.5) / (1.0 + 1.5 * x);
            } else {
                id = 3;
                x = -1.0 / x;
            }
        }
    }
    z = x * x;
    w = z * z;
    s1 = z * (aT[0] + w * (aT[2] + w * (aT[4] + w * (aT[6] + w * (aT[8] + w * aT[10])))));
    s2 = w * (aT[1] + w * (aT[3] + w * (aT[5] + w * (aT[7] + w * aT[9]))));
    if (id < 0)
        return x - x * (s1 + s2);
    else {
        z = atanhi[id] - ((x * (s1 + s2) - atanlo[id]) - x);
        return (hx < 0) ? -z : z;
    }
}

static double vm_atan2(double y, double x) {
    double z;
    int32_t k, m, hx, hy, ix, iy;
    uint32_t lx, ly;
    (hx = (int32_t)vm_high(x), lx = vm_low(x));
    ix = hx & 0x7fffffff;
    (hy = (int32_t)vm_high(y), ly = vm_low(y));
    iy = hy & 0x7fffffff;
    if (((ix | ((lx | -lx) >> 31)) > 0x7ff00000) || ((iy | ((ly | -ly) >> 31)) > 0x7ff00000)) return x + y;
    if (hx == 0x3ff00000 && lx == 0) return vm_atan(y);
    m = ((hy >> 31) & 1) | ((hx >> 30) & 2);

    if ((iy | ly) == 0) {
        switch (m) {
            case 0:
            case 1:
                return y;
            case 2:
                return 3.1415926535897931160E+00 + 1.0e-300;
            case 3:
                return -3.1415926535897931160E+00 - 1.0e-300;
        }
    }
    if ((ix | lx) == 0) return (hy < 0) ? -1.5707963267948965580E+00 - 1.0e-300 : 1.5707963267948965580E+00 + 1.0e-300;

    if (ix == 0x7ff00000) {
        if (iy == 0x7ff00000) {
            switch (m) {
                case 0:
                    return 7.8539816339744827900E-01 + 1.0e-300;
                case 1:
                    return -7.8539816339744827900E-01 - 1.0e-300;
                case 2:
                    return 3.0 * 7.8539816339744827900E-01 + 1.0e-300;
                case 3:
                    return -3.0 * 7.8539816339744827900E-01 - 1.0e-300;
            }
        } else {
            switch (m) {
                case 0:
                    return 0.0;
                case 1:
                    return -0.0;
                case 2:
                    return 3.1415926535897931160E+00 + 1.0e-300;
                case 3:
                    return -3.1415926535897931160E+00 - 1.0e-300;
            }
        }
    }
    if (iy == 0x7ff00000)
        return (hy < 0) ? -1.5707963267948965580E+00 - 1.0e-300 : 1.5707963267948965580E+00 + 1.0e-300;

    k = (iy - ix) >> 20;
    if (k > 60) {
        z = 1.5707963267948965580E+00 + 0.5 * 1.2246467991473531772E-16;
        m &= 1;
    } else if (hx < 0 && k < -60)
        z = 0.0;
    else
        z = vm_atan(fabs(y / x));
    switch (m) {
        case 0:
            return z;
        case 1:
            return -z;
        case 2:
            return 3.1415926535897931160E+00 - (z - 1.2246467991473531772E-16);
        default:
            return (z - 1.2246467991473531772E-16) - 3.1415926535897931160E+00;
    }
}

static double vm_log(double x) {
    double hfsq, f, s, z, R, w, t1, t2, dk;
    int32_t k, hx, i, j;
    uint32_t lx;
    (hx = (int32_t)vm_high(x), lx = vm_low(x));
    k = 0;
    if (hx < 0x00100000) {
        if (((hx & 0x7fffffff) | lx) == 0) return -1.80143985094819840000e+16 / 0.0;
        if (hx < 0) return (x - x) / 0.0;
        k -= 54;
        x *= 1.80143985094819840000e+16;
        (hx = vm_high(x));
    }
    if (hx >= 0x7ff00000) return x + x;
    k += (hx >> 20) - 1023;
    hx &= 0x000fffff;
    i = (hx + 0x95f64) & 0x100000;
    x = vm_with_high(x, (uint32_t)(hx | (i ^ 0x3ff00000)));
    k += (i >> 20);
    f = x - 1.0;
    if ((0x000fffff & (2 + hx)) < 3) {
        if (f == 0.0) {
            if (k == 0) {
                return 0.0;
            } else {
                dk = (double)k;
                return dk * 6.93147180369123816490e-01 + dk * 1.90821492927058770002e-10;
            }
        }
        R = f * f * (0.5 - 0.33333333333333333 * f);
        if (k == 0)
            return f - R;
        else {
            dk = (double)k;
            return dk * 6.93147180369123816490e-01 - ((R - dk * 1.90821492927058770002e-10) - f);
        }
    }
    s = f / (2.0 + f);
    dk = (double)k;
    z = s * s;
    i = hx - 0x6147a;
    w = z * z;
    j = 0x6b851 - hx;
    t1 = w * (3.999999999940941908e-01 + w * (2.222219843214978396e-01 + w * 1.531383769920937332e-01));
    t2 = z * (6.666666666666735130e-01 +
              w * (2.857142874366239149e-01 + w * (1.818357216161805012e-01 + w * 1.479819860511658591e-01)));
    i |= j;
    R = t2 + t1;
    if (i > 0) {
        hfsq = 0.5 * f * f;
        if (k == 0)
            return f - (hfsq - s * (hfsq + R));
        else
            return dk * 6.93147180369123816490e-01 - ((hfsq - (s * (hfsq + R) + dk * 1.90821492927058770002e-10)) - f);
    } else {
        if (k == 0)
            return f - s * (f - R);
        else
            return dk * 6.93147180369123816490e-01 - ((s * (f - R) - dk * 1.90821492927058770002e-10) - f);
    }
}

static double vm_pow(double x, double y) {
    static const double bp[] = {1.0, 1.5}, dp_h[] = {0.0, 5.84962487220764160156e-01},
                        dp_l[] = {0.0, 1.35003920212974897128e-08};
    double z, ax, z_h, z_l, p_h, p_l;
    double y1, t1, t2, r, s, t, u, v, w;
    int32_t i, j, k, yisint, n;
    int32_t hx, hy, ix, iy;
    uint32_t lx, ly;
    (hx = (int32_t)vm_high(x), lx = vm_low(x));
    (hy = (int32_t)vm_high(y), ly = vm_low(y));
    ix = hx & 0x7fffffff;
    iy = hy & 0x7fffffff;

    if ((iy | ly) == 0) return 1.0;

    if (hx == 0x3ff00000 && lx == 0) return 1.0;

    if (ix > 0x7ff00000 || ((ix == 0x7ff00000) && (lx != 0)) || iy > 0x7ff00000 || ((iy == 0x7ff00000) && (ly != 0)))
        return x + y;

    yisint = 0;
    if (hx < 0) {
        if (iy >= 0x43400000)
            yisint = 2;
        else if (iy >= 0x3ff00000) {
            k = (iy >> 20) - 0x3ff;
            if (k > 20) {
                j = ly >> (52 - k);
                if (((uint32_t)j << (52 - k)) == ly) yisint = 2 - (j & 1);
            } else if (ly == 0) {
                j = iy >> (20 - k);
                if ((j << (20 - k)) == iy) yisint = 2 - (j & 1);
            }
        }
    }

    if (ly == 0) {
        if (iy == 0x7ff00000) {
            if (((ix - 0x3ff00000) | lx) == 0)
                return 1.0;
            else if (ix >= 0x3ff00000)
                return (hy >= 0) ? y : 0.0;
            else
                return (hy < 0) ? -y : 0.0;
        }
        if (iy == 0x3ff00000) {
            if (hy < 0)
                return 1.0 / x;
            else
                return x;
        }
        if (hy == 0x40000000) return x * x;
        if (hy == 0x3fe00000) {
            if (hx >= 0) return sqrt(x);
        }
    }
    ax = fabs(x);
    if (lx == 0) {
        if (ix == 0x7ff00000 || ix == 0 || ix == 0x3ff00000) {
            z = ax;
            if (hy < 0) z = 1.0 / z;
            if (hx < 0) {
                if (((ix - 0x3ff00000) | yisint) == 0) {
                    z = (z - z) / (z - z);
                } else if (yisint == 1)
                    z = -z;
            }
            return z;
        }
    }

    n = ((uint32_t)hx >> 31) - 1;

    if ((n | yisint) == 0) return (x - x) / (x - x);
    s = 1.0;
    if ((n | (yisint - 1)) == 0) s = -1.0;

    if (iy > 0x41e00000) {
        if (iy > 0x43f00000) {
            if (ix <= 0x3fefffff) return (hy < 0) ? 1.0e300 * 1.0e300 : 1.0e-300 * 1.0e-300;
            if (ix >= 0x3ff00000) return (hy > 0) ? 1.0e300 * 1.0e300 : 1.0e-300 * 1.0e-300;
        }
        if (ix < 0x3fefffff) return (hy < 0) ? s * 1.0e300 * 1.0e300 : s * 1.0e-300 * 1.0e-300;
        if (ix > 0x3ff00000) return (hy > 0) ? s * 1.0e300 * 1.0e300 : s * 1.0e-300 * 1.0e-300;
        t = ax - 1.0;
        w = (t * t) * (0.5 - t * (3.3333333333333331e-01 - t * 0.25));
        u = 1.44269502162933349609e+00 * t;
        v = t * 1.92596299112661746887e-08 - w * 1.44269504088896338700e+00;
        t1 = u + v;
        t1 = vm_cut(t1);
        t2 = v - (t1 - u);
    } else {
        double ss, s2, s_h, s_l, t_h, t_l;
        n = 0;
        if (ix < 0x00100000) {
            ax *= 9007199254740992.0;
            n -= 53;
            (ix = vm_high(ax));
        }
        n += ((ix) >> 20) - 0x3ff;
        j = ix & 0x000fffff;
        ix = j | 0x3ff00000;
        if (j <= 0x3988E)
            k = 0;
        else if (j < 0xBB67A)
            k = 1;
        else {
            k = 0;
            n += 1;
            ix -= 0x00100000;
        }
        ax = vm_with_high(ax, (uint32_t)(ix));

        u = ax - bp[k];
        v = 1.0 / (ax + bp[k]);
        ss = u * v;
        s_h = ss;
        s_h = vm_cut(s_h);
        t_h = 0.0;
        t_h = vm_with_high(t_h, (uint32_t)(((ix >> 1) | 0x20000000) + 0x00080000 + (k << 18)));
        t_l = ax - (t_h - bp[k]);
        s_l = v * ((u - s_h * t_h) - s_h * t_l);
        s2 = ss * ss;
        r = s2 * s2 *
            (5.99999999999994648725e-01 +
             s2 * (4.28571428578550184252e-01 +
                   s2 * (3.33333329818377432918e-01 +
                         s2 * (2.72728123808534006489e-01 +
                               s2 * (2.30660745775561754067e-01 + s2 * 2.06975017800338417784e-01)))));
        r += s_l * (s_h + ss);
        s2 = s_h * s_h;
        t_h = 3 + s2 + r;
        t_h = vm_cut(t_h);
        t_l = r - ((t_h - 3) - s2);
        u = s_h * t_h;
        v = s_l * t_h + t_l * ss;
        p_h = u + v;
        p_h = vm_cut(p_h);
        p_l = v - (p_h - u);
        z_h = 9.61796700954437255859e-01 * p_h;
        z_l = -7.02846165095275826516e-09 * p_h + p_l * 9.61796693925975554329e-01 + dp_l[k];
        t = n;
        t1 = (((z_h + z_l) + dp_h[k]) + t);
        t1 = vm_cut(t1);
        t2 = z_l - (((t1 - t) - dp_h[k]) - z_h);
    }

    y1 = y;
    y1 = vm_cut(y1);
    p_l = (y - y1) * t1 + y * t2;
    p_h = y1 * t1;
    z = p_l + p_h;
    (j = (int32_t)vm_high(z), i = vm_low(z));
    if (j >= 0x40900000) {
        if (((j - 0x40900000) | i) != 0)
            return s * 1.0e300 * 1.0e300;
        else {
            if (p_l + 8.0085662595372944372e-0017 > z - p_h) return s * 1.0e300 * 1.0e300;
        }
    } else if ((j & 0x7fffffff) >= 0x4090cc00) {
        if (((j - 0xc090cc00) | i) != 0)
            return s * 1.0e-300 * 1.0e-300;
        else {
            if (p_l <= z - p_h) return s * 1.0e-300 * 1.0e-300;
        }
    }
    i = j & 0x7fffffff;
    k = (i >> 20) - 0x3ff;
    n = 0;
    if (i > 0x3fe00000) {
        n = j + (0x00100000 >> (k + 1));
        k = ((n & 0x7fffffff) >> 20) - 0x3ff;
        t = 0.0;
        t = vm_with_high(t, (uint32_t)(n & ~(0x000fffff >> k)));
        n = ((n & 0x000fffff) | 0x00100000) >> (20 - k);
        if (j < 0) n = -n;
        p_h -= t;
    }
    t = p_l + p_h;
    t = vm_cut(t);
    u = t * 6.93147182464599609375e-01;
    v = (p_l - (t - p_h)) * 6.93147180559945286227e-01 + t * -1.90465429995776804525e-09;
    z = u + v;
    w = v - (z - u);
    t = z * z;
    t1 = z - t * (1.66666666666666019037e-01 +
                  t * (-2.77777777770155933842e-03 +
                       t * (6.61375632143793436117e-05 +
                            t * (-1.65339022054652515390e-06 + t * 4.13813679705723846039e-08))));
    r = (z * t1) / (t1 - 2.0) - (w + z * w);
    z = 1.0 - (r - z);
    (j = vm_high(z));
    j += (int32_t)((uint32_t)n << 20);
    if ((j >> 20) <= 0)
        z = vm_scale(z, n);
    else
        z = vm_with_high(z, (uint32_t)(j));
    return s * z;
}
