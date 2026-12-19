# AinsoftStudio-Engine

An Android 3D game engine where Android users can make their own
game **on Android** — create, play-test, and export without a PC.
There are Android limits (weak GPUs, heat, RAM, drivers); we make
our way around them with quality scaling and fallbacks.

Built from scratch in **pure Rust**: engine, renderer, and editor.
No Kotlin, no Compose, no C++. Libraries (wgpu, winit, egui) are
tools; the engine design and code are ours. Not a fork or rename of
another engine.

## Status: Step 1 (foundation)

Honest status, in order:

- [x] Cargo workspace: `ainsoft-core`, `ainsoft-renderer`,
      `ainsoft-studio`
- [x] Scene/transform/material types with unit tests
- [x] Quality-tier and backend-choice logic with unit tests
- [x] App shell: winit loop, wgpu clear color, egui FPS overlay
- [ ] APK packaging (Gradle shell + cargo-ndk) — next step
- [ ] Runs on a real phone (OPPO A3x) — not verified yet
- [ ] Triangle, cube, editor panels — later steps, one at a time

What Step 1 shows on screen: a solid color background with an FPS
counter. That proves the frame loop, Android entry, and GPU surface
before any 3D is added.

## Layout

| Crate | What it holds |
|---|---|
| `ainsoft-core` | Scene graph, transforms, materials, scene JSON |
| `ainsoft-renderer` | Quality tiers, backend choice, FPS counter |
| `ainsoft-studio` | The app: winit + wgpu + egui, Android + desktop |

## Building

See [docs/BUILDING.md](docs/BUILDING.md). Architecture notes in
[docs/ARCHITECTURE.md](docs/ARCHITECTURE.md).

## License

AinsoftStudio-Engine License v1.0. Private use/modification and distribution allowed with name and logo unchanged; official public release is reserved to the copyright holder. See [LICENSE](LICENSE) and [NOTICE.md](NOTICE.md).
