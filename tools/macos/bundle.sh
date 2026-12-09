#!/usr/bin/env bash
# Wrap the release build of the wavcraft app as WavCraft.app (macOS).
#
#   bash tools/macos/bundle.sh
#
# Builds `cargo build --release -p wavcraft` (into $CARGO_TARGET_DIR, default `target`), then writes
# <target>/release/WavCraft.app: the binary as Contents/MacOS/WavCraft, Info.plist from
# tools/macos/Info.plist with the workspace version filled in, and Contents/Resources/AppIcon.icns
# built from assets/icon-1024.png. An existing bundle is replaced. The last line printed is the .app path.
set -euo pipefail

if [ "$(uname -s)" != "Darwin" ]; then
    echo "bundle.sh: this script makes a macOS app bundle; run it on a Mac" >&2
    exit 1
fi

script_dir="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
repo="$(cd "$script_dir/../.." && pwd)"
cd "$repo"

target="${CARGO_TARGET_DIR:-target}"

# The binary is the package name: apps/wavcraft/Cargo.toml has no [[bin]] table.
binary_name="wavcraft"
app_name="WavCraft"

# The version comes from [workspace.package] in the root Cargo.toml (apps/wavcraft inherits it).
version="$(awk '
    /^\[/ { in_pkg = ($0 == "[workspace.package]") }
    in_pkg && /^version[[:space:]]*=/ {
        line = $0
        sub(/^[^"]*"/, "", line)
        sub(/".*$/, "", line)
        print line
        exit
    }
' Cargo.toml)"
if [[ ! "$version" =~ ^[0-9]+(\.[0-9]+)*$ ]]; then
    echo "bundle.sh: could not read a plain version from [workspace.package] in Cargo.toml" >&2
    exit 1
fi

cargo build --release -p wavcraft

binary="$target/release/$binary_name"
if [ ! -x "$binary" ]; then
    echo "bundle.sh: no release binary at $binary after the build" >&2
    exit 1
fi

app="$target/release/$app_name.app"
rm -rf "$app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
cp "$binary" "$app/Contents/MacOS/$app_name"
chmod 755 "$app/Contents/MacOS/$app_name"
sed "s/@VERSION@/$version/g" tools/macos/Info.plist > "$app/Contents/Info.plist"

if [ -f assets/icon-1024.png ] && command -v sips >/dev/null 2>&1 && command -v iconutil >/dev/null 2>&1; then
    iconset_tmp="$(mktemp -d)"
    trap 'rm -rf "$iconset_tmp"' EXIT
    iconset="$iconset_tmp/AppIcon.iconset"
    mkdir -p "$iconset"
    for spec in \
        "16 icon_16x16.png" \
        "32 icon_16x16@2x.png" \
        "32 icon_32x32.png" \
        "64 icon_32x32@2x.png" \
        "128 icon_128x128.png" \
        "256 icon_128x128@2x.png" \
        "256 icon_256x256.png" \
        "512 icon_256x256@2x.png" \
        "512 icon_512x512.png" \
        "1024 icon_512x512@2x.png"
    do
        read -r sz name <<< "$spec"
        sips -z "$sz" "$sz" assets/icon-1024.png --out "$iconset/$name" >/dev/null
    done
    iconutil -c icns "$iconset" -o "$app/Contents/Resources/AppIcon.icns"
fi

# Ad-hoc signature, so the bundle has one identity for macOS (microphone permission, Gatekeeper).
if command -v codesign >/dev/null 2>&1; then
    codesign --force --sign - "$app" >/dev/null
fi

echo "$app"
