#!/usr/bin/env bash
# DR1XXCode — установщик для macOS.
#
# Собирает приложение из исходников (Rust + Xcode Command Line Tools),
# упаковывает в DR1XXCode.app и устанавливает в ~/Applications.
# Устанавливает всё нужное для работы: Xcode Command Line Tools (если нет),
# Rust через rustup (если нет), движок OpenCode CLI и wireproxy для WARP Direct;
# движок и wireproxy кладутся внутрь DR1XXCode.app/Contents/Resources.
#
# Параметры:
#   --silent        тихий режим (лог в /tmp/DR1XXCode-install.log), без вопросов
#   --update        обновление поверх установленной копии + перезапуск
#   --no-launch     не запускать приложение после установки
#   --system        установить в /Applications (через sudo)
#   --dest DIR      папка для DR1XXCode.app (по умолчанию ~/Applications)
#   --skip-deps     не ставить Xcode CLT, Rust, движок и wireproxy
#   -h, --help      эта справка
set -euo pipefail

APP_NAME="DR1XXCode"
VERSION="1.0.0-beta"
SRC_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"

SILENT=0
UPDATE=0
LAUNCH=1
SYSTEM=0
SKIP_DEPS=0
APP_DEST=""

usage() {
    sed -n '2,/^set -euo pipefail$/p' "$0" | sed '$d' | sed 's/^# \{0,1\}//'
}

while [ $# -gt 0 ]; do
    case "$1" in
        --silent) SILENT=1 ;;
        --update) UPDATE=1 ;;
        --no-launch) LAUNCH=0 ;;
        --system) SYSTEM=1 ;;
        --skip-deps) SKIP_DEPS=1 ;;
        --dest)
            shift
            APP_DEST="${1:-}"
            ;;
        --dest=*) APP_DEST="${1#*=}" ;;
        -h|--help)
            usage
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
fi
echo "=== DR1XXCode $VERSION install $(date '+%Y-%m-%d %H:%M:%S') ==="

if [ "$(uname -s)" != "Darwin" ]; then
    echo "Внимание: этот скрипт предназначен для macOS (обнаружено: $(uname -s))." >&2
fi

export PATH="$HOME/.cargo/bin:/opt/homebrew/bin:/usr/local/bin:$HOME/.opencode/bin:$HOME/.local/bin:$PATH"

have() { command -v "$1" >/dev/null 2>&1; }
warn() { echo "Предупреждение: $*" >&2; }

if [ "$SYSTEM" = 1 ]; then
    : "${APP_DEST:=/Applications}"
    if [ "$(id -u)" -eq 0 ]; then SUDO=""; else SUDO="sudo"; fi
else
    : "${APP_DEST:=$HOME/Applications}"
    SUDO=""
fi

# --- Xcode Command Line Tools ------------------------------------------------
ensure_xcode_clt() {
    if xcode-select -p >/dev/null 2>&1; then
        echo "Xcode Command Line Tools: $(xcode-select -p 2>/dev/null)"
        return 0
    fi
    echo "Xcode Command Line Tools не найдены — устанавливаю…"
    local marker="/tmp/.com.apple.dt.CommandLineTools.installondemand.in-progress"
    touch "$marker" 2>/dev/null || true
    local label=""
    label="$(softwareupdate -l 2>/dev/null | grep -E 'Command Line Tools' | sed -n 's/.*Label: //p' | sort -V | tail -n 1)"
    rm -f "$marker" 2>/dev/null || true
    if [ -n "$label" ]; then
        echo "Установка «$label» через softwareupdate…"
        softwareupdate -i "$label" --verbose || true
    fi
    if xcode-select -p >/dev/null 2>&1; then
        echo "Xcode Command Line Tools установлены: $(xcode-select -p 2>/dev/null)"
        return 0
    fi
    if [ "$SILENT" != 1 ]; then
        echo "Запускаю установку Xcode Command Line Tools (подтвердите в окне системы)…"
        xcode-select --install || true
    fi
    if xcode-select -p >/dev/null 2>&1; then
        return 0
    fi
    warn "Xcode Command Line Tools не установлены — выполните: xcode-select --install"
    return 1
}

# --- Rust (rustup, minimal stable, per-user) ---------------------------------
ensure_rust() {
    if have cargo && have rustc; then
        echo "Rust: $(cargo --version 2>/dev/null || echo установлен)"
        return 0
    fi
    echo "Rust не найден — устанавливаю rustup (минимальный профиль, stable)…"
    if have curl; then
        if curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y --profile minimal --default-toolchain stable; then :; fi
    elif have wget; then
        if wget -qO- https://sh.rustup.rs | sh -s -- -y --profile minimal --default-toolchain stable; then :; fi
    else
        warn "нет curl/wget — Rust установить нельзя"
        return 1
    fi
    export PATH="$HOME/.cargo/bin:$PATH"
    hash -r >/dev/null 2>&1 || true
    if have cargo && have rustc; then
        echo "Rust установлен: $($HOME/.cargo/bin/cargo --version 2>/dev/null || echo ok)"
        return 0
    fi
    warn "не удалось установить Rust через rustup (нужен интернет; вручную: https://rustup.rs)"
    return 1
}

