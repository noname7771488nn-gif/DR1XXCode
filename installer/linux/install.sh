#!/usr/bin/env bash
# DR1XXCode — установщик для Linux.
#
# По умолчанию ставит приложение для текущего пользователя (без root):
#   бинарник  -> ~/.local/opt/DR1XXCode/DR1XXCode
#   команда   -> ~/.local/bin/dr1xxcode
#   ярлык     -> ~/.local/share/applications/dr1xxcode.desktop
#   иконка    -> ~/.local/share/icons/hicolor/256x256/apps/dr1xxcode.png
#
# Параметры:
#   --silent        тихий режим (лог в /tmp/DR1XXCode-install.log), без вопросов
#   --update        обновление поверх установленной копии + перезапуск
#   --no-launch     не запускать приложение после установки
#   --system        системная установка в /opt/DR1XXCode (через sudo)
#   --prefix DIR    свой каталог установки
#   -h, --help      эта справка
set -euo pipefail

APP_NAME="DR1XXCode"
VERSION="1.1.0"
SRC_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"

SILENT=0
UPDATE=0
LAUNCH=1
SYSTEM=0
PREFIX=""

while [ $# -gt 0 ]; do
    case "$1" in
        --silent) SILENT=1 ;;
        --update) UPDATE=1 ;;
        --no-launch) LAUNCH=0 ;;
        --system) SYSTEM=1 ;;
        --prefix)
            shift
            PREFIX="${1:-}"
            ;;
        --prefix=*) PREFIX="${1#*=}" ;;
        -h|--help)
            sed -n '2,16p' "$0" | sed 's/^# \{0,1\}//'
            exit 0
            ;;
        *)
            echo "Неизвестный параметр: $1 (см. --help)" >&2
            exit 2
            ;;
    esac
    shift
done

if [ "$SILENT" = 1 ]; then
    LOG="${TMPDIR:-/tmp}/DR1XXCode-install.log"
    exec >>"$LOG" 2>&1
    echo "=== DR1XXCode $VERSION install $(date '+%Y-%m-%d %H:%M:%S') ==="
fi

if [ "$SYSTEM" = 1 ]; then
    : "${PREFIX:=/opt/DR1XXCode}"
    BIN_DIR="/usr/local/bin"
    APP_DIR="/usr/share/applications"
    ICON_ROOT="/usr/share/icons/hicolor"
    if [ "$(id -u)" -eq 0 ]; then SUDO=""; else SUDO="sudo"; fi
else
    : "${PREFIX:=$HOME/.local/opt/DR1XXCode}"
    BIN_DIR="$HOME/.local/bin"
    APP_DIR="$HOME/.local/share/applications"
    ICON_ROOT="$HOME/.local/share/icons/hicolor"
    SUDO=""
fi
ICON_DIR="$ICON_ROOT/256x256/apps"

# --- locate or build the binary -------------------------------------------
BIN=""
for cand in "$SRC_DIR/DR1XXCode" "$SRC_DIR/DR1XXCode-linux-x86_64" "$SRC_DIR/DR1XXCode-linux-aarch64"; do
    if [ -f "$cand" ] && [ -x "$cand" ]; then
        BIN="$cand"
        break
    fi
done

if [ -z "$BIN" ]; then
    SRC_ROOT=""
    if [ -f "$SRC_DIR/source/Cargo.toml" ]; then
        SRC_ROOT="$SRC_DIR/source"
    elif [ -f "$SRC_DIR/Cargo.toml" ]; then
        SRC_ROOT="$SRC_DIR"
    fi
    if [ -z "$SRC_ROOT" ]; then
        echo "Ошибка: рядом со скриптом нет собранного DR1XXCode и нет исходников для сборки." >&2
        exit 1
    fi
    export PATH="$HOME/.cargo/bin:$PATH"
    if ! command -v cargo >/dev/null 2>&1; then
        echo "Rust/cargo не найден — устанавливаю rustup (минимальный профиль)…"
        if command -v curl >/dev/null 2>&1; then
            curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y --profile minimal --default-toolchain stable
            export PATH="$HOME/.cargo/bin:$PATH"
        else
            echo "Ошибка: нужен cargo (https://rustup.rs) или curl для его установки." >&2
            exit 1
        fi
    fi
    echo "Сборка DR1XXCode из исходников (cargo build --release)…"
    ( cd "$SRC_ROOT" && cargo build --release )
    BIN="$SRC_ROOT/target/release/DR1XXCode"
    if [ ! -f "$BIN" ]; then
        echo "Ошибка: сборка не создала $BIN" >&2
        exit 1
    fi
