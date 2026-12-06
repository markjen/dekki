#!/usr/bin/env bash
# Fails when the embedded host (dekki-ffi, built for Android and iOS)
# depends on a crate that can't cross-compile there. Firestore once pulled
# reqwest's native-tls, and so openssl-sys, into the Android build (#545).
set -euo pipefail

forbidden='^(openssl-sys|native-tls|firestore|dekki-store-firestore) '
status=0
for target in aarch64-linux-android aarch64-apple-ios; do
  tree="$(cargo tree --locked -p dekki-ffi --target "$target" -e normal --prefix none)"
  if hits="$(printf '%s\n' "$tree" | sed 's/ (\*)$//' | grep -E "$forbidden" | sort -u)" && [ -n "$hits" ]; then
    echo "dekki-ffi for $target depends on crates the embedded host must not use:" >&2
    printf '%s\n' "$hits" | sed 's/^/  /' >&2
    status=1
  fi
done
exit "$status"
