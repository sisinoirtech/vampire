"""Las mismas operaciones que `tests/run/diccionarios_azar.vamp`, en Python."""
d = {}
foto = {}
x = 12345
suma = 0
for i in range(60000):
    x = (x * 1103515245 + 12345) % 2147483648
    k = x // 65536 % 700
    accion = x // 1024 % 10
    if accion < 5:
        d[k] = f"v{i}"
    elif accion < 8:
        v = d.pop(k, None)
        if v is not None:
            suma += len(v)
    elif k in d:
        suma += k + len(d[k])
    if i % 9973 == 0:
        foto = dict(d)
    if i % 20011 == 0:
        d = dict(foto)
orden = 0
for k, v in d.items():
    orden = (orden * 31 + k + len(v)) % 1000000007
print(len(d), suma, orden, len(foto))
print(list(d)[:10])
