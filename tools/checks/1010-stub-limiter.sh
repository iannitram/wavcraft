#!/usr/bin/env bash
# Locked check for #1010: the stub limiter is gone and nothing else moved.
set -u
fail=0
if git grep -n -e "true_peak_limiter" -e "TruePeakLimiter" -- crates apps; then echo "FAIL: stub limiter still referenced"; fail=1; fi
if [ -e crates/core/src/dsp/true_peak_limiter.rs ]; then echo "FAIL: true_peak_limiter.rs still exists"; fail=1; fi
# The expected value is the rustfmt-normalised hash of the originally locked blob d22d119 (identical to today's file after formatting),
# so a format-only pass (like 25dba55) does not trip the check, but any content change does.
norm_dir=$(mktemp -d)
trap 'rm -rf "$norm_dir"' EXIT
cp crates/core/src/match_loudness/*.rs rustfmt.toml "$norm_dir"/
for f in "$norm_dir"/*.rs; do
  if ! rustfmt --edition 2024 "$f"; then echo "FAIL: rustfmt match_loudness/$(basename "$f")"; fail=1; fi
done
# match_loudness.rs became the match_loudness/ module folder (R2.49 split): the hash covers its files, concatenated in name order.
if [ "$(cat "$norm_dir"/*.rs | git hash-object --stdin)" != "197d12a3aea4dd6de843523450f7bffecd449729" ]; then echo "FAIL: match_loudness/ changed"; fail=1; fi
cargo check --workspace -q || { echo "FAIL: cargo check --workspace"; fail=1; }
out=$(cargo test -p wavcraft-core --lib 2>&1)
if echo "$out" | grep -q "true_peak_limiter::tests"; then echo "FAIL: stub limiter tests still run"; fail=1; fi
if echo "$out" | grep -qE "^test result: FAILED"; then echo "$out" | grep -E "FAILED|panicked" | head -20; echo "FAIL: wavcraft-core lib tests"; fail=1; fi
[ $fail -eq 0 ] && echo "PASS: #1010 locked check"
exit $fail
