# AinsoftStudio-Engine

AinsoftStudio-Engine is a 3D game engine and editor for Android,
written in Rust. The project goal is a complete development loop on
the phone itself: scene editing, play-testing, and export, without
requiring a desktop computer.

Mobile hardware imposes real constraints — limited GPU throughput,
thermal throttling, constrained memory, and inconsistent drivers.
The plan is to address these through quality tiers and dynamic
resolution rather than by removing features on lower-end devices.
The tier definitions exist in `ainsoft-renderer`, but the app does
not apply them yet.

The engine, renderer, and editor are implemented from scratch in
Rust. Third-party libraries (wgpu, winit, egui, glam, Rapier) provide
platform and graphics infrastructure; the engine design and code
are original to this project. The Android application contains no
Kotlin or Java code: entry is through NativeActivity, and the
Gradle project exists only to package the native library into an
APK.

## Repository layout

| Path | Contents |
|---|---|
| `crates/ainsoft-core` | Scene graph, transforms, materials, versioned scene format |
| `crates/ainsoft-renderer` | Camera, mesh geometry, GPU pipelines, quality and backend policy |
| `crates/ainsoft-script` | AE scripting language: parser and interpreter |
| `crates/ainsoft-studio` | Editor application: viewport, panels, play mode, physics integration |
| `android/` | APK packaging only: manifest and Gradle configuration |
| `docs/` | Build instructions and architecture notes |

## Technical summary

- Language: Rust (pinned toolchain, see `rust-toolchain.toml`)
- Graphics: wgpu — Vulkan primary, OpenGL ES 3.0 fallback, WGSL shaders
- Windowing and input: winit with android-activity (NativeActivity)
- Editor UI: egui; Explorer, Inspector, viewport tools, fullscreen mode
- Physics: Rapier, fixed 60 Hz timestep, play mode isolated from the edited scene
- Scripting: AE, the engine's own beginner language (`.ae`)
- Mathematics: glam; coordinates are Y-up, right-handed, 1 unit = 1 meter
- Targets: Android 9 (API 28) and later, arm64-v8a and armeabi-v7a
- Frame pacing: vsync, following the display refresh rate

## Editor and play mode

The editor provides scene hierarchy and inspector panels, transform
tools with move, rotate, and scale gizmos, material and physics
settings, multiple worlds with autosave, and a script editor. Play mode runs
physics and AE scripts in an isolated world; stopping play returns
to the edited scene unchanged.

## AE scripting

AE is designed for beginners creating games on a phone:

```text
on start:
    cube move up 2
    cube spin y 90
    wait 1
    cube move down 2

on tap cube:
    cube jump 5
    cube push right 3
```

During Play, `on tap` runs when the named object is tapped,
`on collide` when it starts touching another object (not the ground),
and `on key` when a hardware key is pressed. `every` blocks run side
by side, and all blocks share variables. `jump`
sets upward velocity and `push` adds velocity in a direction; both
act on the physics body, so static objects stay put.

AE also has the usual programming tools:

```text
function boost(power):
    return power * 2

on start:
    let names = ["a", "b"]
    for i in range(3):
        cube move up boost(i) / 4
        wait 0.5
    while y("cube") < 5:
        cube move up 0.5
        wait 0.1
    say "height " + y("cube")
    say {len(names)} names
```

| Feature | Syntax |
| --- | --- |
| Math | `+ - * / %`, brackets, `+= -= *= /= %=` |
| Logic | `== != < <= > >=`, `and or not`, `in`, `not in`, `true false` |
| Branches | `if`, `elif` / `else if`, `else`, `match` with `case a, b:` |
| Timers | `every 2s:`, `after 3s:`, `wait`, `wait until`, `stop` |
| Messages | `send("name", value)` starts `on message name:`; the value is `data` |
| Smooth movement | `cube glide up 3 over 2` |
| Loops | `repeat n`, `repeat forever`, `while`, `for x in list`, `break`, `continue` |
| Functions | `function f(a, b):`, `return`, `let` for locals |
| Values | numbers, `"text"`, `true`/`false`, lists `[1, 2]`, `list[0]` |
| Math built-ins | `abs min max floor ceil round sqrt sin cos random(a, b)` (angles in degrees) |
| Other built-ins | `len str num range append` |
| World | `x("name") y("name") z("name") distance("a", "b")` |

More built-ins: `values(map)`, `count(list, item)`, `average(list)`,
`wrap(v, low, high)`, `remap(v, a, b, c, d)`, `smooth(a, b, t)`,
`nearest("cube", names)`, `speed("cube")` and
`set_velocity("cube", x, y, z)`.

```text
on start:
    state = "idle"
    send("open", 3)

on message open:
    match data:
        case 1, 2:
            say small
        case 3:
            "cube" glide up data over 1
        else:
            say big
```

`say` fills in `{expressions}`.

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
