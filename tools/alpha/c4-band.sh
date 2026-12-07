#!/bin/bash
# C4.4 & C4.7 alpha run: build the release app and verify spectral Marquee and Lasso band effects.
set -e
cd "$(dirname "$0")/../.."
cargo build --release -p wavcraft
TARGET="${CARGO_TARGET_DIR:-target}"
python3 tools/alpha/c4-band.py --exe "$TARGET/release/wavcraft" "$@"
