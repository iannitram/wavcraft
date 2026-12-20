#!/usr/bin/env bash
# Wrap the release build of the wavcraft app as WavCraft.app (macOS).
#
#   bash tools/macos/bundle.sh
#
# Builds `cargo build --release -p wavcraft --features whisper` (into $CARGO_TARGET_DIR, default `target`), then writes
# <target>/release/WavCraft.app: the binary as Contents/MacOS/WavCraft, Info.plist from
# tools/macos/Info.plist with the workspace version filled in, and Contents/Resources/AppIcon.icns
# built from assets/icon-1024.png. An existing bundle is replaced. The last line printed on stdout is the .app path.
#
# Signing is required. The signature uses the identifier read from the built Info.plist
# (CFBundleIdentifier, app.wavcraft.WavCraft) and the microphone entitlement in
# tools/macos/WavCraft.entitlements. By default the signature is ad-hoc (`--sign -`); that keeps the
# identifier stable across rebuilds but is not a Developer ID. Set WAVCRAFT_CODESIGN_IDENTITY to a
# real signing identity (for example a "Developer ID Application" identity in the keychain) to sign
# with it, and the script then adds --options runtime and --timestamp for notarization. An unset or
# empty variable means ad-hoc. Ad-hoc gets neither the hardened runtime nor a timestamp, so the
# signature is deterministic for the same binary.
#
# After signing the script verifies, and exits 1 with a `bundle.sh:` message on any failure:
# codesign --verify --deep --strict; plutil -lint on Info.plist; a present and non-empty
# NSMicrophoneUsageDescription; the com.apple.security.device.audio-input=true entitlement in the
# signed code; and that the signature's identifier equals CFBundleIdentifier. It prints a one-line
# summary of what it verified to stderr.
set -euo pipefail

if [ "$(uname -s)" != "Darwin" ]; then
    echo "bundle.sh: this script makes a macOS app bundle; run it on a Mac" >&2
    exit 1
fi

script_dir="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
repo="$(cd "$script_dir/../.." && pwd)"
cd "$repo"

target="${CARGO_TARGET_DIR:-target}"
entitlements="tools/macos/WavCraft.entitlements"
plistbuddy="/usr/libexec/PlistBuddy"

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

cargo build --release -p wavcraft --features whisper

binary="$target/release/$binary_name"
if [ ! -x "$binary" ]; then
    echo "bundle.sh: no release binary at $binary after the build" >&2
    exit 1
fi

app="$target/release/$app_name.app"
info_plist="$app/Contents/Info.plist"
rm -rf "$app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
cp "$binary" "$app/Contents/MacOS/$app_name"
chmod 755 "$app/Contents/MacOS/$app_name"
sed "s/@VERSION@/$version/g" tools/macos/Info.plist > "$info_plist"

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

# The signature carries a stable identity for macOS TCC (microphone permission) and Gatekeeper.
# The identifier is read from the built Info.plist so it is written in one place only.
if [ ! -x "$plistbuddy" ]; then
    echo "bundle.sh: $plistbuddy is missing; cannot read the bundle identifier" >&2
    exit 1
fi
if ! bundle_id="$("$plistbuddy" -c 'Print :CFBundleIdentifier' "$info_plist" 2>/dev/null)"; then
    echo "bundle.sh: no CFBundleIdentifier in $info_plist" >&2
    exit 1
fi
if [ -z "$bundle_id" ]; then
    echo "bundle.sh: CFBundleIdentifier is empty in $info_plist" >&2
    exit 1
fi

if ! command -v codesign >/dev/null 2>&1; then
    echo "bundle.sh: codesign is required to sign the bundle but was not found" >&2
    exit 1
fi

identity="${WAVCRAFT_CODESIGN_IDENTITY:--}"
sign_flags=(--force --deep --sign "$identity" --identifier "$bundle_id" --entitlements "$entitlements")
if [ "$identity" != "-" ]; then
    sign_flags+=(--options runtime --timestamp)
fi
if ! codesign "${sign_flags[@]}" "$app"; then
    echo "bundle.sh: codesign failed for $app" >&2
    exit 1
fi

# Verification: a wrong signature or entitlement must stop the bundle from leaving the machine.
if ! codesign --verify --deep --strict "$app"; then
    echo "bundle.sh: codesign --verify --deep --strict failed for $app" >&2
    exit 1
fi

if ! plutil -lint "$info_plist" >/dev/null; then
    echo "bundle.sh: $info_plist is not a valid plist" >&2
    exit 1
fi

if ! mic_text="$("$plistbuddy" -c 'Print :NSMicrophoneUsageDescription' "$info_plist" 2>/dev/null)"; then
    echo "bundle.sh: no NSMicrophoneUsageDescription in $info_plist" >&2
    exit 1
fi
if [ -z "$mic_text" ]; then
    echo "bundle.sh: NSMicrophoneUsageDescription is empty in $info_plist" >&2
    exit 1
fi

entitlements_out="$(mktemp "${TMPDIR:-/tmp}/wavcraft-entitlements.XXXXXX")" || {
    echo "bundle.sh: could not make a temporary file to read the signed entitlements" >&2
    exit 1
}
if ! codesign -d --entitlements :- "$app" > "$entitlements_out" 2>/dev/null; then
    rm -f "$entitlements_out"
    echo "bundle.sh: could not read the signed entitlements of $app" >&2
    exit 1
fi
audio_input="$("$plistbuddy" -c 'Print :com.apple.security.device.audio-input' "$entitlements_out" 2>/dev/null || true)"
rm -f "$entitlements_out"
if [ "$audio_input" != "true" ]; then
    echo "bundle.sh: the signed code has no com.apple.security.device.audio-input=true entitlement" >&2
    exit 1
fi

if ! sig_dump="$(codesign -dv "$app" 2>&1)"; then
    echo "bundle.sh: could not read the signature details of $app" >&2
    exit 1
fi
sig_id="$(printf '%s\n' "$sig_dump" | sed -n 's/^Identifier=//p')"
if [ "$sig_id" != "$bundle_id" ]; then
    echo "bundle.sh: the signature identifier '$sig_id' does not match CFBundleIdentifier '$bundle_id'" >&2
    exit 1
fi

identity_kind="ad-hoc"
if [ "$identity" != "-" ]; then
    identity_kind="the given identity"
fi
echo "bundle.sh: signed $app as $bundle_id with $identity_kind and verified the signature, Info.plist, microphone usage text and audio-input entitlement" >&2

echo "$app"