# --- OpenCode CLI engine -----------------------------------------------------
find_engine() {
    local name cand
    for name in opencode-cli opencode; do
        if have "$name"; then command -v "$name"; return 0; fi
    done
    for cand in \
        "$HOME/.opencode/bin/opencode" "$HOME/.opencode/bin/opencode-cli" \
        "$HOME/.local/bin/opencode" "$HOME/.local/bin/opencode-cli" \
        "$HOME/.bun/bin/opencode" "$HOME/.npm-global/bin/opencode" \
        /opt/homebrew/bin/opencode /usr/local/bin/opencode; do
        if [ -x "$cand" ]; then echo "$cand"; return 0; fi
    done
    return 1
}

ensure_engine() {
    [ "$SKIP_DEPS" = 1 ] && return 0
    local e=""
    if e="$(find_engine)"; then
        echo "Движок OpenCode: $e"
        return 0
    fi
    echo "Движок OpenCode CLI не найден — устанавливаю через официальный установщик…"
    if have curl; then
        curl -fsSL https://opencode.ai/install | bash -s -- --no-modify-path >/dev/null 2>&1 || true
    elif have wget; then
        wget -qO- https://opencode.ai/install | bash -s -- --no-modify-path >/dev/null 2>&1 || true
    fi
    export PATH="$HOME/.opencode/bin:$PATH"
    hash -r >/dev/null 2>&1 || true
    if ! e="$(find_engine)"; then
        if have npm; then
            echo "Пробую установить OpenCode CLI через npm…"
            npm install -g opencode-ai >/dev/null 2>&1 || true
            hash -r >/dev/null 2>&1 || true
        elif have brew; then
            echo "Пробую установить OpenCode CLI через Homebrew…"
            brew install sst/tap/opencode >/dev/null 2>&1 || brew install opencode >/dev/null 2>&1 || true
            hash -r >/dev/null 2>&1 || true
        fi
    fi
    if e="$(find_engine)"; then
        echo "Движок OpenCode установлен: $e"
        return 0
    fi
    warn "OpenCode CLI не установлен автоматически (проверьте интернет). Вручную: curl -fsSL https://opencode.ai/install | bash"
    return 0
}

# --- wireproxy (Cloudflare WARP Direct) --------------------------------------
ensure_wireproxy() {
    [ "$SKIP_DEPS" = 1 ] && return 0
    local dest="$HOME/.local/bin/wireproxy"
    if [ -x "$dest" ]; then
        echo "wireproxy: $dest"
        return 0
    fi
    local url="https://github.com/windtf/wireproxy/releases/latest/download/wireproxy_darwin_all.tar.gz"
    local tmp=""
    tmp="$(mktemp -d "${TMPDIR:-/tmp}/drx-wireproxy.XXXXXX")"
    local ok=0
    if have curl; then
        curl -fsSL "$url" -o "$tmp/wp.tgz" >/dev/null 2>&1 && ok=1
    elif have wget; then
        wget -qO "$tmp/wp.tgz" "$url" >/dev/null 2>&1 && ok=1
    fi
    if [ "$ok" = 1 ] && tar -xzf "$tmp/wp.tgz" -C "$tmp" >/dev/null 2>&1; then
        local wp=""
        wp="$(find "$tmp" -type f -name wireproxy 2>/dev/null | head -n 1)"
        if [ -n "$wp" ]; then
            mkdir -p "$HOME/.local/bin"
            cp "$wp" "$dest"
            chmod 755 "$dest"
            rm -rf "$tmp"
            echo "wireproxy установлен: $dest"
            return 0
        fi
    fi
    rm -rf "$tmp"
    warn "wireproxy не установлен автоматически (WARP Direct недоступен; можно задать DR1XXCODE_WIREPROXY_BIN)"
    return 0
}

# --- locate sources ----------------------------------------------------------
SRC_ROOT=""
if [ -f "$SRC_DIR/source/Cargo.toml" ]; then
    SRC_ROOT="$SRC_DIR/source"
elif [ -f "$SRC_DIR/Cargo.toml" ]; then
    SRC_ROOT="$SRC_DIR"
fi

if [ -n "$SRC_ROOT" ] && [ -f "$SRC_ROOT/src/updater.rs" ]; then
    DETECTED="$(sed -n 's/^pub const APP_VERSION: &str = "\(.*\)";/\1/p' "$SRC_ROOT/src/updater.rs" | head -1)"
    if [ -n "$DETECTED" ]; then VERSION="$DETECTED"; fi
fi

# --- locate or build the binary ----------------------------------------------
BIN=""
for cand in "$SRC_DIR/DR1XXCode" "$SRC_DIR/DR1XXCode-macos-$(uname -m)" "$SRC_DIR/DR1XXCode-macos"; do
    if [ -f "$cand" ] && [ -x "$cand" ]; then
        BIN="$cand"
        break
    fi
