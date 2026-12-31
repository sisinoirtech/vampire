#!/bin/sh
# Instala el juego en el Android simulado, lo abre y compara lo que escribe.
apk=$(ls tests/phone/export/*/*.apk)
adb install -r "$apk" || exit 1
adb logcat -G 16M
# Internet tarda un poco más que el sistema en estar listo.
for i in $(seq 40); do adb shell ping -c 1 -W 2 pypi.org > /dev/null 2>&1 && break; sleep 2; done
adb logcat -c
# Recién encendido, a veces el sistema ignora el primer pedido de abrir.
for vez in 1 2 3; do
    adb shell am start -W -n com.vampire.prueba/vampire.game.Juego
    for i in $(seq 40); do
        adb logcat -d -v raw -s Vampire > salida.txt
        grep -q "^listo\|^problema" salida.txt && break 2
        [ "$i" = 25 ] && ! grep -q "^guardado" salida.txt && break
        sleep 1
    done
done
sleep 3
adb exec-out screencap -p > pantalla.png
adb logcat -d > todo.txt
sh tests/phone/foto.sh
grep -vE "^------|^s_gl|^pixel format|^$" salida.txt | tr -d '\r' > limpia.txt
diff limpia.txt tests/phone/esperado.txt && exit
adb logcat -b crash -d | tail -60
grep -E " Vampire |SDL|vampire| F |AndroidRuntime" todo.txt | head -120
exit 1
