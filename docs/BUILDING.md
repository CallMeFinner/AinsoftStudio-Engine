# Building

## Requirements

- Rust 1.100.1 (pinned in `rust-toolchain.toml`)
- Android targets: `aarch64-linux-android`, `armv7-linux-androideabi`
- Android NDK (for linking the `.so`) and SDK (for packaging)
- `cargo-ndk` for Android library builds

## Check and test (no phone needed)

```sh
cargo test                          # unit tests, host
cargo check -p ainsoft-studio       # app compiles, host
cargo check -p ainsoft-studio --target aarch64-linux-android
cargo check -p ainsoft-studio --target armv7-linux-androideabi
cargo fmt
```

## Desktop run (development only)

```sh
cargo run -p ainsoft-studio
```

Shows the clear-color window with the FPS overlay.

## Android library build

```sh
cargo ndk -t arm64-v8a -t armeabi-v7a \
  -o android/app/src/main/jniLibs \
  build -p ainsoft-studio --release
```

This produces `libainsoft_studio.so` per ABI under
`android/app/src/main/jniLibs/`, matching the `android.app.lib_name`
meta-data in `AndroidManifest.xml`.

## APK packaging (next step, not done yet)

Packaging will use a minimal Gradle shell whose only job is to
bundle the manifest + `.so` files into a signed APK. It adds no
app code (no Java/Kotlin). Until that lands, there is no
installable APK; Step 1 is verified by compile checks and unit
tests only, not on a device.
