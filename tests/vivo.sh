#!/bin/sh
# Cambia un programa mientras está abierto: cada cambio tiene que verse sin cerrarlo.
#
#   sh tests/vivo.sh ./vampire
set -eu
tool=$(cd "$(dirname "$1")" && pwd)/$(basename "$1")
work=$(mktemp -d)
cd "$work"
cat > main.vamp <<'FIN'
---
use time
---
let TASA = 1
let LISTA = [TASA, 2]
fn saludo(n: int) -> text { return "uno {n} {LISTA}" }
molly {
    var n = 0
    let f = (x: int) => "f{x}"
    while true {
        n += 1
        print("{saludo(1)} {f(2)} vivo {n}")
        time.wait(0.01)
    }
}
FIN
"$tool" live main.vamp > salida 2> avisos &
live=$!
trap 'kill $live 2>/dev/null || true' EXIT

# Espera a que lo último que escribió contenga un texto.
see() {
    for i in $(seq 1 100); do
        if tail -n 3 salida | grep -qF "$1"; then return 0; fi
        sleep 0.1
    done
    echo "no apareció: $1"
    cat avisos
    tail -n 3 salida
    exit 1
}

change() {
    sed "s/$1/$2/" main.vamp > otro
    cat otro > main.vamp
}

see "uno 1 [1, 2] f2"
change '"uno ' '"dos '
see "dos 1 [1, 2] f2"
change 'TASA = 1' 'TASA = 7'
see "dos 1 [7, 2] f2"
change '"f{x}"' '"g{x + 1}"'
change 'fn saludo(n: int) -> text { return "dos' 'fn mas(n: int) -> int { return n * 10 }\
fn saludo(n: int) -> text { return "tres {mas(n)}'
see "tres 10 1 [7, 2]"
if grep -q "abierto de nuevo" avisos; then
    cat avisos
    exit 1
fi
# Sigue contando: nunca se cerró.
n=$(tail -n 2 salida | head -n 1 | sed 's/.*vivo //')
if [ "$n" -lt 5 ]; then
    echo "se abrió de nuevo: va por $n"
    exit 1
fi
# Y se cierra con la herramienta.
kill -9 $live
sleep 1
a=$(wc -c < salida)
sleep 0.5
if [ "$a" != "$(wc -c < salida)" ]; then
    echo "el programa siguió abierto"
    exit 1
fi
echo "en vivo: $(grep -c aplicado avisos) cambios, $(sed -n 's/^Cambio aplicado en \([^:]*\):.*/\1/p' avisos | tr '\n' ' ')"
