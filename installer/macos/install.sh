#!/usr/bin/env bash
# DR1XXCode — установщик для macOS.
#
# Собирает приложение из исходников (Rust + Xcode Command Line Tools),
# упаковывает в DR1XXCode.app и устанавливает в ~/Applications.
#
# Параметры:
#   --silent        тихий режим (лог в /tmp/DR1XXCode-install.log), без вопросов
#   --update        обновление поверх установленной копии + перезапуск
#   --no-launch     не запускать приложение после установки
#   --system        установить в /Applications (через sudo)
#   --dest DIR      папка для DR1XXCode.app (по умолчанию ~/Applications)
#   -h, --help      эта справка
set -euo pipefail

APP_NAME="DR1XXCode"
VERSION="1.1.0"
SRC_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"

SILENT=0
UPDATE=0
LAUNCH=1
SYSTEM=0
APP_DEST=""

while [ $# -gt 0 ]; do
    case "$1" in
        --silent) SILENT=1 ;;
        --update) UPDATE=1 ;;
        --no-launch) LAUNCH=0 ;;
        --system) SYSTEM=1 ;;
        --dest)
            shift
            APP_DEST="${1:-}"
            ;;
        --dest=*) APP_DEST="${1#*=}" ;;
        -h|--help)
            sed -n '2,12p' "$0" | sed 's/^# \{0,1\}//'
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

if [ "$(uname -s)" != "Darwin" ]; then
    echo "Внимание: этот скрипт предназначен для macOS (обнаружено: $(uname -s))." >&2
fi

if [ "$SYSTEM" = 1 ]; then
    : "${APP_DEST:=/Applications}"
    if [ "$(id -u)" -eq 0 ]; then SUDO=""; else SUDO="sudo"; fi
else
    : "${APP_DEST:=$HOME/Applications}"
    SUDO=""
fi

# --- locate sources --------------------------------------------------------
SRC_ROOT=""
if [ -f "$SRC_DIR/source/Cargo.toml" ]; then
    SRC_ROOT="$SRC_DIR/source"
elif [ -f "$SRC_DIR/Cargo.toml" ]; then
    SRC_ROOT="$SRC_DIR"
fi

if [ -f "$SRC_ROOT/src/updater.rs" ]; then
    DETECTED="$(sed -n 's/^pub const APP_VERSION: &str = "\(.*\)";/\1/p' "$SRC_ROOT/src/updater.rs" | head -1)"
    if [ -n "$DETECTED" ]; then VERSION="$DETECTED"; fi
fi

# --- locate or build the binary -------------------------------------------
BIN=""
for cand in "$SRC_DIR/DR1XXCode" "$SRC_DIR/DR1XXCode-macos-$(uname -m)" "$SRC_DIR/DR1XXCode-macos"; do
    if [ -f "$cand" ] && [ -x "$cand" ]; then
        BIN="$cand"
        break
    fi
done

if [ -z "$BIN" ]; then
    if [ -z "$SRC_ROOT" ]; then
        echo "Ошибка: рядом со скриптом нет DR1XXCode и нет исходников (source/Cargo.toml)." >&2
        exit 1
    fi
    export PATH="$HOME/.cargo/bin:/opt/homebrew/bin:/usr/local/bin:$PATH"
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
    if ! xcode-select -p >/dev/null 2>&1; then
        echo "Ошибка: не установлены Xcode Command Line Tools. Выполните: xcode-select --install" >&2
        exit 1
    fi
    echo "Сборка DR1XXCode $VERSION из исходников (cargo build --release)…"
    ( cd "$SRC_ROOT" && cargo build --release )
    BIN="$SRC_ROOT/target/release/DR1XXCode"
    if [ ! -f "$BIN" ]; then
        echo "Ошибка: сборка не создала $BIN" >&2
        exit 1
    fi
fi

echo "Установка DR1XXCode $VERSION в $APP_DEST/DR1XXCode.app"

# --- build the .app bundle --------------------------------------------------
STAGE="$(mktemp -d "${TMPDIR:-/tmp}/dr1xxcode-app.XXXXXX")"
APP="$STAGE/$APP_NAME.app"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"