fi

# --- install ---------------------------------------------------------------
echo "Установка DR1XXCode $VERSION в $PREFIX"
$SUDO mkdir -p "$PREFIX" "$BIN_DIR" "$APP_DIR" "$ICON_DIR"

# Atomic replace: keeps a currently running instance valid until it exits.
TMP_BIN="$PREFIX/.DR1XXCode.new.$$"
$SUDO cp "$BIN" "$TMP_BIN"
$SUDO chmod 755 "$TMP_BIN"
$SUDO mv -f "$TMP_BIN" "$PREFIX/DR1XXCode"

if [ -f "$SRC_DIR/dr1xxcode.png" ]; then
    $SUDO cp "$SRC_DIR/dr1xxcode.png" "$ICON_DIR/dr1xxcode.png"
    $SUDO chmod 644 "$ICON_DIR/dr1xxcode.png"
fi
for f in README.md LICENSE; do
    if [ -f "$SRC_DIR/$f" ]; then
        $SUDO cp "$SRC_DIR/$f" "$PREFIX/$f"
    fi
done
if [ -f "$SRC_DIR/uninstall.sh" ]; then
    $SUDO cp "$SRC_DIR/uninstall.sh" "$PREFIX/uninstall.sh"
    $SUDO chmod 755 "$PREFIX/uninstall.sh"
fi

# CLI symlink
$SUDO ln -sf "$PREFIX/DR1XXCode" "$BIN_DIR/dr1xxcode"

# Desktop entry
DESKTOP="$APP_DIR/dr1xxcode.desktop"
$SUDO tee "$DESKTOP" >/dev/null <<EOF
[Desktop Entry]
Type=Application
Name=DR1XXCode
GenericName=Coding Assistant
Comment=Нативный клиент OpenCode: чат, темы, звёздочка, WARP и Shield
Exec="$PREFIX/DR1XXCode" %U
Icon=dr1xxcode
Terminal=false
Categories=Development;Utility;
StartupNotify=true
StartupWMClass=DR1XXCode
EOF
$SUDO chmod 644 "$DESKTOP"

if command -v update-desktop-database >/dev/null 2>&1; then
    $SUDO update-desktop-database "$APP_DIR" >/dev/null 2>&1 || true
fi
if command -v gtk-update-icon-cache >/dev/null 2>&1; then
    $SUDO gtk-update-icon-cache -q -t "$ICON_ROOT" >/dev/null 2>&1 || true
fi

echo "Бинарник: $PREFIX/DR1XXCode"
echo "Команда:  $BIN_DIR/dr1xxcode"
echo "Ярлык:    $DESKTOP"
if [ "$SYSTEM" != 1 ]; then
    case ":$PATH:" in
        *":$BIN_DIR:"*) ;;
        *) echo "Подсказка: добавьте $BIN_DIR в PATH, чтобы запускать командой «dr1xxcode»." ;;
    esac
fi
echo "Движок: установите OpenCode CLI (opencode) в PATH или задайте DR1XXCODE_ENGINE_EXE."

# --- launch ----------------------------------------------------------------
if [ "$LAUNCH" = 1 ]; then
    if [ -n "${DISPLAY:-}" ] || [ -n "${WAYLAND_DISPLAY:-}" ]; then
        if [ "$UPDATE" = 1 ] || [ "$SILENT" = 1 ]; then
            # Let the old instance exit before the new one starts.
            ( sleep 2; nohup "$PREFIX/DR1XXCode" >/dev/null 2>&1 & ) >/dev/null 2>&1 &
        else
            nohup "$PREFIX/DR1XXCode" >/dev/null 2>&1 &
            disown 2>/dev/null || true
        fi
    else
        echo "Графическая сессия не обнаружена — запустите DR1XXCode из меню приложений или: $PREFIX/DR1XXCode"
    fi
fi

echo "Готово! DR1XXCode $VERSION установлен."
