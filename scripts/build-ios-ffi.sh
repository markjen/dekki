#!/usr/bin/env bash
# Build the embedded-host `cdylib` for iOS and assemble the
# `DekkiFfi.xcframework` the Flutter plugin vendors
# (`app/packages/dekki_host/ios/dekki_host/DekkiFfi.xcframework`).
#
#   scripts/build-ios-ffi.sh
#
# macOS only: builds the device (arm64) and simulator (arm64 + x86_64)
# slices, merges the two simulator slices into one universal binary
# with `lipo`, then combines device + simulator with
# `xcodebuild -create-xcframework` using the C header in
# `crates/ffi/include`. The `.xcframework` is a build artifact, not
# committed: the plugin's podspec vendors it when present (see the
# podspec) and builds without it otherwise, so the plain iOS build job
# stays green without a Rust toolchain.
set -euo pipefail

repo_dir="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)"
out="$repo_dir/app/packages/dekki_host/ios/dekki_host/DekkiFfi.xcframework"

[[ "$(uname -s)" == "Darwin" ]] || {
  echo "build-ios-ffi.sh runs on macOS only" >&2
  exit 1
}
command -v xcodebuild >/dev/null || {
  echo "xcodebuild is not installed" >&2
  exit 1
}

cd "$repo_dir"
# Match the app's deployment target (15.0): without it rustc links
# the iOS slices for iOS 10.0, and the link fails with an undefined
# `___chkstk_darwin` from aws-lc-sys — the compiler-rt runtime for
# that deployment target does not provide the symbol. The `cc` crate
# (aws-lc-sys's C build) reads the same variable, so the C objects
# are built for 15.0 too instead of the SDK default.
export IPHONEOS_DEPLOYMENT_TARGET=15.0
# The Intel simulator target is `x86_64-apple-ios`, not
# `x86_64-apple-ios-sim`: the `-sim` triple does not exist in Rust
# 1.100 (`rustup target list` has no such target; `rustup target add`
# fails with "toolchain does not support target"). The `aarch64`
# simulator target does carry the `-sim` suffix.
rustup target add aarch64-apple-ios aarch64-apple-ios-sim x86_64-apple-ios
cargo build --release --target aarch64-apple-ios -p dekki-ffi
cargo build --release --target aarch64-apple-ios-sim -p dekki-ffi
cargo build --release --target x86_64-apple-ios -p dekki-ffi

rm -rf "$out"
# An xcframework holds one binary per platform variant: the two
# simulator slices must first be merged into a universal binary —
# passing them as two `-library` arguments fails with "Both
# 'ios-x86_64-simulator' and 'ios-arm64-simulator' represent two
# equivalent library definitions".
sim_universal="$repo_dir/target/ios-simulator-universal/libdekki_ffi.dylib"
mkdir -p "$(dirname "$sim_universal")"
lipo -create -output "$sim_universal" \
  target/aarch64-apple-ios-sim/release/libdekki_ffi.dylib \
  target/x86_64-apple-ios/release/libdekki_ffi.dylib
xcodebuild -create-xcframework \
  -library target/aarch64-apple-ios/release/libdekki_ffi.dylib \
  -headers crates/ffi/include \
  -library "$sim_universal" \
  -headers crates/ffi/include \
  -output "$out"

echo "iOS FFI xcframework:"
du -sh "$out"
find "$out" -name '*.dylib' -exec du -h {} +
