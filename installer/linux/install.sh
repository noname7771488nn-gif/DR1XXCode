#!/usr/bin/env bash
# DR1XXCode — установщик для Linux.
#
# Ставит приложение для текущего пользователя (без root):
#   бинарник  -> ~/.local/opt/DR1XXCode/DR1XXCode
#   команда   -> ~/.local/bin/dr1xxcode
#   ярлык     -> ~/.local/share/applications/dr1xxcode.desktop
#   иконка    -> ~/.local/share/icons/hicolor/256x256/apps/dr1xxcode.png
# Дополнительно ставит всё нужное для работы: системные библиотеки GUI
# (X11/Wayland/OpenGL), Rust через rustup (если его нет), движок OpenCode CLI
# и wireproxy для WARP Direct. Для установки из исходников также нужен
# компилятор C (gcc/make).
#
# Параметры:
#   --silent        тихий режим (лог в /tmp/DR1XXCode-install.log), без вопросов
#   --update        обновление поверх установленной копии + перезапуск
#   --no-launch     не запускать приложение после установки
#   --system        системная установка в /opt/DR1XXCode (через sudo)
#   --prefix DIR    свой каталог установки
#   --skip-deps     не ставить системные зависимости, Rust, движок и wireproxy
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
PREFIX=""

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
        --prefix)
            shift
            PREFIX="${1:-}"
            ;;
        --prefix=*) PREFIX="${1#*=}" ;;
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

export PATH="$HOME/.cargo/bin:$HOME/.opencode/bin:$HOME/.local/bin:/usr/local/bin:$PATH"

have() { command -v "$1" >/dev/null 2>&1; }
warn() { echo "Предупреждение: $*" >&2; }

# Run a command as root. In silent/update mode never prompt for a password.
run_root() {
    if [ "$(id -u)" -eq 0 ]; then
        "$@"
        return $?
    fi
    if have sudo; then
        if [ "$SILENT" = 1 ] || [ "$UPDATE" = 1 ]; then
            sudo -n true 2>/dev/null || return 1
            sudo -n "$@"
        else
            sudo "$@"
        fi
        return $?
    fi
    return 1
}

