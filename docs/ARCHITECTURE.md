# Architecture

## Rules

- Pure Rust for all engine/editor code. Only non-Rust files are the
  Android manifest and APK packaging glue.
- Small crates with clear boundaries; no giant single file.
- Each build step is verified on a real phone before the next starts.
- Quality scales by tier; graphics features are never removed for
  performance.
- Coordinates: Y-up, right-handed, 1 unit = 1 meter. Locked.

## Crates

### ainsoft-core
Scene graph (`Scene`, `Node`, `NodeId`), `Transform`, `Material`,
and the versioned JSON scene format. No GPU or UI code, so it is
unit-testable anywhere. Node ids are never reused inside a scene,
so a stale editor selection cannot point at a different node.

### ainsoft-renderer
Renderer *policy* as plain logic: `QualityTier` (resolution scale,
auto choice from frame time), backend choice (Vulkan vs GLES
fallback), and the smoothed `FpsCounter`. GPU work itself (wgpu)
currently lives in the studio app; it moves here when the viewport
grows past clear-color (Step 2-3). Honest status: the tier and
backend policy is unit-tested but not wired to the surface yet —
Step 1 enables Vulkan and GLES, lets wgpu pick, and reports the
result in the checker panel. Wiring lands with device-class
detection, so the choice is based on the real phone, not a guess.

### ainsoft-studio
The application, split by job: `app` (state and frame loop),
`gpu` (wgpu surface, recreated on Android resume), `checker`
(the Step 1 panel). winit owns the window/input/lifecycle loop,
wgpu owns the GPU surface, egui draws the overlay UI in the same
pass. Android entry is `android_main` via NativeActivity (no
Java/Kotlin); desktop uses a normal `main`. Both call the same
`run` path.

Frame flow (Step 1):

```
winit event -> request redraw -> wgpu clear pass -> egui overlay
            -> present (vsync, follows display refresh)
```

Android lifecycle: the GPU surface is created on `resumed` and
dropped on `suspended`, because Android can take the window away
at any time. The app must survive rotation and backgrounding.

## Dependency choices

- **wgpu 30** — one Rust API over Vulkan (first-class on Android)
  and GLES 3.0+ (fallback). WGSL shaders when 3D arrives.
- **winit 0.30** — window/input; Android via android-activity
  NativeActivity. We use winit's re-export of android-activity;
  a direct dependency would risk a version mismatch at link time.
- **egui / egui-wgpu / egui-winit 0.38** — immediate-mode editor UI
  rendered into the same wgpu surface as the viewport.
  egui-wgpu 0.38 requires wgpu 30, so they are pinned together.
- **glam** — Vec3/Mat4/Quat math. **serde** — scene JSON.

Versions are pinned in the workspace `Cargo.toml` and `Cargo.lock`;
bumps are their own commit.