cp "$BIN" "$APP/Contents/MacOS/DR1XXCode"
chmod 755 "$APP/Contents/MacOS/DR1XXCode"

ICNS=""
for cand in "$SRC_DIR/DR1XXCode.icns" "$SRC_ROOT/assets/DR1XXCode.icns"; do
    if [ -f "$cand" ]; then ICNS="$cand"; break; fi
done
if [ -n "$ICNS" ]; then
    cp "$ICNS" "$APP/Contents/Resources/DR1XXCode.icns"
fi

for f in README.md LICENSE; do
    if [ -f "$SRC_DIR/$f" ]; then
        cp "$SRC_DIR/$f" "$APP/Contents/Resources/$f"
    elif [ -f "$SRC_ROOT/$f" ]; then
        cp "$SRC_ROOT/$f" "$APP/Contents/Resources/$f"
    fi
done

cat > "$APP/Contents/Info.plist" <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleName</key><string>DR1XXCode</string>
  <key>CFBundleDisplayName</key><string>DR1XXCode</string>
  <key>CFBundleIdentifier</key><string>com.dr1xxcode.desktop</string>
  <key>CFBundleVersion</key><string>${VERSION}</string>
  <key>CFBundleShortVersionString</key><string>${VERSION}</string>
  <key>CFBundleExecutable</key><string>DR1XXCode</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleIconFile</key><string>DR1XXCode</string>
  <key>CFBundleInfoDictionaryVersion</key><string>6.0</string>
  <key>LSMinimumSystemVersion</key><string>10.15</string>
  <key>NSHighResolutionCapable</key><true/>
  <key>LSApplicationCategoryType</key><string>public.app-category.developer-tools</string>
  <key>NSHumanReadableCopyright</key><string>MIT License - github.com/noname7771488nn-gif/DR1XXCode</string>
</dict>
</plist>
EOF
printf 'APPL????' > "$APP/Contents/PkgInfo"

# Ad-hoc signature so Gatekeeper/Apple Silicon accept the locally built app.
if command -v codesign >/dev/null 2>&1; then
    codesign --force --deep --sign - "$APP" >/dev/null 2>&1 || true
fi

# --- install ----------------------------------------------------------------
$SUDO mkdir -p "$APP_DEST"
DEST_APP="$APP_DEST/$APP_NAME.app"
$SUDO rm -rf "$DEST_APP"
$SUDO mv "$APP" "$DEST_APP"
rm -rf "$STAGE"
$SUDO xattr -dr com.apple.quarantine "$DEST_APP" >/dev/null 2>&1 || true

# Uninstaller next to the app: "DR1XXCode Uninstall.command".
if [ -f "$SRC_DIR/uninstall.command" ]; then
    $SUDO cp "$SRC_DIR/uninstall.command" "$APP_DEST/DR1XXCode Uninstall.command"
    $SUDO chmod 755 "$APP_DEST/DR1XXCode Uninstall.command"
fi

# Optional CLI shortcut: ~/.local/bin/dr1xxcode (only if ~/.local/bin exists).
if [ "$SYSTEM" != 1 ] && [ -d "$HOME/.local/bin" ]; then
    ln -sf "$DEST_APP/Contents/MacOS/DR1XXCode" "$HOME/.local/bin/dr1xxcode"
fi

echo "Приложение: $DEST_APP"
if [ "$SYSTEM" != 1 ]; then
    echo "Удаление:   «$APP_DEST/DR1XXCode Uninstall.command» или rm -rf \"$DEST_APP\""
fi
echo "Движок: установите OpenCode CLI (opencode) в PATH или задайте DR1XXCODE_ENGINE_EXE."

# --- launch -----------------------------------------------------------------
if [ "$LAUNCH" = 1 ]; then
    if [ "$UPDATE" = 1 ] || [ "$SILENT" = 1 ]; then
        ( sleep 2; open -n "$DEST_APP" >/dev/null 2>&1 || true ) >/dev/null 2>&1 &
    else
        open "$DEST_APP" >/dev/null 2>&1 || echo "Запустите приложение: open \"$DEST_APP\""
    fi
fi

echo "Готово! DR1XXCode $VERSION установлен в $DEST_APP"
