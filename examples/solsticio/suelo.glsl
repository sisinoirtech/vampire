void surface(inout Surface s) {
    // Los colores del terreno dicen cuánto hay de cada suelo: rojo tierra, verde bosque.
    vec3 w = sqrt(s.color);
    vec2 p = place.xz;
    float m = fbm(p * 0.13);
    vec3 a = mix(texture2D(extra, p * 0.105).rgb, texture2D(extra, vec2(p.y, -p.x) * 0.061 + 0.3).rgb, smoothstep(0.35, 0.65, m));
    float campo = fbm(p * 0.045 + 7.0);
    a = mix(a, vec3(dot(a, vec3(0.34))) * vec3(1.22, 1.08, 0.62), 0.2 + 0.5 * smoothstep(0.42, 0.72, campo)) * 1.12;
    vec3 t = mix(texture2D(extra1, p * 0.115).rgb, texture2D(extra1, vec2(-p.y, p.x) * 0.052).rgb, smoothstep(0.4, 0.6, fbm(p * 0.2 + 3.0)));
    vec3 b = mix(texture2D(extra2, p * 0.15).rgb, texture2D(extra2, vec2(p.y, -p.x) * 0.083).rgb, smoothstep(0.4, 0.6, fbm(p * 0.17 + 9.0)));
    float borde = (fbm(p * 1.6) - 0.5) * 0.35;
    float h = dot(t, vec3(0.333)) - dot(a, vec3(0.333));
    vec3 c = mix(a, b, smoothstep(0.38, 0.66, w.g + borde));
    c = mix(c, t, smoothstep(0.36, 0.64, w.r + h * 0.5 + borde));
    c *= 0.84 + 0.34 * fbm(p * 0.09 + 20.0);
    // Las nubes que pasan dejan su sombra.
    float nube = smoothstep(0.50, 0.68, fbm(p * 0.021 + vec2(time * 0.012, time * 0.005)));
    c *= 1.0 - 0.26 * nube;
    s.color = c * c;
    s.rough = 1.0;
}
