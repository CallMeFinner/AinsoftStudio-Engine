# AinsoftStudio-Engine

AinsoftStudio-Engine is a 3D game engine and editor for Android,
written in Rust. The project goal is a complete development loop on
the phone itself: scene editing, play-testing, and export, without
requiring a desktop computer.

Mobile hardware imposes real constraints — limited GPU throughput,
thermal throttling, constrained memory, and inconsistent drivers.
The engine addresses these through quality tiers, dynamic
resolution, and a Vulkan renderer with an OpenGL ES fallback,
rather than by removing features on lower-end devices.

The engine, renderer, and editor are implemented from scratch in
Rust. Third-party libraries (wgpu, winit, egui, glam) provide
platform and graphics infrastructure; the engine design and code
are original to this project. The Android application contains no
Kotlin or Java code: entry is through NativeActivity, and the
Gradle project exists only to package the native library into an
APK.

## Development status

Development proceeds in gated steps. Each step must be verified on
physical hardware before work on the next step begins. Current
reference device: OPPO A3x (Adreno 610, Android 14).

| Step | Scope | Status |
|---|---|---|
| 1 | Application shell, frame loop, diagnostics panel | Verified on device |
| 2 | First rendered geometry (WGSL triangle) | Verified on device |
| 3 | 3D cube, perspective camera, depth buffer | Implemented; device verification pending |
| 4 | Touch camera controls (orbit, zoom) | Planned |
| 5 | Viewport grid and primitive objects | Planned |
| 6 | Object selection and transform gizmo | Planned |
| 7 | Editor panels (hierarchy, inspector) | Planned |

Subsequent work — materials and lighting, model import, scene
save/load, physics, play mode, and on-device export — is sequenced
after the editor foundation is complete.

The diagnostics panel reports frame rate, frame time, graphics
backend, GPU, resolution, build ABI, and Android API level. It is
retained during development as the primary on-device verification
tool.

Known limitations at this stage: quality-tier resolution scaling
and explicit backend selection are implemented as tested policy
logic but are not yet wired to the render surface; the editor UI
does not yet exist beyond the diagnostics panel.

## Repository layout

| Path | Contents |
|---|---|
| `crates/ainsoft-core` | Scene graph, transforms, materials, versioned scene format |
| `crates/ainsoft-renderer` | Camera, mesh geometry, GPU pipelines, quality and backend policy |
| `crates/ainsoft-studio` | Application: window and input loop, GPU surface, diagnostics overlay |
| `android/` | APK packaging only: manifest and Gradle configuration |
| `docs/` | Build instructions and architecture notes |

## Technical summary

- Language: Rust (pinned toolchain, see `rust-toolchain.toml`)
- Graphics: wgpu — Vulkan primary, OpenGL ES 3.0 fallback, WGSL shaders
- Windowing and input: winit with android-activity (NativeActivity)
- Editor UI: egui
- Mathematics: glam; coordinates are Y-up, right-handed, 1 unit = 1 meter
- Targets: Android 9 (API 28) and later, arm64-v8a and armeabi-v7a
- Frame pacing: vsync, following the display refresh rate

## Building

Build instructions are in [docs/BUILDING.md](docs/BUILDING.md).
Design rules and crate boundaries are documented in
[docs/ARCHITECTURE.md](docs/ARCHITECTURE.md).

## License

AinsoftStudio-Engine is distributed under the AinsoftStudio-Engine
License v1.0. Private use, modification, and redistribution are
permitted with the project name and logo unchanged; official
public release is reserved to the copyright holder. Games created
with the engine may be released publicly free of charge with
attribution; commercial release requires prior written permission.
See [LICENSE](LICENSE) and [NOTICE.md](NOTICE.md) for the full
terms.
