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
Rendering: `camera` (perspective projection, Vulkan depth
convention), `mesh` (vertex/index geometry), and GPU pipelines
such as the Step 3 `cube` renderer with its WGSL shader. Renderer
policy is kept as plain, unit-tested logic beside the GPU code:
`QualityTier` (resolution scale, automatic choice from frame
time), backend choice (Vulkan vs GLES fallback), and the smoothed
`FpsCounter`. The tier and backend policy is not yet wired to the
surface; wgpu currently selects the backend and the diagnostics
panel reports the result. Wiring lands with device-class
detection, so the choice is based on the real phone, not a guess.

### ainsoft-runtime
What a running game needs, with no editor UI: `play` (one Play
session: physics world plus script), `physics`, `hud`, `draw` (HUD
drawing), `view` (scene to renderer objects), `gpu` (wgpu surface and
frame), `audio`. The editor's Play mode and the exported player both
run on it.

### ainsoft-player
The app an exported game is made from. It loads `assets/game.pack`,
plays it, and keeps `save_data` values in private storage. It depends
on the runtime, never on the editor.

### ainsoft-studio
The editor: `app` (state and frame loop), `editor` (the UI), `export`
(APK packaging and signing), `checker` (diagnostics). winit owns the
window/input/lifecycle loop, wgpu owns the GPU surface, egui draws the
overlay UI in the same pass. Android entry is `android_main` via
NativeActivity; desktop uses a normal `main`.

Export: the editor APK carries the player APK as `assets/player.apk`.
Export takes that copy, adds the open world as `assets/game.pack`,
sets the name, package, version, orientation and icon, and signs it.

Frame flow:

```
winit event -> request redraw -> cube pass (color + depth)
            -> egui overlay -> present (vsync, display refresh)
```

Android lifecycle: the GPU surface is created on `resumed` and
dropped on `suspended`, because Android can take the window away
at any time. The app must survive rotation and backgrounding.

## Dependency choices

- **wgpu 30** — one Rust API over Vulkan (first-class on Android)
  and GLES 3.0+ (fallback). Shaders are written in WGSL.
- **winit 0.30** — window/input; Android via android-activity
  NativeActivity. We use winit's re-export of android-activity;
  a direct dependency would risk a version mismatch at link time.
- **egui / egui-wgpu / egui-winit 0.38** — immediate-mode editor UI
  rendered into the same wgpu surface as the viewport.
  egui-wgpu 0.38 requires wgpu 30, so they are pinned together.
- **glam** — Vec3/Mat4/Quat math. **serde** — scene JSON.

Versions are pinned in the workspace `Cargo.toml` and `Cargo.lock`;
bumps are their own commit.
