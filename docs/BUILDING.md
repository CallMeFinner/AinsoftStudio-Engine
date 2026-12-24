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

Shows the clear-color window with the checker panel.

## Android APK (GitHub Actions)

The `Android` workflow (`.github/workflows/android.yml`) is the
normal way to get an APK: it runs format/clippy/test checks, then
builds three debug variants — universal, arm64, armv7 — and
uploads them as `Ainsoft-<variant>-debug` artifacts. It runs on
pushes to `main`, on pull requests, and manually from the Actions
tab. Debug signing only; release signing is a later step.

## Android APK (local)

Needs Gradle 8.11.1 and JDK 17 on PATH (there is no Gradle
wrapper in the repo yet), plus the NDK and cargo-ndk above.

```sh
# 1. Build the Rust library into jniLibs (both ABIs shown;
#    drop one -t flag for a single-ABI build).
cargo ndk -t arm64-v8a -t armeabi-v7a \
  -o android/app/src/main/jniLibs \
  build -p ainsoft-studio
cargo ndk -t arm64-v8a -t armeabi-v7a \
  -o android/player/src/main/jniLibs \
  build -p ainsoft-player

# 2. Package the APK. -Pabi selects universal (default),
#    arm64, or armv7.
cd android
gradle assembleDebug -Pabi=arm64 --no-daemon
```

The editor APK lands in `android/app/build/outputs/apk/debug/`. It
builds the `:player` module first and carries its APK as
`assets/player.apk`, so both libraries must be built in step 1 with
the same ABIs. The Gradle project under `android/` is a packaging
shell; the only Java is the editor's two file pickers.

## Desktop player (development only)

```sh
cargo run -p ainsoft-player -- path/to/game.pack
```

To export on desktop, set `AINSOFT_TEMPLATE_APK` to a player APK.