# --- system libraries (GUI runtime + C toolchain for source builds) --------
ensure_system_deps() {
    local need_build="$1"
    [ "$SKIP_DEPS" = 1 ] && return 0

    local runtime="" build="" mgr="" missing="" p=""
    if have apt-get && have dpkg-query; then
        mgr="apt"
        runtime="libgl1 libegl1 libx11-6 libxkbcommon0 libwayland-client0 libxi6 libxcursor1 libxrandr2 libxinerama1 libfontconfig1 ca-certificates curl"
        if [ "$need_build" = 1 ]; then
            if ! have cc || ! have make; then build="build-essential"; fi
            build="$build pkg-config"
        fi
        for p in $runtime $build; do
            dpkg-query -W -f='${Status}' "$p" 2>/dev/null | grep -q "install ok installed" || missing="$missing $p"
        done
        [ -z "$missing" ] && { echo "Системные зависимости уже установлены."; return 0; }
        echo "Устанавливаю системные пакеты (apt):$missing"
        if ! run_root env DEBIAN_FRONTEND=noninteractive apt-get install -y -qq $missing; then
            run_root env DEBIAN_FRONTEND=noninteractive apt-get update -qq || true
            run_root env DEBIAN_FRONTEND=noninteractive apt-get install -y -qq $missing \
                || warn "не удалось установить пакеты через apt:$missing — установите их вручную"
        fi
    elif have dnf && have rpm; then
        mgr="dnf"
        runtime="mesa-libGL mesa-libEGL libX11 libxkbcommon wayland-libs-client libXi libXcursor libXrandr libXinerama fontconfig ca-certificates curl"
        if [ "$need_build" = 1 ]; then
            if ! have cc || ! have make || ! have gcc; then build="gcc gcc-c++ make"; fi
        fi
        for p in $runtime $build; do
            rpm -q "$p" >/dev/null 2>&1 || missing="$missing $p"
        done
        [ -z "$missing" ] && { echo "Системные зависимости уже установлены."; return 0; }
        echo "Устанавливаю системные пакеты (dnf):$missing"
        run_root dnf install -y -q $missing || warn "не удалось установить пакеты через dnf:$missing — установите их вручную"
    elif have pacman; then
        mgr="pacman"
        runtime="mesa libglvnd libx11 libxkbcommon wayland libxi libxcursor libxrandr libxinerama fontconfig ca-certificates curl"
        if [ "$need_build" = 1 ] && { ! have cc || ! have make; }; then build="base-devel"; fi
        for p in $runtime $build; do
            pacman -Q "$p" >/dev/null 2>&1 || missing="$missing $p"
        done
        [ -z "$missing" ] && { echo "Системные зависимости уже установлены."; return 0; }
        echo "Устанавливаю системные пакеты (pacman):$missing"
        run_root pacman -S --needed --noconfirm $missing || warn "не удалось установить пакеты через pacman:$missing — установите их вручную"
    elif have zypper && have rpm; then
        mgr="zypper"
        runtime="libgl1 libegl1 libX11-6 libxkbcommon0 wayland-client libXi6 libXcursor1 libXrandr2 libXinerama1 fontconfig ca-certificates curl"
        if [ "$need_build" = 1 ]; then
            if ! have cc || ! have make || ! have gcc; then build="gcc gcc-c++ make"; fi
        fi
        for p in $runtime $build; do
            rpm -q "$p" >/dev/null 2>&1 || missing="$missing $p"
        done
        [ -z "$missing" ] && { echo "Системные зависимости уже установлены."; return 0; }
        echo "Устанавливаю системные пакеты (zypper):$missing"
        run_root zypper --non-interactive --quiet install $missing || warn "не удалось установить пакеты через zypper:$missing — установите их вручную"
    elif have apk; then
        mgr="apk"
        runtime="mesa-egl mesa-gl libx11 libxkbcommon wayland-libs-client libxi libxcursor libxrandr libxinerama fontconfig ca-certificates curl"
        if [ "$need_build" = 1 ] && { ! have cc || ! have make; }; then build="build-base"; fi
        for p in $runtime $build; do
            apk info -e "$p" >/dev/null 2>&1 || missing="$missing $p"
        done
        [ -z "$missing" ] && { echo "Системные зависимости уже установлены."; return 0; }
        echo "Устанавливаю системные пакеты (apk):$missing"
        run_root apk add --no-cache $missing || warn "не удалось установить пакеты через apk:$missing — установите их вручную"
    else
        echo "Менеджер пакетов не распознан — пропускаю установку системных библиотек."
    fi
    return 0
}

# --- Rust (rustup, minimal stable, per-user) --------------------------------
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

# --- OpenCode CLI engine ----------------------------------------------------
find_engine() {
    local name cand
    for name in opencode-cli opencode; do
        if have "$name"; then command -v "$name"; return 0; fi
    done
    for cand in \
        "$HOME/.opencode/bin/opencode" "$HOME/.opencode/bin/opencode-cli" \
        "$HOME/.local/bin/opencode" "$HOME/.local/bin/opencode-cli" \
        "$HOME/.bun/bin/opencode" "$HOME/.npm-global/bin/opencode" \
        "$PREFIX/opencode" "$PREFIX/opencode-cli" \
        /usr/local/bin/opencode /opt/DR1XXCode/opencode; do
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
        fi
    fi
    if e="$(find_engine)"; then
        echo "Движок OpenCode установлен: $e"
        if [ "$SYSTEM" = 1 ] && [ -x "$HOME/.opencode/bin/opencode" ]; then
            $SUDO ln -sf "$HOME/.opencode/bin/opencode" /usr/local/bin/opencode 2>/dev/null || true
        fi
        return 0
    fi
    warn "OpenCode CLI не установлен автоматически (проверьте интернет). Вручную: curl -fsSL https://opencode.ai/install | bash"
    return 1
}

