#!/bin/sh
# Instala el juego en el Android simulado, lo abre y compara lo que escribe.
apk=$(ls tests/phone/export/*/*.apk)
adb install -r "$apk" || exit 1
adb logcat -c
adb shell am start -W -n com.vampire.prueba/vampire.game.Juego
for i in $(seq 90); do
    adb logcat -d -v raw -s Vampire > salida.txt
    grep -q "^listo\|^problema" salida.txt && break
    sleep 1
done
sleep 3
adb exec-out screencap -p > pantalla.png
adb logcat -d > todo.txt
grep -v "^------" salida.txt | tr -d '\r' > limpia.txt
diff limpia.txt tests/phone/esperado.txt || { grep -iE "vampire|SDL|FATAL|DEBUG|libmain" todo.txt | tail -80; exit 1; }
