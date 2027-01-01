void surface(inout Surface s) {
    vec3 w = sqrt(s.color);
    vec2 p = place.xz;
    float m = fbm(p * 0.13);
    vec3 a = mix(texture2D(extra, p * 0.105).rgb, texture2D(extra, vec2(p.y, -p.x) * 0.061 + 0.3).rgb, smoothstep(0.35, 0.65, m));
    float campo = fbm(p * 0.045 + 7.0);
    a = mix(a, vec3(dot(a, vec3(0.34))) * vec3(1.22, 1.08, 0.62), 0.25 + 0.55 * smoothstep(0.42, 0.72, campo));
    vec3 t = texture2D(extra1, p * 0.12).rgb;
    vec3 t2 = texture2D(extra1, vec2(-p.y, p.x) * 0.053).rgb;
    t = mix(t, t2, smoothstep(0.4, 0.6, fbm(p * 0.2 + 3.0)));
    float h = dot(t, vec3(0.333)) - dot(a, vec3(0.333));
    float k = smoothstep(0.36, 0.64, w.r + h * 0.55 + (fbm(p * 1.6) - 0.5) * 0.35);
    vec3 c = mix(a, t, k);
    c = mix(c, t * vec3(0.72, 0.66, 0.5), w.g * 0.75);
    c *= 0.82 + 0.36 * fbm(p * 0.09 + 20.0);
    s.color = c * c;
    s.rough = 1.0;
}