# --- wireproxy (Cloudflare WARP Direct) -------------------------------------
ensure_wireproxy() {
    [ "$SKIP_DEPS" = 1 ] && return 0
    local cand
    for cand in "$(command -v wireproxy 2>/dev/null || true)" "$HOME/.local/bin/wireproxy" "$PREFIX/wireproxy"; do
        if [ -n "$cand" ] && [ -x "$cand" ]; then
            echo "wireproxy: $cand"
            return 0
        fi
    done
    local arch=""
    case "$(uname -m)" in
        x86_64|amd64) arch="amd64" ;;
        aarch64|arm64) arch="arm64" ;;
        armv7l|armv6l) arch="arm" ;;
        i386|i686) arch="386" ;;
        *)
            warn "wireproxy: архитектура $(uname -m) не поддерживается — WARP Direct будет недоступен"
            return 0
            ;;
    esac
    local url="https://github.com/windtf/wireproxy/releases/latest/download/wireproxy_linux_${arch}.tar.gz"
    local tmp="" ok=0
    tmp="$(mktemp -d "${TMPDIR:-/tmp}/drx-wireproxy.XXXXXX")"
    if have curl; then
        curl -fsSL "$url" -o "$tmp/wp.tgz" >/dev/null 2>&1 && ok=1
    elif have wget; then
        wget -qO "$tmp/wp.tgz" "$url" >/dev/null 2>&1 && ok=1
    fi
    if [ "$ok" = 1 ] && tar -xzf "$tmp/wp.tgz" -C "$tmp" >/dev/null 2>&1; then
        local wp=""
        wp="$(find "$tmp" -type f -name wireproxy 2>/dev/null | head -n 1)"
        if [ -n "$wp" ]; then
            $SUDO cp "$wp" "$PREFIX/wireproxy"
            $SUDO chmod 755 "$PREFIX/wireproxy"
            $SUDO ln -sf "$PREFIX/wireproxy" "$BIN_DIR/wireproxy" 2>/dev/null || true
            rm -rf "$tmp"
            echo "wireproxy установлен: $PREFIX/wireproxy"
            return 0
        fi
    fi
    rm -rf "$tmp"
    warn "wireproxy не установлен автоматически (WARP Direct недоступен; можно задать DR1XXCODE_WIREPROXY_BIN)"
    return 0
}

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

NEED_BUILD=0
SRC_ROOT=""
if [ -z "$BIN" ]; then
    if [ -f "$SRC_DIR/source/Cargo.toml" ]; then
        SRC_ROOT="$SRC_DIR/source"
    elif [ -f "$SRC_DIR/Cargo.toml" ]; then
        SRC_ROOT="$SRC_DIR"
    fi
    if [ -z "$SRC_ROOT" ]; then
        echo "Ошибка: рядом со скриптом нет собранного DR1XXCode и нет исходников для сборки." >&2
        exit 1
    fi
    NEED_BUILD=1
fi

# --- dependencies: system libraries, Rust, engine, wireproxy ---------------
ensure_system_deps "$NEED_BUILD" || true

if [ "$SKIP_DEPS" = 1 ]; then
    if [ "$NEED_BUILD" = 1 ] && ! have cargo; then
        echo "Ошибка: сборка из исходников требует Rust/cargo (https://rustup.rs)." >&2
        exit 1
    fi
else
    if ! ensure_rust; then
        if [ "$NEED_BUILD" = 1 ]; then
            echo "Ошибка: Rust нужен для сборки DR1XXCode из исходников." >&2
            exit 1
        fi
        warn "Rust не установлен — приложение будет установлено и будет работать, но для сборки из исходников поставьте Rust позже."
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

# Everything the app needs at runtime: OpenCode engine + wireproxy.
ensure_engine || true
ensure_wireproxy || true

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
if e="$(find_engine 2>/dev/null)"; then echo "Движок: $e"; else echo "Движок: не найден — установите OpenCode CLI или задайте DR1XXCODE_ENGINE_EXE."; fi
if [ -x "$PREFIX/wireproxy" ]; then echo "wireproxy: $PREFIX/wireproxy"; fi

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
