# `jniLibs`

The Android `.so` files for the Rust FFI live here, one directory per
ABI (`arm64-v8a`, `x86_64`):

- `arm64-v8a/libdekki_ffi.so`
- `x86_64/libdekki_ffi.so`

They are build artifacts, never committed: build them with
`scripts/build-android-ffi.sh` (needs the Android NDK and
`cargo-ndk`), which copies them into place. CI builds them in the
`mobile-native` workflow and packages them into the APK from here.
