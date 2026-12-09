#!/usr/bin/env bash
# User-local Linux desktop integration installer for WavCraft (including SteamOS Desktop Mode).
# Installs the WavCraft binary, icons, and .desktop entry into XDG user directories with no root
# privileges required.
#
# Usage:
#   bash tools/linux/install-desktop.sh [--binary PATH]
#   bash tools/linux/install-desktop.sh --uninstall
set -euo pipefail

APP_ID="app.wavcraft.WavCraft"
script_dir="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
repo="$(cd "$script_dir/../.." && pwd)"

data_home="${XDG_DATA_HOME:-$HOME/.local/share}"
bin_dir="${BIN_DIR:-$HOME/.local/bin}"
desktop_dst="$data_home/applications/$APP_ID.desktop"
svg_dst="$data_home/icons/hicolor/scalable/apps/$APP_ID.svg"
png_dst="$data_home/icons/hicolor/256x256/apps/$APP_ID.png"
bin_dst="$bin_dir/wavcraft"

uninstall=0
binary=""

while [ "$#" -gt 0 ]; do
    case "$1" in
        --binary)
            if [ "$#" -lt 2 ]; then
                echo "install-desktop.sh: --binary requires a path" >&2
                exit 2
            fi
            binary="$2"
            shift 2
            ;;
        --uninstall)
            uninstall=1
            shift
            ;;
        -h|--help)
            echo "usage: $0 [--binary PATH] [--uninstall]"
            exit 0
            ;;
        *)
            echo "install-desktop.sh: unknown option '$1'" >&2
            exit 2
            ;;
    esac
done

refresh_caches() {
    if command -v update-desktop-database >/dev/null 2>&1; then
        update-desktop-database "$data_home/applications" >/dev/null 2>&1 || true
    fi
    if command -v gtk-update-icon-cache >/dev/null 2>&1; then
        gtk-update-icon-cache -f -t "$data_home/icons/hicolor" >/dev/null 2>&1 || true
    fi
}

if [ "$uninstall" -eq 1 ]; then
    rm -f "$desktop_dst" "$svg_dst" "$png_dst" "$bin_dst"
    refresh_caches
    echo "Uninstalled $APP_ID from $data_home and $bin_dir"
    exit 0
fi

if [ -z "$binary" ]; then
    target="${CARGO_TARGET_DIR:-$repo/target}"
    if [ -x "$target/release/wavcraft" ]; then
        binary="$target/release/wavcraft"
    elif [ -x "$target/debug/wavcraft" ]; then
        binary="$target/debug/wavcraft"
    else
        echo "install-desktop.sh: no wavcraft binary found (build with 'cargo build --release -p wavcraft' or pass --binary PATH)" >&2
        exit 1
    fi
fi

if [ ! -x "$binary" ]; then
    echo "install-desktop.sh: binary is not executable: $binary" >&2
    exit 1
fi

mkdir -p "$bin_dir" "$data_home/applications" \
    "$data_home/icons/hicolor/scalable/apps" \
    "$data_home/icons/hicolor/256x256/apps"

install -m 755 "$binary" "$bin_dst"
install -m 644 "$repo/assets/icon.svg" "$svg_dst"
install -m 644 "$repo/assets/icon-256.png" "$png_dst"

# Point Exec= directly at the installed binary path so desktop launchers work even when
# ~/.local/bin is not on the graphical session's PATH (such as SteamOS Desktop Mode).
escaped_bin="$(printf '%s\n' "$bin_dst" | sed 's/[&|\\]/\\&/g')"
sed "s|^Exec=wavcraft |Exec=$escaped_bin |" "$script_dir/$APP_ID.desktop" > "$desktop_dst"
chmod 644 "$desktop_dst"

if command -v desktop-file-validate >/dev/null 2>&1; then
    desktop-file-validate "$desktop_dst"
fi

refresh_caches
echo "Installed $APP_ID -> $bin_dst and $desktop_dst"
