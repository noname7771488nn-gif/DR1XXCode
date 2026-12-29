#!/usr/bin/env bash
# DR1XXCode — удаление из Linux.
#   ./uninstall.sh            удалить программу (настройки остаются)
#   ./uninstall.sh --purge    удалить программу и данные (~/.config/DR1XXCode)
#   ./uninstall.sh --system   удалить системную установку (/opt/DR1XXCode)
set -euo pipefail

PURGE=0
SYSTEM=0
SELF_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
PREFIX=""

while [ $# -gt 0 ]; do
    case "$1" in
        --purge) PURGE=1 ;;
        --system) SYSTEM=1 ;;
        --prefix)
            shift
            PREFIX="${1:-}"
            ;;
        -h|--help)
            sed -n '2,5p' "$0" | sed 's/^# \{0,1\}//'
            exit 0
            ;;
        *)
            echo "Неизвестный параметр: $1" >&2
            exit 2
            ;;
    esac
    shift
done

if [ -z "$PREFIX" ]; then
    if [ -f "$SELF_DIR/DR1XXCode" ] || [ "$(basename "$SELF_DIR")" = "DR1XXCode" ]; then
        PREFIX="$SELF_DIR"
    else
        PREFIX="$HOME/.local/opt/DR1XXCode"
    fi
fi

case "$PREFIX" in
    /opt/*|/usr/*)
        SYSTEM=1
        BIN_DIR="/usr/local/bin"
        APP_DIR="/usr/share/applications"
        ICON_ROOT="/usr/share/icons/hicolor"
        if [ "$(id -u)" -eq 0 ]; then SUDO=""; else SUDO="sudo"; fi
        ;;
    *)
        SYSTEM=0
        BIN_DIR="$HOME/.local/bin"
        APP_DIR="$HOME/.local/share/applications"
        ICON_ROOT="$HOME/.local/share/icons/hicolor"
        SUDO=""
        ;;
esac
ICON_DIR="$ICON_ROOT/256x256/apps"
DESKTOP="$APP_DIR/dr1xxcode.desktop"

echo "Удаление DR1XXCode из $PREFIX"
# Stop a running instance installed from this prefix.
pkill -x DR1XXCode >/dev/null 2>&1 || true

$SUDO rm -f "$BIN_DIR/dr1xxcode"
$SUDO rm -f "$DESKTOP"
$SUDO rm -f "$ICON_DIR/dr1xxcode.png"
$SUDO rm -rf "$PREFIX"

if command -v update-desktop-database >/dev/null 2>&1; then
    $SUDO update-desktop-database "$APP_DIR" >/dev/null 2>&1 || true
fi
if command -v gtk-update-icon-cache >/dev/null 2>&1; then
    $SUDO gtk-update-icon-cache -q -t "$ICON_ROOT" >/dev/null 2>&1 || true
fi

if [ "$PURGE" = 1 ]; then
    DATA_DIR="${XDG_CONFIG_HOME:-$HOME/.config}/DR1XXCode"
    rm -rf "$DATA_DIR"
    echo "Данные удалены: $DATA_DIR"
else
    echo "Настройки оставлены в ${XDG_CONFIG_HOME:-$HOME/.config}/DR1XXCode (удалить: --purge)."
fi

echo "Готово! DR1XXCode удалён."
