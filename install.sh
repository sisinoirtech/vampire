#!/bin/sh
# Instala Vampire en Linux o macOS / Installs Vampire on Linux or macOS:
#
#   curl -fsSL https://raw.githubusercontent.com/sisinoirtech/vampire/main/install.sh | sh
#
# Todo queda en ~/.vampire. Para quitarlo basta con borrar esa carpeta.
# Everything goes into ~/.vampire. To uninstall, delete that folder.
set -eu

main() {
    from="${VAMPIRE_FROM:-https://github.com/sisinoirtech/vampire/releases/latest/download}"
    home="${VAMPIRE_HOME:-$HOME/.vampire}"

    case "$(uname -s)" in
        Linux) os=linux ;;
        Darwin) os=macos ;;
        *) stop "este instalador es para Linux y macOS; en Windows usa install.ps1" ;;
    esac
    case "$(uname -m)" in
        x86_64 | amd64) cpu=x64 ;;
        aarch64 | arm64) cpu=arm64 ;;
        *) stop "no hay una versión lista para $(uname -m)" ;;
    esac
    # Una terminal de Intel en una Mac con chip de Apple.
    if [ "$os-$cpu" = macos-x64 ] && [ "$(sysctl -n sysctl.proc_translated 2>/dev/null || echo 0)" = 1 ]; then cpu=arm64; fi

    file="vampire-$os-$cpu.tar.gz"
    work=$(mktemp -d)
    trap 'rm -rf "$work"' EXIT
    echo "Bajando Vampire para $os-$cpu..."
    get "$from/$file" "$work/$file"
    get "$from/SHA256SUMS" "$work/SHA256SUMS"
    want=$(awk -v f="$file" '$2 == f || $2 == "*" f { print $1 }' "$work/SHA256SUMS")
    if command -v sha256sum >/dev/null; then have=$(sha256sum "$work/$file"); else have=$(shasum -a 256 "$work/$file"); fi
    [ -n "$want" ] && [ "$want" = "${have%% *}" ] || stop "lo que llegó no es lo esperado; prueba otra vez"

    mkdir -p "$home"
    tar -xzf "$work/$file" -C "$home"
    PATH="$home/bin:$PATH"

    # En los demás equipos hace falta un compilador de C: si no hay, trae uno.
    if [ "$os-$cpu" = linux-x64 ]; then
        :
    elif ! command -v cc >/dev/null && ! command -v gcc >/dev/null && ! command -v clang >/dev/null; then
        "$home/bin/vampire" setup
    elif [ "$os" = macos ]; then
        # En una Mac nueva `cc` existe, pero solo sirve para ofrecer instalarlo.
        xcode-select -p >/dev/null 2>&1 || CC= "$home/bin/vampire" setup
    fi

    line="export PATH=\"$home/bin:\$PATH\""
    for f in "$HOME/.profile" "$HOME/.bashrc" "$HOME/.zshrc"; do
        # .profile siempre; los otros, si ya existen.
        if [ -e "$f" ] || [ "$f" = "$HOME/.profile" ] || { [ "$os" = macos ] && [ "$f" = "$HOME/.zshrc" ]; }; then
            grep -qsF "$line" "$f" || printf '\n%s\n' "$line" >> "$f"
        fi
    done

    echo
    "$home/bin/vampire" --version
    echo "Listo. Abre otra terminal y prueba:"
    echo
    echo "    vampire new juego && cd juego && vampire live"
}

get() {
    case "$1" in /*) cp "$1" "$2"; return ;; esac
    if command -v curl >/dev/null; then
        curl -fsSL --retry 3 -o "$2" "$1" || stop "no se pudo bajar $1"
    elif command -v wget >/dev/null; then
        wget -qO "$2" "$1" || stop "no se pudo bajar $1"
    else
        stop "hace falta curl o wget"
    fi
}

stop() {
    echo "error: $1" >&2
    exit 1
}

main