done

NEED_BUILD=0
if [ -z "$BIN" ]; then
    if [ -z "$SRC_ROOT" ]; then
        echo "Ошибка: рядом со скриптом нет DR1XXCode и нет исходников (source/Cargo.toml)." >&2
        exit 1
    fi
    NEED_BUILD=1
fi

# --- dependencies: Xcode CLT, Rust, engine, wireproxy -----------------------
if [ "$SKIP_DEPS" = 1 ]; then
    if [ "$NEED_BUILD" = 1 ]; then
        if ! have cargo; then
            echo "Ошибка: для сборки из исходников нужен Rust (https://rustup.rs)." >&2
            exit 1
        fi
        if ! xcode-select -p >/dev/null 2>&1; then
            echo "Ошибка: для сборки из исходников нужны Xcode Command Line Tools (xcode-select --install)." >&2
            exit 1
        fi
    fi
else
    if ! ensure_xcode_clt; then
        if [ "$NEED_BUILD" = 1 ]; then
            echo "Ошибка: без Xcode Command Line Tools сборка DR1XXCode невозможна." >&2
            exit 1
        fi
    fi
    if ! ensure_rust; then
        if [ "$NEED_BUILD" = 1 ]; then
            echo "Ошибка: без Rust сборка DR1XXCode невозможна." >&2
            exit 1
        fi
    fi
fi

if [ "$NEED_BUILD" = 1 ]; then
    echo "Сборка DR1XXCode $VERSION из исходников (cargo build --release)…"
    ( cd "$SRC_ROOT" && cargo build --release )
    BIN="$SRC_ROOT/target/release/DR1XXCode"
    if [ ! -f "$BIN" ]; then
        echo "Ошибка: сборка не создала $BIN" >&2
        exit 1
    fi
fi

ensure_engine || true
ensure_wireproxy || true
ENGINE_BIN="$(find_engine 2>/dev/null || true)"
WIREPROXY_BIN=""
for cand in "$HOME/.local/bin/wireproxy" "$(command -v wireproxy 2>/dev/null || true)"; do
    if [ -n "$cand" ] && [ -x "$cand" ]; then WIREPROXY_BIN="$cand"; break; fi
done

echo "Установка DR1XXCode $VERSION в $APP_DEST/DR1XXCode.app"

# --- build the .app bundle ---------------------------------------------------
STAGE="$(mktemp -d "${TMPDIR:-/tmp}/dr1xxcode-app.XXXXXX")"
APP="$STAGE/$APP_NAME.app"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"

cp "$BIN" "$APP/Contents/MacOS/DR1XXCode"
chmod 755 "$APP/Contents/MacOS/DR1XXCode"

# Bundle the engine and wireproxy so the app works even without shell PATH.
if [ -n "$ENGINE_BIN" ] && [ -f "$ENGINE_BIN" ]; then
    cp "$ENGINE_BIN" "$APP/Contents/Resources/opencode"
    chmod 755 "$APP/Contents/Resources/opencode"
    echo "Внутрь приложения упакован движок: $ENGINE_BIN"
fi
if [ -n "$WIREPROXY_BIN" ] && [ -f "$WIREPROXY_BIN" ]; then
    cp "$WIREPROXY_BIN" "$APP/Contents/Resources/wireproxy"
    chmod 755 "$APP/Contents/Resources/wireproxy"
    echo "Внутрь приложения упакован wireproxy: $WIREPROXY_BIN"
fi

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
    elif [ -n "$SRC_ROOT" ] && [ -f "$SRC_ROOT/$f" ]; then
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
  <key>CFBundleVersion</key><string>1.0.0</string>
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

# --- install -----------------------------------------------------------------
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
if [ -x "$DEST_APP/Contents/Resources/opencode" ]; then
    echo "Движок: $DEST_APP/Contents/Resources/opencode"
elif [ -n "$ENGINE_BIN" ]; then
    echo "Движок: $ENGINE_BIN"
else
    echo "Движок: не найден — установите OpenCode CLI (https://opencode.ai) или задайте DR1XXCODE_ENGINE_EXE."
fi
if [ -x "$DEST_APP/Contents/Resources/wireproxy" ]; then
    echo "wireproxy: $DEST_APP/Contents/Resources/wireproxy"
fi

# --- launch ------------------------------------------------------------------
if [ "$LAUNCH" = 1 ]; then
    if [ "$UPDATE" = 1 ] || [ "$SILENT" = 1 ]; then
        ( sleep 2; open -n "$DEST_APP" >/dev/null 2>&1 || true ) >/dev/null 2>&1 &
    else
        open "$DEST_APP" >/dev/null 2>&1 || echo "Запустите приложение: open \"$DEST_APP\""
    fi
fi

echo "Готово! DR1XXCode $VERSION установлен в $DEST_APP"
