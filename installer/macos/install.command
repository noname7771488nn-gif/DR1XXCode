#!/usr/bin/env bash
# Двойной клик в Finder: открывает Терминал и запускает установщик DR1XXCode.
cd "$(dirname "$0")" || exit 1
exec /bin/bash ./install.sh "$@"
