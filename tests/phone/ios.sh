#!/bin/sh
# Instala el juego en el iPhone simulado, lo abre y compara lo que escribe.
id=$(xcrun simctl list devices available | grep -m1 -oE "iPhone[^(]*\(([0-9A-F-]{36})" | grep -oE "[0-9A-F-]{36}")
xcrun simctl boot "$id"
xcrun simctl bootstatus "$id" -b > /dev/null
xcrun simctl install "$id" "$(ls -d tests/phone/export/*/*.app)" || exit 1
xcrun simctl launch --console-pty "$id" com.vampire.prueba > salida.txt 2>&1 &
for i in $(seq 90); do
    grep -q "^listo\|^problema" salida.txt && break
    sleep 1
done
sleep 3
xcrun simctl io "$id" screenshot pantalla.png
sh tests/phone/foto.sh
tr -d '\r' < salida.txt | grep -v "^com.vampire.prueba:" > limpia.txt
grep -vE "^[0-9]{4}-|^$" limpia.txt > solo.txt
diff solo.txt tests/phone/esperado.txt || { cat salida.txt; xcrun simctl spawn "$id" log show --last 3m --predicate 'process == "juego"' | tail -60; exit 1; }
