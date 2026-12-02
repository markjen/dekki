#!/usr/bin/env bash
# Build the embedded-host `cdylib` for Android and place the `.so` files
# in the Flutter plugin's `jniLibs` (arm64-v8a and x86_64, per #104).
#
#   ANDROID_NDK_HOME=/path/to/ndk scripts/build-android-ffi.sh
#
# Requires `cargo-ndk` (install: `cargo install cargo-ndk`) and the
# Android targets (`rustup target add aarch64-linux-android
# x86_64-linux-android`). The mobile-native workflow installs both.
# The `.so` files are build artifacts, not committed: the plugin's
# `jniLibs` directories ship empty, and this script (or CI) fills them
# before `flutter build apk`.
set -euo pipefail

repo_dir="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)"
jni_dir="$repo_dir/app/packages/dekki_host/android/src/main/jniLibs"

command -v cargo-ndk >/dev/null || {
  echo "cargo-ndk is not installed: cargo install cargo-ndk" >&2
  exit 1
}
[[ -n "${ANDROID_NDK_HOME:-}" ]] || {
  echo "ANDROID_NDK_HOME is not set" >&2
  exit 1
}

cd "$repo_dir"
cargo ndk -t arm64-v8a -t x86_64 build --release -p dekki-ffi

mkdir -p "$jni_dir/arm64-v8a" "$jni_dir/x86_64"
cp target/aarch64-linux-android/release/libdekki_ffi.so \
  "$jni_dir/arm64-v8a/libdekki_ffi.so"
cp target/x86_64-linux-android/release/libdekki_ffi.so \
  "$jni_dir/x86_64/libdekki_ffi.so"

echo "Android FFI libraries:"
du -h "$jni_dir/arm64-v8a/libdekki_ffi.so" "$jni_dir/x86_64/libdekki_ffi.so"
