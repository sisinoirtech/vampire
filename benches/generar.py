"""Escribe un programa Vampire grande y variado, para medir el compilador.

Uso: python3 benches/generar.py 1000000 > /tmp/grande.vamp
"""
import sys

UNIT = """
struct Jugador{i} {{
    nombre: text
    x: float = 0.0
    vida: int = 100

    fn mover(var self, paso: float) {{
        self.x += paso * 2.0
    }}

    fn vivo(self) -> bool {{
        return self.vida > 0 and self.x < 1000.0
    }}
}}

// Recorre los jugadores y calcula un puntaje.
fn puntaje{i}(jugadores: list[Jugador{i}], limite: int) -> int or Error {{
    var total = 0
    for j in jugadores {{
        if j.vivo() {{
            total += j.vida * 3 - len(j.nombre)
        }} elif total > limite {{
            return Error("límite superado: {{total}} de {{limite}}")
        }}
    }}
    return total
}}
"""

lines = int(sys.argv[1]) if len(sys.argv) > 1 else 10000
n = max(1, lines // UNIT.count("\n"))
out = [UNIT.format(i=i) for i in range(n)]
out.append('\nmolly {\n    print(try puntaje0([Jugador0(nombre: "Luna")], 10))\n}\n')
sys.stdout.write("".join(out))
