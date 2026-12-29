#!/usr/bin/env bash
# DR1XXCode — удаление из macOS.
# Двойной клик в Finder или: ./uninstall.command [--purge] [--silent]
set -uo pipefail

PURGE=0
SILENT=0
for a in "$@"; do
    case "$a" in
        --purge) PURGE=1 ;;
        --silent) SILENT=1 ;;
        -h|--help)
            echo "Использование: uninstall.command [--purge] [--silent]"
            exit 0
            ;;
    esac
done

DIR="$(cd "$(dirname "$0")" && pwd)"
APP=""
for cand in "$DIR/DR1XXCode.app" "$HOME/Applications/DR1XXCode.app" "/Applications/DR1XXCode.app"; do
    if [ -d "$cand" ]; then
        APP="$cand"
        break
    fi
done

if [ -z "$APP" ]; then
    echo "DR1XXCode.app не найден — возможно, он уже удалён."
else
    echo "Удаление: $APP"
    pkill -x DR1XXCode >/dev/null 2>&1 || true
    SUDO=""
    case "$APP" in /Applications/*) [ "$(id -u)" -ne 0 ] && SUDO="sudo" ;; esac
    $SUDO rm -rf "$APP"
    rm -f "$HOME/Applications/DR1XXCode Uninstall.command" "/Applications/DR1XXCode Uninstall.command" 2>/dev/null || true
    [ -L "$HOME/.local/bin/dr1xxcode" ] && rm -f "$HOME/.local/bin/dr1xxcode"
fi

DATA_DIR="${XDG_CONFIG_HOME:-$HOME/.config}/DR1XXCode"
if [ "$PURGE" = 0 ] && [ "$SILENT" = 0 ] && [ -t 0 ]; then
    printf "Удалить настройки и данные (%s)? [y/N] " "$DATA_DIR"
    read -r ANSWER || ANSWER=""
    case "$ANSWER" in y|Y|yes|YES|д|Д|да) PURGE=1 ;; esac
fi
if [ "$PURGE" = 1 ]; then
    rm -rf "$DATA_DIR"
    echo "Данные удалены: $DATA_DIR"
else
    echo "Настройки оставлены в $DATA_DIR (удалить: --purge)."
fi

echo "Готово! DR1XXCode удалён."
