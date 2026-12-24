//! Editor UI: top bar, Explorer, Inspector, viewport overlay and
//! status bar, in the layout/theme of the Ainsoft Studio mockup.
//!
//! The 3D viewport is still drawn by wgpu behind egui; the central
//! panel is transparent and only carries the tool overlays.
//!
//! Wiring in `app.rs` (see INSTALL.md for the full diff):
//! - add a field `editor: editor::EditorState` (it implements `Default`)
//! - inside `run_pass`, call `editor::show(ctx, &mut self.editor, &frame_info)`
//! - skip camera/gizmo input while `egui_ctx.wants_pointer_input()`
//! - use `editor.viewport_rect` (egui points) as the 3D viewport/scissor

// Remove once app.rs calls `show`.
#![allow(dead_code)]

mod add_menu;
mod commands;
mod explorer;
mod export_dialog;
mod files;
mod group;
mod hierarchy;
mod icons;
mod inspector;
mod key_backup;
mod lobby;
mod menu;
mod pivot;
mod prefab;
mod recovery;
mod script;
mod script_tools;
mod selection;
mod snap;
mod status_bar;
mod theme;
mod top_bar;
mod touch_dnd;
mod ui_editor;
mod viewport;
mod widgets;
mod worlds;

use ainsoft_core::glam::{Quat, Vec3};
use ainsoft_core::{Node, NodeId, Scene, Transform};

use crate::physics::PhysicsWorld;
use ainsoft_renderer::scene_renderer::MAX_OBJECTS;
pub(crate) use snap::base_half;

/// Layout is designed at 1600 x 720 points (landscape phone).
const DESIGN_W: f32 = 1600.0;
const DESIGN_H: f32 = 720.0;

/// Per-frame facts the editor shows but does not own.
pub(crate) struct FrameInfo<'a> {
    pub(crate) fps: f32,
    pub(crate) frame_ms: f32,
    pub(crate) backend_name: &'a str,
    pub(crate) adapter_name: &'a str,
    /// Surface size in physical pixels.
    pub(crate) surface_px: [u32; 2],
    /// The window's own scale factor (before the editor's zoom).
    pub(crate) native_ppp: f32,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Workspace {
    Home,
    Model,
    Ui,
    Script,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Tool {
    Select,
    Move,
    Rotate,
    Scale,
}

impl Tool {
    pub(crate) const ALL: [Tool; 4] = [Tool::Select, Tool::Move, Tool::Rotate, Tool::Scale];

    pub(crate) fn label(self) -> &'static str {
        match self {
            Tool::Select => "Select",
            Tool::Move => "Move",
            Tool::Rotate => "Rotate",
            Tool::Scale => "Scale",
        }
    }

    pub(crate) fn icon(self) -> icons::Icon {
        match self {
            Tool::Select => icons::Icon::Cursor,
            Tool::Move => icons::Icon::Move,
            Tool::Rotate => icons::Icon::Rotate,
            Tool::Scale => icons::Icon::Scale,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum LeftTab {
    Explorer,
    Files,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum RunState {
    Stopped,
    Playing,
    Paused,
}

pub(crate) struct EditorState {
    pub(crate) scene: Scene,
    pub(crate) selected: Option<NodeId>,
    pub(crate) multi_mode: bool,
    pub(crate) group_pick: bool,
    pub(crate) multi_selected: Vec<NodeId>,
    pub(crate) locked_nodes: Vec<NodeId>,
    /// Folded rows of the Explorer tree.
    pub(crate) closed_groups: Vec<NodeId>,
    pub(crate) world_closed: bool,
    pub(crate) environment_closed: bool,
    /// (yaw, pitch) the viewport camera should turn to.
    pub(crate) view_request: Option<(f32, f32)>,
    /// (center, radius) the camera should frame.
    pub(crate) focus_request: Option<(Vec3, f32)>,
    /// One-finger drag looks around instead of orbiting.
    pub(crate) fly_mode: bool,
    /// (right, up, forward) held on the fly buttons this frame.
    pub(crate) fly_input: Vec3,
    pub(crate) snap_grid: bool,
    pub(crate) snap_angle: bool,
    pub(crate) snap_surface: bool,
    /// Drag distance not yet turned into a snap step.
    snap_rem: f32,
    /// Tool that `snap_rem` was collected with.
    snap_tool: Tool,
    /// Object whose name is being typed.
    renaming: Option<NodeId>,
    pub(crate) show_commands: bool,
    pub(crate) command_search: String,
    /// Unsaved work found on disk, waiting for Restore or Discard.
    recovery: Option<Scene>,
    recovery_at: std::time::Instant,
    /// Multi was switched on only to hold a tapped group.
    pub(crate) workspace: Workspace,
    pub(crate) tool: Tool,
    pub(crate) left_tab: LeftTab,
    pub(crate) run: RunState,
    /// Play-mode world. `Some` exactly while `run != Stopped`; Stop drops
    /// it, which is the whole "restore the scene" story because Play
    /// never writes to `scene`.
    physics: Option<PhysicsWorld>,
    script_runner: Option<ainsoft_script::Runner>,
    /// Parsed script for the current Play session; events start
    /// handlers from it.
    script_program: Option<ainsoft_script::Program>,
    script_source: String,
    /// `say_count` already shown in the console.
    said_seen: u64,
    /// Set when an unreadable scene file could not be backed up.
    save_blocked: bool,
    /// Last Euler angles typed in the Inspector, so dragging past 90
    /// degrees is not folded back by the quaternion round trip.
    pub(crate) rotation_cache: Option<(NodeId, Quat, [f32; 3])>,
    /// Set by the Save button; the app clears it after saving.
    pub(crate) save_requested: bool,
    /// Exported game: play only, no editor UI or editing.
    pub(crate) game: bool,
    /// Exported game only: where progress is kept between launches.
    game_save: Option<crate::game_save::GameSave>,
    pub(crate) export_open: bool,
    pub(crate) export: export_dialog::ExportForm,
    /// Rect (egui points) the 3D scene should be drawn into.
    pub(crate) viewport_rect: egui::Rect,
    /// Camera matrix of this frame, to place particles.
    pub(crate) view_proj: ainsoft_core::glam::Mat4,
    pub(crate) ui_rects: Vec<egui::Rect>,
    locked_zoom: Option<f32>,
    pub(crate) show_explorer: bool,
    pub(crate) show_inspector: bool,
    pub(crate) fullscreen: bool,
    panels_before_fullscreen: (bool, bool),
    pub(crate) camera_yaw: f32,
    pub(crate) camera_pitch: f32,
    /// Scale the whole UI so the 1600 x 720 layout fits the screen.
    pub(crate) fit_layout: bool,
    /// Show the old bottom-right diagnostics text as well.
    pub(crate) show_diagnostics: bool,
    pub(crate) explorer_search: String,
    pub(crate) project_files: Vec<String>,
    /// World folders inside the data folder.
    pub(crate) folders: Vec<String>,
    pub(crate) clip_transform: Option<ainsoft_core::Transform>,
    pub(crate) clip_material: Option<ainsoft_core::Material>,
    pub(crate) lobby_filter: u8,
    pub(crate) lobby_search: String,
    pub(crate) lobby_settings: bool,
    pub(crate) lobby_settings_tab: u8,
    pub(crate) audio_volume: f32,
    pub(crate) appearance_gloss: bool,
    pub(crate) files_search: String,
    pub(crate) files_collapsed: u8,
    pub(crate) show_console: bool,
    pub(crate) show_add_menu: bool,
    pub(crate) add_search: String,
    pub(crate) show_ui_add: bool,
    pub(crate) inspector_filter: String,
    pub(crate) open_transform: bool,
    pub(crate) open_material: bool,
    pub(crate) open_mesh: bool,
    pub(crate) open_physics: bool,
    pub(crate) gravity_edit: f32,
    pub(crate) script_console: String,
    pub(crate) script_error: bool,
    undo_stack: Vec<Scene>,
    redo_stack: Vec<Scene>,
    last_seen: Scene,
    last_checkpoint: std::time::Instant,
    /// A gizmo arrow is being dragged (set by the app each frame).
    pub(crate) gizmo_held: bool,
    /// A finger or gizmo was down on the previous checkpoint.
    holding: bool,
    /// The current hold already has its undo step.
    hold_recorded: bool,
    /// Folder holding the world files.
    data_dir: Option<std::path::PathBuf>,
    /// File name of the open world, e.g. `Main.world`.
    pub(crate) current_world: String,
    /// The scene as last written or read, to tell if a save is needed.
    saved_scene: Scene,
    /// Latest save/load message and whether it is an error.
    pub(crate) notice: Option<(String, bool)>,
    /// Surface size the locked zoom was computed for.
    zoom_surface: [u32; 2],
}

impl Default for EditorState {
    fn default() -> Self {
        let scene = Scene::starter();
        let selected = scene
            .nodes()
            .iter()
            .find(|n| n.name == "Cube")
            .or_else(|| scene.nodes().first())
            .map(|n| n.id);
        Self {
            scene,
            selected,
            multi_mode: false,
            group_pick: false,
            multi_selected: Vec::new(),
            locked_nodes: Vec::new(),
            closed_groups: Vec::new(),
            world_closed: false,
            environment_closed: false,
            view_request: None,
            focus_request: None,
            fly_mode: false,
            fly_input: Vec3::ZERO,
            snap_grid: false,
            snap_angle: false,
            snap_surface: false,
            snap_rem: 0.0,
            snap_tool: Tool::Select,
            renaming: None,
            show_commands: false,
            command_search: String::new(),
            recovery: None,
            recovery_at: std::time::Instant::now(),
            workspace: Workspace::Home,
            tool: Tool::Select,
            left_tab: LeftTab::Explorer,
            run: RunState::Stopped,
            physics: None,
            script_runner: None,
            script_program: None,
            script_source: String::new(),
            said_seen: 0,
            save_blocked: false,
            rotation_cache: None,
            save_requested: false,
            game: false,
            game_save: None,
            export_open: false,
            export: Default::default(),
            viewport_rect: egui::Rect::NOTHING,
            view_proj: ainsoft_core::glam::Mat4::IDENTITY,
            ui_rects: Vec::new(),
            locked_zoom: None,
            show_explorer: true,
            show_inspector: true,
            fullscreen: false,
            panels_before_fullscreen: (true, true),
            camera_yaw: 0.61,
            camera_pitch: 0.42,
            fit_layout: true,
            show_diagnostics: false,
            explorer_search: String::new(),
            folders: Vec::new(),
            clip_transform: None,
            clip_material: None,
            project_files: vec![
                "Main.world".into(),
                "main.ae".into(),
                "DefaultEngine.ini".into(),
            ],
            lobby_filter: 0,
            lobby_search: String::new(),
            lobby_settings: false,
            lobby_settings_tab: 0,
            audio_volume: 0.8,
            appearance_gloss: true,
            files_search: String::new(),
            files_collapsed: 0,
            show_console: true,
            show_add_menu: false,
            add_search: String::new(),
            show_ui_add: false,
            inspector_filter: String::new(),
            open_transform: true,
            open_material: true,
            open_mesh: false,
            open_physics: true,
            gravity_edit: -9.81,
            script_console: "ready".to_string(),
            script_error: false,
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            last_seen: Scene::starter(),
            last_checkpoint: std::time::Instant::now() - std::time::Duration::from_secs(2),
            gizmo_held: false,
            holding: false,
            hold_recorded: false,
            data_dir: None,
            current_world: worlds::MAIN_WORLD.to_string(),
            saved_scene: Scene::starter(),
            notice: None,
            zoom_surface: [0, 0],
        }
    }
}

impl EditorState {
    /// True only while stopped. Anything that would change the scene
    /// (gizmo, Delete, Duplicate, Add, Undo/Redo, Inspector transform)
    /// checks this, so a Play session always starts from, and returns
    /// to, the exact scene the user was editing. Paused counts as
    /// playing: the world still exists.
    pub(crate) fn is_editing(&self) -> bool {
        self.run == RunState::Stopped
    }

    /// Play from Stopped builds a fresh world from the current scene;
    /// from Paused it resumes the existing one.
    pub(crate) fn toggle_fullscreen(&mut self) {
        if self.fullscreen {
            self.fullscreen = false;
            self.show_explorer = self.panels_before_fullscreen.0;
            self.show_inspector = self.panels_before_fullscreen.1;
        } else {
            self.panels_before_fullscreen = (self.show_explorer, self.show_inspector);
            self.fullscreen = true;
            self.show_explorer = false;
            self.show_inspector = false;
        }
    }

    /// Exported-game runtime: load `game.pack`, skip the lobby and
    /// editor panels, and start Play immediately.
    pub(crate) fn from_pack(
        bytes: &[u8],
        data_dir: Option<std::path::PathBuf>,
    ) -> Result<Self, String> {
        let mut scene = ainsoft_core::pack::unpack(bytes)?;
        let game_save = data_dir.map(crate::game_save::GameSave::open);
        match &game_save {
            Some(save) => scene.saved_data.clone_from(save.data()),
            None => log::warn!("no writable folder; progress will not be kept"),
        }
        let mut state = Self {
            saved_scene: scene.clone(),
            last_seen: scene.clone(),
            scene,
            game: true,
            game_save,
            workspace: Workspace::Model,
            fullscreen: true,
            show_explorer: false,
            show_inspector: false,
            ..Self::default()
        };
        state.play();
        Ok(state)
    }

    /// A game whose pack cannot be read says so. It must never fall
    /// back to the editor.
    pub(crate) fn broken_game(error: &str) -> Self {
        Self {
            game: true,
            workspace: Workspace::Model,
            notice: Some((format!("This game cannot start: {error}"), true)),
            ..Self::default()
        }
    }

    pub(crate) fn play(&mut self) {
        match self.run {
            RunState::Stopped => {
                self.settle_rename();
                self.physics = Some(PhysicsWorld::from_scene(&self.scene));
                self.script_source = {
                    let mut all = self.scene.script.clone();
                    for node in self.scene.nodes() {
                        if !node.script.trim().is_empty() {
                            all.push('\n');
                            all.push_str(&node.script);
                        }
                    }
                    all
                };
                match ainsoft_script::parse(&self.script_source.clone()) {
                    Ok(program) => {
                        self.script_runner = Some(ainsoft_script::Runner::new(&program));
                        self.script_program = Some(program);
                        self.script_error = false;
                        self.script_console = "playing".to_string();
                    }
                    Err(error) => {
                        self.script_runner = None;
                        self.script_program = None;
                        self.script_error = true;
                        self.script_console = locate_script_error(&self.scene, &error);
                    }
                }
                self.said_seen = 0;
                self.run = RunState::Playing;
            }
            RunState::Paused => self.run = RunState::Playing,
            RunState::Playing => {}
        }
    }

    pub(crate) fn toggle_pause(&mut self) {
        self.run = match self.run {
            RunState::Playing => RunState::Paused,
            RunState::Paused => RunState::Playing,
            RunState::Stopped => RunState::Stopped,
        };
    }

    /// Drops the world; the editor scene was never touched.
    pub(crate) fn stop(&mut self) {
        if let Some(world) = self.physics.take() {
            self.scene.saved_data = world.saved_data;
        }
        self.script_runner = None;
        self.script_program = None;
        self.run = RunState::Stopped;
        crate::audio::stop();
    }

    /// Feeds one frame of real time to physics. Only `Playing` adds
    /// time, so a Pause contributes nothing and Resume has no burst.
    pub(crate) fn advance_physics(&mut self, dt: f32) {
        if self.run != RunState::Playing {
            return;
        }
        let mut source = self.scene.script.clone();
        for node in self.scene.nodes() {
            if !node.script.trim().is_empty() {
                source.push('\n');
                source.push_str(&node.script);
            }
        }
        if source != self.script_source {
            self.script_source = source;
            if let Ok(program) = ainsoft_script::parse(&self.script_source) {
                self.script_runner = Some(ainsoft_script::Runner::new(&program));
                self.script_program = Some(program);
                self.script_error = false;
                self.script_console = "hot reloaded".to_string();
            }
        }
        if let Some(world) = self.physics.as_mut() {
            let steps = world.advance(dt);
            let dt = steps as f32 * crate::physics::STEP;
            world.hud.advance(dt);
            let collisions = world.take_collisions();
            if let (Some(runner), Some(program)) =
                (self.script_runner.as_mut(), &self.script_program)
            {
                for name in collisions {
                    runner.spawn(program, &ainsoft_script::Event::Collide(name));
                }
            }
            let error = match self.script_runner.as_mut() {
                Some(runner) => runner.tick(dt, world).err(),
                None => None,
            };
            if let Some(error) = error {
                self.script_error = true;
                self.script_console = locate_script_error(&self.scene, &error);
            } else if world.say_count != self.said_seen && !self.script_error {
                // An error stays on screen until the next Play.
                if let Some(said) = world.said.last() {
                    self.script_console = said.clone();
                }
            }
            self.said_seen = world.say_count;
            if let Some(save) = self.game_save.as_mut() {
                save.tick(steps as f32 * crate::physics::STEP, &world.saved_data);
            }
        }
        self.report_dropped_handlers();
    }

    pub(crate) fn debug_paused(&self) -> bool {
        self.script_runner
            .as_ref()
            .is_some_and(|runner| runner.is_paused())
    }

    pub(crate) fn debug_step(&mut self) {
        if let Some(runner) = self.script_runner.as_mut() {
            runner.step();
        }
    }

    pub(crate) fn debug_line(&self) -> Option<usize> {
        self.script_runner
            .as_ref()
            .and_then(|runner| runner.paused_line())
    }

    pub(crate) fn debug_resume(&mut self) {
        if let Some(runner) = self.script_runner.as_mut() {
            runner.resume();
        }
    }

    pub(crate) fn debug_variables(&self) -> Vec<(String, String)> {
        self.script_runner
            .as_ref()
            .map(|runner| runner.variables())
            .unwrap_or_default()
    }

    fn report_dropped_handlers(&mut self) {
        let dropped = self
            .script_runner
            .as_mut()
            .is_some_and(|runner| runner.take_dropped());
        if dropped && !self.script_error {
            self.script_console = "too many handlers running: event skipped".to_string();
        }
    }

    /// Starts the script handlers for an event during Play.
    fn fire(&mut self, event: ainsoft_script::Event) {
        if self.run != RunState::Playing {
            return;
        }
        if let (Some(runner), Some(program)) = (self.script_runner.as_mut(), &self.script_program) {
            runner.spawn(program, &event);
        }
        self.report_dropped_handlers();
    }

    /// A key press during Play runs its `on key <name>:` block.
    pub(crate) fn key_object(&mut self, key: &str) {
        self.fire(ainsoft_script::Event::Key(key.to_string()));
    }

    /// A tap on a script button during Play runs `on button <id>:`.
    pub(crate) fn press_button(&mut self, id: &str) {
        self.fire(ainsoft_script::Event::Button(id.to_string()));
    }

    /// A tap on an object during Play runs its `on tap <name>:` block.
    pub(crate) fn tap_object(&mut self, name: &str) {
        self.fire(ainsoft_script::Event::Tap(name.to_string()));
    }

    /// Transform the viewport should draw: simulated while a world
    /// exists and has a body for the node, otherwise the editor value.
    pub(crate) fn display_transform(&self, node: &Node) -> Transform {
        self.physics
            .as_ref()
            .and_then(|world| world.transform(node.id))
            .unwrap_or(node.transform)
    }

    /// Call on every keystroke of a name field. The name is checked once
    /// typing ends, so partial names are not rewritten under the cursor.
    fn note_rename(&mut self, id: NodeId) {
        if self.renaming != Some(id) {
            self.settle_rename();
            self.renaming = Some(id);
        }
    }

    /// Gives a just-renamed object a free, non-empty name, since scripts
    /// find objects by name. Folders are not scriptable and are left alone.
    fn settle_rename(&mut self) {
        let Some(id) = self.renaming.take() else {
            return;
        };
        let Some(node) = self.scene.node(id) else {
            return;
        };
        if node.kind == ainsoft_core::NodeKind::Group {
            return;
        }
        let name = node.name.trim().to_string();
        let clash = self.scene.nodes().iter().any(|n| {
            n.id != id
                && n.kind != ainsoft_core::NodeKind::Group
                && n.name.eq_ignore_ascii_case(&name)
        });
        if !clash && !name.is_empty() {
            return;
        }
        let base = if name.is_empty() { "Object" } else { &name }.to_string();
        if let Some(node) = self.scene.node_mut(id) {
            node.name.clear();
        }
        let free = self.unused_name(&base);
        if let Some(node) = self.scene.node_mut(id) {
            node.name = free;
        }
    }

    fn unused_name(&self, base: &str) -> String {
        // Scripts ignore case, so "cube" and "Cube" are the same name.
        let taken = |name: &str| {
            self.scene
                .nodes()
                .iter()
                .any(|n| n.name.eq_ignore_ascii_case(name))
        };
        if !taken(base) {
            return base.to_string();
        }
        (2..)
            .map(|i| format!("{base} {i}"))
            .find(|name| !taken(name))
            .expect("unbounded range always yields a free name")
    }

    /// Records an undo step for edits made outside `begin_action`. One
    /// drag (finger or gizmo held down) is one step however long it
    /// lasts; other edits, such as typing, group into 800 ms bursts.
    pub(crate) fn checkpoint(&mut self, holding: bool) {
        if holding && !self.holding {
            self.hold_recorded = false;
        }
        self.holding = holding;
        if self.scene == self.last_seen {
            return;
        }
        let merge = if holding {
            self.hold_recorded
        } else {
            self.last_checkpoint.elapsed().as_millis() <= 800
        };
        if !merge {
            self.undo_stack.push(self.last_seen.clone());
            if self.undo_stack.len() > 50 {
                self.undo_stack.remove(0);
            }
        }
        self.redo_stack.clear();
        self.hold_recorded |= holding;
        // Also on merged edits, so the frame after release joins the drag.
        self.last_checkpoint = std::time::Instant::now();
        self.last_seen = self.scene.clone();
    }

    /// Records the scene before a one-shot action (Add, Delete, ...), so
    /// each gets its own undo step however fast they are tapped.
    fn begin_action(&mut self) {
        self.undo_stack.push(self.scene.clone());
        if self.undo_stack.len() > 50 {
            self.undo_stack.remove(0);
        }
        self.redo_stack.clear();
    }

    fn end_action(&mut self) {
        self.last_seen = self.scene.clone();
        self.last_checkpoint = std::time::Instant::now() - std::time::Duration::from_secs(2);
    }

    /// The renderer draws a fixed number of objects, so adding stops there.
    fn is_full(&mut self) -> bool {
        !self.has_room(1)
    }

    fn has_room(&mut self, extra: usize) -> bool {
        let drawn = self
            .scene
            .nodes()
            .iter()
            .filter(|n| {
                !matches!(
                    n.kind,
                    ainsoft_core::NodeKind::Ground | ainsoft_core::NodeKind::Group
                )
            })
            .count();
        let full = drawn + extra > MAX_OBJECTS;
        if full {
            self.script_error = true;
            self.script_console = format!("scene is full ({MAX_OBJECTS} objects)");
            log::warn!("{}", self.script_console);
        }
        !full
    }

    pub(crate) fn can_undo(&self) -> bool {
        self.is_editing() && !self.undo_stack.is_empty()
    }

    pub(crate) fn can_redo(&self) -> bool {
        self.is_editing() && !self.redo_stack.is_empty()
    }

    pub(crate) fn undo(&mut self) {
        if !self.is_editing() {
            return;
        }
        if let Some(previous) = self.undo_stack.pop() {
            self.redo_stack.push(self.scene.clone());
            self.scene = previous;
            self.gravity_edit = self.scene.gravity;
            self.last_checkpoint = std::time::Instant::now() - std::time::Duration::from_secs(2);
            self.last_seen = self.scene.clone();
            self.prune_selection();
        }
    }

    pub(crate) fn redo(&mut self) {
        if !self.is_editing() {
            return;
        }
        if let Some(next) = self.redo_stack.pop() {
            self.undo_stack.push(self.scene.clone());
            self.scene = next;
            self.gravity_edit = self.scene.gravity;
            self.last_checkpoint = std::time::Instant::now() - std::time::Duration::from_secs(2);
            self.last_seen = self.scene.clone();
            self.prune_selection();
        }
    }

    /// First place along +X where a unit cube overlaps nothing.
    fn free_spot(&self) -> Vec3 {
        let mut spot = Vec3::new(0.0, 0.5, 0.0);
        let blocked = |spot: Vec3| {
            self.scene.nodes().iter().any(|n| {
                let reach = n.transform.scale * 0.5 + Vec3::splat(0.5);
                !matches!(
                    n.kind,
                    ainsoft_core::NodeKind::Ground | ainsoft_core::NodeKind::Group
                ) && (n.transform.position - spot).abs().cmplt(reach).all()
            })
        };
        // Bounded: MAX_OBJECTS objects of size 10 span less than this.
        for _ in 0..30_000 {
            if !blocked(spot) {
                break;
            }
            spot.x += 0.25;
        }
        spot
    }

    pub(crate) fn add_shape(&mut self, kind: ainsoft_core::NodeKind, base: &str) {
        if !self.is_editing() || self.is_full() {
            return;
        }
        self.begin_action();
        let name = self.unused_name(base);
        let mut position = self.free_spot();
        if kind == ainsoft_core::NodeKind::Capsule {
            // Taller than the other shapes: rest it on the ground.
            position.y = 0.65;
        }
        let id = self
            .scene
            .add_node(name, None, Transform::from_position(position));
        if let Some(node) = self.scene.node_mut(id) {
            node.kind = kind;
        }
        self.select_all_of(vec![id]);
        self.end_action();
    }

    pub(crate) fn add_cube(&mut self) {
        if !self.is_editing() || self.is_full() {
            return;
        }
        self.begin_action();
        let name = self.unused_name("Cube");
        let position = self.free_spot();
        let id = self
            .scene
            .add_node(name, None, Transform::from_position(position));
        self.select_all_of(vec![id]);
        self.end_action();
    }

    /// Copies every selected node, with its children, as one undo step.
    pub(crate) fn duplicate_selected(&mut self) {
        if !self.is_editing() {
            return;
        }
        let picked: Vec<NodeId> = self
            .targets()
            .into_iter()
            .filter(|id| {
                self.scene
                    .node(*id)
                    .is_some_and(|n| n.kind != ainsoft_core::NodeKind::Ground)
            })
            .collect();
        let roots = hierarchy::roots(&self.scene, &picked);
        let shapes = roots
            .iter()
            .flat_map(|id| std::iter::once(*id).chain(hierarchy::descendants(&self.scene, *id)))
            .filter(|id| {
                self.scene
                    .node(*id)
                    .is_some_and(|n| n.kind != ainsoft_core::NodeKind::Group)
            })
            .count();
        if roots.is_empty() || !self.has_room(shapes) {
            return;
        }
        self.begin_action();
        let source = self.scene.clone();
        let mut copies = Vec::new();
        for root in roots {
            let Some(parent) = source.node(root).map(|n| n.parent) else {
                continue;
            };
            let made = hierarchy::copy_subtree(&source, root, &mut self.scene, parent);
            for (old, new) in made {
                let Some(was) = source.node(old) else {
                    continue;
                };
                let base = if old == root {
                    format!("{} Copy", was.name)
                } else {
                    was.name.clone()
                };
                if let Some(node) = self.scene.node_mut(new) {
                    node.name.clear();
                }
                let name = self.unused_name(&base);
                if let Some(node) = self.scene.node_mut(new) {
                    node.name = name;
                    if node.kind != ainsoft_core::NodeKind::Group {
                        node.transform.position.x += 1.0;
                    }
                }
                if old == root {
                    copies.push(new);
                }
            }
        }
        self.select_all_of(copies);
        self.end_action();
    }

    /// Replaces the scene with the one stored at `path`. A missing file is
    /// normal on first run; a damaged one is logged and ignored.
    pub(crate) fn load_scene_file(&mut self, path: &std::path::Path) -> bool {
        let text = match std::fs::read_to_string(path) {
            Ok(text) => text,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return false,
            Err(error) => {
                log::warn!("cannot read {}: {error}", path.display());
                self.keep_unreadable(path);
                return false;
            }
        };
        match Scene::from_json(&text) {
            Ok(scene) => {
                self.gravity_edit = scene.gravity;
                self.last_seen = scene.clone();
                self.scene = scene;
                self.reset_selection();
                self.undo_stack.clear();
                self.redo_stack.clear();
                self.saved_scene = self.scene.clone();
                self.save_blocked = false;
                true
            }
            Err(error) => {
                log::warn!("ignoring damaged scene {}: {error}", path.display());
                self.keep_unreadable(path);
                false
            }
        }
    }

    /// Copies a file that would not load to a new name before Save can
    /// replace it. If even that fails, Save is disabled.
    fn keep_unreadable(&mut self, path: &std::path::Path) {
        let backup = (1..1000)
            .map(|i| path.with_extension(format!("unreadable-{i}")))
            .find(|candidate| !candidate.exists());
        let copied = backup.filter(|backup| std::fs::copy(path, backup).is_ok());
        self.script_error = true;
        self.script_console = match &copied {
            Some(backup) => format!("scene did not load; original kept as {}", backup.display()),
            None => "scene did not load; Save is off to protect the file".to_string(),
        };
        self.save_blocked = copied.is_none();
        self.notice = Some((self.script_console.clone(), true));
    }

    /// Writes the scene next to `path` first, then renames it over the old
    /// file, so a crash mid-write cannot destroy the previous save.
    pub(crate) fn save_scene_file(&self, path: &std::path::Path) -> std::io::Result<()> {
        if self.save_blocked {
            return Err(std::io::Error::other("Save is off to protect the file"));
        }
        write_scene(&self.scene, path)
    }

    pub(crate) fn delete_selected(&mut self) {
        self.delete_nodes(&self.targets());
    }

    pub(crate) fn delete_node(&mut self, id: NodeId) {
        self.delete_nodes(&[id]);
    }

    /// Deletes the unlocked nodes among `ids` as one undo step. A node
    /// with a locked descendant stays too, since deleting it takes both.
    fn delete_nodes(&mut self, ids: &[NodeId]) {
        let doomed: Vec<_> = ids
            .iter()
            .copied()
            .filter(|id| self.scene.node(*id).is_some())
            .filter(|id| {
                !self.locked_nodes.iter().any(|locked| {
                    let mut at = Some(*locked);
                    while let Some(node) = at {
                        if node == *id {
                            return true;
                        }
                        at = self.scene.node(node).and_then(|n| n.parent);
                    }
                    false
                })
            })
            .collect();
        if !self.is_editing() || doomed.is_empty() {
            return;
        }
        self.begin_action();
        for id in doomed {
            self.scene.remove_node(id);
        }
        self.remove_empty_groups();
        self.prune_selection();
        self.end_action();
    }

    /// Hides every node in `ids` if any is visible, else shows them all.
    pub(crate) fn toggle_visible_many(&mut self, ids: &[NodeId]) {
        if !self.is_editing() || ids.is_empty() {
            return;
        }
        let show = !ids
            .iter()
            .any(|id| self.scene.node(*id).is_some_and(|n| n.visible));
        self.begin_action();
        for id in ids {
            if let Some(node) = self.scene.node_mut(*id) {
                node.visible = show;
            }
        }
        self.end_action();
    }

    pub(crate) fn toggle_visible(&mut self, id: NodeId) {
        if !self.is_editing() || self.scene.node(id).is_none() {
            return;
        }
        self.begin_action();
        if let Some(node) = self.scene.node_mut(id) {
            node.visible = !node.visible;
        }
        self.end_action();
    }

    /// False while a tab covers the 3D view, so touches must not reach it.
    pub(crate) fn viewport_active(&self) -> bool {
        self.workspace != Workspace::Script
            && self.workspace != Workspace::Home
            && self.workspace != Workspace::Ui
    }
}

/// Play joins the world script and every node script; this turns a
/// line of that joined text back into the script it came from.
fn locate_script_error(scene: &Scene, error: &ainsoft_script::ScriptError) -> String {
    let mut line = error.line;
    let mut before = scene.script.split('\n').count();
    if line <= before {
        return error.to_string();
    }
    line -= before;
    for node in scene.nodes() {
        if node.script.trim().is_empty() {
            continue;
        }
        before = node.script.split('\n').count();
        if line <= before {
            return format!("{} script, line {line}: {}", node.name, error.message);
        }
        line -= before;
    }
    error.to_string()
}

/// Writes `scene` beside `path`, flushes it to disk, then renames it over
/// the old file.
fn write_scene(scene: &Scene, path: &std::path::Path) -> std::io::Result<()> {
    use std::io::Write;
    let json = scene.to_json().map_err(std::io::Error::other)?;
    let tmp = path.with_extension("tmp");
    let mut file = std::fs::File::create(&tmp)?;
    file.write_all(json.as_bytes())?;
    file.sync_all()?;
    std::fs::rename(&tmp, path)
}

/// Draws the whole editor for one egui pass.
pub(crate) fn show(ctx: &egui::Context, state: &mut EditorState, info: &FrameInfo) {
    theme::apply_once(ctx);
    // Fit the 1600 x 720 design to the screen, then hold that zoom so
    // small surface wobbles (system bars, tool switches) never rescale
    // the layout. Two rules make the lock safe:
    // - never lock from an invalid first frame (surface not ready yet),
    //   or the UI stays at native size forever and the viewport gets
    //   squeezed between the two side panels;
    // - re-fit when the screen really changes (rotation, split screen):
    //   more than 12% away from the wanted zoom.
    if state.fit_layout {
        let [w, h] = info.surface_px;
        if w > h && h > 0 && info.native_ppp > 0.0 {
            let target = (w as f32 / DESIGN_W)
                .min(h as f32 / DESIGN_H)
                .clamp(0.5, 4.0);
            let wanted = target / info.native_ppp;
            // Re-fit only for a real size change (split screen, fold),
            // not for small wobbles such as system bars.
            let refit = state.locked_zoom.is_none_or(|locked| {
                state.zoom_surface != info.surface_px && (wanted / locked - 1.0).abs() > 0.12
            });
            if refit {
                state.locked_zoom = Some(wanted);
                state.zoom_surface = info.surface_px;
            }
        }
        if let Some(zoom) = state.locked_zoom {
            if (ctx.zoom_factor() - zoom).abs() > 0.001 {
                ctx.set_zoom_factor(zoom);
            }
        }
    } else if state.locked_zoom.take().is_some() {
        ctx.set_zoom_factor(1.0);
    }
    if state.game {
        viewport::show_game(ctx, state);
        return;
    }
    // Panel order matters: top/bottom, then sides, then the center.
    let was_home = state.workspace == Workspace::Home;
    ctx.root_ui(|ui| {
        recovery::show(ui.ctx(), state);
        if state.workspace == Workspace::Home {
            lobby::show(ui, state);
            state.ui_rects.clear();
            return;
        }
        top_bar::show(ui, state, info);
        export_dialog::show(ui, state);
        status_bar::show(ui, state, info);
        if state.workspace == Workspace::Script {
            script::show(ui, state);
        } else if state.workspace == Workspace::Ui {
            ui_editor::show(ui, state);
        } else {
            explorer::show(ui, state);
            inspector::show(ui, state);
            viewport::show(ui, state);
            add_menu::show(ui.ctx(), state);
        }
        commands::show(ui.ctx(), state);
        if !state.viewport_active() {
            state.ui_rects.clear();
        }
    });
    if state.is_editing() {
        state.scene.gravity = state.gravity_edit;
        if !ctx.egui_wants_keyboard_input() {
            state.settle_rename();
        }
    }
    // Leaving for the lobby keeps the work.
    if !was_home && state.workspace == Workspace::Home {
        state.autosave();
    }
    let holding = state.gizmo_held || ctx.input(|input| input.pointer.any_down());
    state.checkpoint(holding);
    if !holding {
        state.tick_recovery();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Draws every workspace and popup once, to catch panics in layout.
    #[test]
    fn every_screen_draws() {
        let ctx = egui::Context::default();
        let mut state = EditorState {
            fly_mode: true,
            show_commands: true,
            recovery: Some(Scene::starter()),
            ..Default::default()
        };
        state.group_selected();
        let info = FrameInfo {
            fps: 60.0,
            frame_ms: 16.0,
            backend_name: "test",
            adapter_name: "test",
            surface_px: [1600, 720],
            native_ppp: 1.0,
        };
        for workspace in [
            Workspace::Home,
            Workspace::Model,
            Workspace::Ui,
            Workspace::Script,
        ] {
            state.workspace = workspace;
            for _ in 0..3 {
                let input = egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(1600.0, 720.0),
                    )),
                    ..Default::default()
                };
                let mut out = ctx.run_pass(input, |c| show(c, &mut state, &info));
                out.textures_delta.clear();
            }
        }
    }

    #[test]
    fn starter_selects_the_cube() {
        let state = EditorState::default();
        let id = state.selected.expect("something is selected");
        assert_eq!(state.scene.node(id).expect("exists").name, "Cube");
    }

    #[test]
    fn added_nodes_get_unique_names() {
        let mut state = EditorState::default();
        state.add_cube();
        state.add_cube();
        let mut names: Vec<_> = state.scene.nodes().iter().map(|n| n.name.clone()).collect();
        let total = names.len();
        names.sort();
        names.dedup();
        assert_eq!(names.len(), total);
    }

    #[test]
    fn duplicate_copies_material_and_selects_the_copy() {
        let mut state = EditorState::default();
        let original = state.selected.expect("selected");
        state
            .scene
            .node_mut(original)
            .expect("exists")
            .material
            .roughness = 0.35;
        state.duplicate_selected();
        let copy = state.selected.expect("copy selected");
        assert_ne!(copy, original);
        assert_eq!(
            state.scene.node(copy).expect("exists").material.roughness,
            0.35
        );
    }

    #[test]
    fn save_then_load_round_trips() {
        let dir = std::env::temp_dir().join(format!("ainsoft-save-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("temp dir");
        let path = dir.join("scene.ainsoft.json");
        let mut state = EditorState::default();
        state.add_cube();
        state.save_scene_file(&path).expect("saves");
        let mut loaded = EditorState::default();
        loaded.load_scene_file(&path);
        assert_eq!(loaded.scene, state.scene);
        // A missing or damaged file leaves the scene untouched.
        std::fs::write(&path, "not json").expect("write");
        let before = loaded.scene.clone();
        loaded.load_scene_file(&path);
        assert_eq!(loaded.scene, before);
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn delete_clears_selection() {
        let mut state = EditorState::default();
        state.delete_selected();
        assert!(state.selected.is_none());
        assert_eq!(state.scene.nodes().len(), 3);
    }

    fn cube_id(state: &EditorState) -> NodeId {
        state
            .scene
            .nodes()
            .iter()
            .find(|n| n.name == "Cube")
            .expect("starter has a cube")
            .id
    }

    /// Starter cube sits at y=0.5 on the ground; lift it to y=3 so Play
    /// has something to simulate.
    fn state_with_cube_at_y3() -> (EditorState, NodeId) {
        let mut state = EditorState::default();
        let id = cube_id(&state);
        state.scene.node_mut(id).expect("exists").transform.position = Vec3::new(0.0, 3.0, 0.0);
        state.scene.script = "on start:\n".to_string();
        (state, id)
    }

    #[test]
    fn play_simulates_without_touching_the_scene_and_stop_restores() {
        let (mut state, id) = state_with_cube_at_y3();
        let before = state.scene.clone();

        state.play();
        assert_eq!(state.run, RunState::Playing);
        for _ in 0..120 {
            state.advance_physics(crate::physics::STEP);
        }
        let node = state.scene.node(id).expect("exists").clone();
        let y = state.display_transform(&node).position.y;
        assert!((y - 0.5).abs() < 0.02, "cube landed at y={y}");
        assert_eq!(state.scene, before, "Play must not write to the scene");

        state.stop();
        assert_eq!(state.run, RunState::Stopped);
        let node = state.scene.node(id).expect("exists").clone();
        assert_eq!(state.display_transform(&node).position.y, 3.0);
        assert_eq!(state.scene, before);
    }

    #[test]
    fn hot_reload_replaces_the_running_script() {
        let mut state = EditorState::default();
        state.scene.script = "on start:\n    say first\n".to_string();
        state.play();
        state.advance_physics(crate::physics::STEP);
        state.scene.script = "on start:\n    say second\n".to_string();
        state.advance_physics(crate::physics::STEP);
        state.advance_physics(crate::physics::STEP);
        assert_eq!(state.script_console, "second");
        state.stop();
    }

    #[test]
    fn tap_during_play_runs_tap_block_and_jumps() {
        let mut state = EditorState::default();
        let id = cube_id(&state);
        state.scene.script =
            "on start:\n    say start\non tap cube:\n    cube jump 5\n".to_string();
        state.play();
        for _ in 0..30 {
            state.advance_physics(crate::physics::STEP);
        }
        let y_before = state
            .display_transform(&state.scene.node(id).unwrap().clone())
            .position
            .y;
        state.tap_object("Cube");
        for _ in 0..12 {
            state.advance_physics(crate::physics::STEP);
        }
        let y_after = state
            .display_transform(&state.scene.node(id).unwrap().clone())
            .position
            .y;
        assert!(
            y_after > y_before + 0.5,
            "tap jump: y {y_before} -> {y_after}"
        );
        // Scene itself untouched, and taps do nothing while stopped.
        state.stop();
        state.tap_object("Cube");
        assert!(state.script_runner.is_none());
    }

    #[test]
    fn key_and_collide_blocks_run_during_play() {
        let (mut state, _) = state_with_cube_at_y3();
        state.scene.script = "on key space:\n    say key\non collide cube:\n    say hit\n".into();
        state.play();
        state.key_object("space");
        state.advance_physics(crate::physics::STEP);
        assert_eq!(state.script_console, "key");
        // The cube falls onto the ground (no event) and nothing else.
        for _ in 0..120 {
            state.advance_physics(crate::physics::STEP);
        }
        assert_eq!(state.script_console, "key");
        state.stop();

        let mut falling = state.scene.nodes()[1].clone();
        falling.transform.position.y = 6.0;
        let id = state.scene.add_node("Box", None, falling.transform);
        state.scene.node_mut(id).expect("box").physics = falling.physics;
        state.play();
        for _ in 0..180 {
            state.advance_physics(crate::physics::STEP);
        }
        assert_eq!(state.script_console, "hit");
    }

    #[test]
    fn pause_adds_no_time_and_resume_continues() {
        let (mut state, id) = state_with_cube_at_y3();
        state.play();
        state.advance_physics(crate::physics::STEP * 3.0);
        let y_at = |state: &EditorState| {
            let node = state.scene.node(id).expect("exists").clone();
            state.display_transform(&node).position.y
        };
        state.toggle_pause();
        let paused_y = y_at(&state);
        state.advance_physics(10.0);
        assert_eq!(y_at(&state), paused_y);
        state.toggle_pause();
        state.advance_physics(crate::physics::STEP * 2.0);
        assert!(y_at(&state) < paused_y);
    }

    #[test]
    fn runtime_loads_pack_and_plays() {
        let bytes = ainsoft_core::pack::pack(&Scene::starter()).expect("pack");
        let state = EditorState::from_pack(&bytes, None).expect("runtime");
        assert_eq!(state.run, RunState::Playing);
        assert!(state.game && state.fullscreen);
        assert!(EditorState::from_pack(b"nope", None).is_err());
    }

    #[test]
    fn exported_game_has_no_editor_ui() {
        let bytes = ainsoft_core::pack::pack(&Scene::starter()).expect("pack");
        for mut state in [
            EditorState::from_pack(&bytes, None).expect("runtime"),
            EditorState::broken_game("damaged"),
        ] {
            let ctx = egui::Context::default();
            let info = FrameInfo {
                fps: 60.0,
                frame_ms: 16.0,
                backend_name: "test",
                adapter_name: "test",
                surface_px: [1600, 720],
                native_ppp: 1.0,
            };
            for _ in 0..3 {
                let input = egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(1600.0, 720.0),
                    )),
                    ..Default::default()
                };
                let mut out = ctx.run_pass(input, |ctx| show(ctx, &mut state, &info));
                out.textures_delta.clear();
            }
            // No toolbar or panel: the game owns the whole screen,
            // and nothing on it can take a tap away from the game.
            assert_eq!(state.viewport_rect.width(), 1600.0);
            assert_eq!(state.viewport_rect.height(), 720.0);
            assert!(state.ui_rects.is_empty());
        }
    }

    #[test]
    fn scene_edits_are_blocked_while_playing_and_paused() {
        let (mut state, _) = state_with_cube_at_y3();
        // Real history, so a blocked Undo/Redo has something to (not) apply.
        state.undo_stack.push(Scene::starter());
        state.redo_stack.push(Scene::starter());
        assert!(state.can_undo() && state.can_redo());
        state.play();
        let before = state.scene.clone();
        let selected = state.selected;
        for _ in 0..2 {
            state.add_cube();
            state.duplicate_selected();
            state.delete_selected();
            state.undo();
            state.redo();
            assert!(!state.can_undo() && !state.can_redo());
            assert_eq!(state.scene, before);
            assert_eq!(state.selected, selected);
            state.toggle_pause();
        }
        state.stop();
        state.add_cube();
        assert_eq!(state.scene.nodes().len(), before.nodes().len() + 1);
    }

    #[test]
    fn sphere_uses_physics_transform_in_play() {
        let (mut state, _) = state_with_cube_at_y3();
        state.play();
        state.advance_physics(1.0);
        let sphere = state
            .scene
            .nodes()
            .iter()
            .find(|n| n.kind == ainsoft_core::NodeKind::Sphere)
            .expect("starter has a sphere")
            .clone();
        assert!(state.display_transform(&sphere).position.y <= sphere.transform.position.y);
    }
}

#[cfg(test)]
mod regression_tests {
    use super::*;

    fn id(state: &EditorState, name: &str) -> NodeId {
        let node = state.scene.nodes().iter().find(|n| n.name == name);
        node.expect("node").id
    }

    fn step(state: &mut EditorState, frames: u32) {
        for _ in 0..frames {
            state.advance_physics(crate::physics::STEP);
        }
    }

    fn position(state: &EditorState, id: NodeId) -> Vec3 {
        let node = state.scene.node(id).expect("node");
        state.display_transform(node).position
    }

    fn frame(ctx: &egui::Context, state: &mut EditorState) {
        let info = FrameInfo {
            fps: 60.0,
            frame_ms: 16.0,
            backend_name: "test",
            adapter_name: "test",
            surface_px: [1600, 720],
            native_ppp: 1.0,
        };
        let mut out = ctx.run_pass(egui::RawInput::default(), |ctx| show(ctx, state, &info));
        out.textures_delta.clear();
    }

    #[test]
    fn exported_game_progress_survives_a_restart() {
        let dir = std::env::temp_dir().join(format!("ainsoft-save-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("dir");
        let _ = std::fs::remove_file(dir.join("save.json"));
        let bytes = ainsoft_core::pack::pack(&ainsoft_core::Scene::starter()).expect("pack");
        let launch = || EditorState::from_pack(&bytes, Some(dir.clone())).expect("game");
        let saved = |state: &EditorState| {
            let world = state.physics.as_ref().expect("playing");
            world.saved_data.get("coins").cloned()
        };
        let set = |state: &mut EditorState, value: &str| {
            let world = state.physics.as_mut().expect("playing");
            world.saved_data.insert("coins".into(), value.into());
        };

        let mut game = launch();
        set(&mut game, "1");
        step(&mut game, 1);
        assert_eq!(saved(&launch()).as_deref(), Some("1"));

        // A change inside the write gap is flushed when backgrounded.
        set(&mut game, "2");
        step(&mut game, 1);
        assert_eq!(saved(&launch()).as_deref(), Some("1"));
        assert!(game.autosave());
        assert_eq!(saved(&launch()).as_deref(), Some("2"));

        std::fs::write(dir.join("save.json"), "not json").expect("write");
        assert_eq!(saved(&launch()), None);
        let kept = std::fs::read_to_string(dir.join("save.damaged")).expect("kept");
        assert_eq!(kept, "not json");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn gravity_change_can_be_undone_and_redone() {
        let ctx = egui::Context::default();
        let mut state = EditorState::default();
        frame(&ctx, &mut state);
        state.gravity_edit = -1.0;
        frame(&ctx, &mut state);
        state.undo();
        frame(&ctx, &mut state);
        assert_eq!(state.scene.gravity, -9.81);
        state.redo();
        frame(&ctx, &mut state);
        assert_eq!(state.scene.gravity, -1.0);
    }

    #[test]
    fn quick_actions_undo_one_at_a_time() {
        let mut state = EditorState::default();
        state.add_cube();
        state.checkpoint(false);
        state.add_cube();
        state.checkpoint(false);
        state.undo();
        assert_eq!(state.scene.nodes().len(), 5);
        state.undo();
        assert_eq!(state.scene.nodes().len(), 4);
    }

    #[test]
    fn multi_and_lock_ui_draws_without_panicking() {
        let ctx = egui::Context::default();
        let mut state = EditorState {
            workspace: Workspace::Model,
            ..EditorState::default()
        };
        state.set_multi(true);
        state.pick(Some(id(&state, "Sphere")));
        for _ in 0..3 {
            frame(&ctx, &mut state);
        }
        state.toggle_lock_targets();
        for _ in 0..3 {
            frame(&ctx, &mut state);
        }
        assert!(state.all_targets_locked());
    }

    #[test]
    fn adding_stops_at_the_renderer_limit() {
        let mut state = EditorState::default();
        for _ in 0..MAX_OBJECTS + 5 {
            state.add_cube();
        }
        // Plus the ground, which is not a drawn object.
        assert_eq!(state.scene.nodes().len(), MAX_OBJECTS + 1);
    }

    #[test]
    fn node_script_errors_use_their_own_line_numbers() {
        let mut state = EditorState::default();
        state.scene.script = "on start:\n    say a".to_string();
        let cube = id(&state, "Cube");
        state.scene.node_mut(cube).expect("cube").script = "on start:\n    cube jupm 5".to_string();
        state.play();
        assert!(
            state.script_console.starts_with("Cube script, line 2:"),
            "{}",
            state.script_console
        );
    }

    #[test]
    fn group_tree_draws_in_every_fold_state() {
        let ctx = egui::Context::default();
        let mut state = EditorState {
            workspace: Workspace::Model,
            ..Default::default()
        };
        state.set_multi(true);
        state.pick(Some(id(&state, "Sphere")));
        state.group_selected();
        let group = id(&state, "Group");
        for (world, environment, closed) in [
            (false, false, false),
            (false, true, true),
            (true, false, false),
        ] {
            state.world_closed = world;
            state.environment_closed = environment;
            state.closed_groups = if closed { vec![group] } else { Vec::new() };
            frame(&ctx, &mut state);
        }
        assert!(state.group_selected_fully(group));
    }

    #[test]
    fn script_tab_turns_the_viewport_off() {
        let mut state = EditorState::default();
        // Lobby (Home) covers the viewport on first open.
        assert!(!state.viewport_active());
        state.workspace = Workspace::Model;
        assert!(state.viewport_active());
        state.workspace = Workspace::Script;
        assert!(!state.viewport_active());
    }

    #[test]
    fn save_never_destroys_a_file_that_failed_to_load() {
        let dir = std::env::temp_dir().join(format!("ainsoft-keep-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("temp dir");
        let path = dir.join("scene.ainsoft.json");
        std::fs::write(&path, "not json").expect("write");
        let mut state = EditorState::default();
        state.load_scene_file(&path);
        assert!(state.save_scene_file(&path).is_ok());
        let backup = path.with_extension("unreadable-1");
        assert_eq!(std::fs::read_to_string(backup).expect("backup"), "not json");
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn tap_error_stays_in_the_console() {
        let mut state = EditorState::default();
        state.scene.script =
            "on start:\n    say hello\non tap cube:\n    ghost jump 1\n".to_string();
        state.play();
        step(&mut state, 3);
        state.tap_object("Cube");
        step(&mut state, 3);
        assert!(state.script_error);
        assert!(state.script_console.contains("ghost"));
    }

    #[test]
    fn small_stacked_cubes_are_not_pushed_apart() {
        let mut state = EditorState::default();
        let low = id(&state, "Cube");
        let node = state.scene.node_mut(low).expect("cube");
        node.transform.scale = Vec3::splat(0.5);
        node.transform.position = Vec3::new(5.0, 0.25, 0.0);
        let mut top = node.transform;
        top.position.y = 0.75;
        let top = state.scene.add_node("Top", None, top);
        state.play();
        assert_eq!(position(&state, top).x, 5.0);
    }

    #[test]
    fn script_moves_respect_the_ground_without_lifting_it() {
        let mut state = EditorState::default();
        state.scene.script =
            "on start:\n    ground move down 2\n    cube move down 9\n".to_string();
        let ground = id(&state, "Ground");
        let cube = id(&state, "Cube");
        state.scene.node_mut(cube).expect("cube").transform.scale = Vec3::splat(4.0);
        state
            .scene
            .node_mut(cube)
            .expect("cube")
            .transform
            .position
            .y = 2.0;
        state.play();
        step(&mut state, 1);
        assert_eq!(position(&state, ground).y, -2.0);
        assert!(position(&state, cube).y > 1.9);
    }

    #[test]
    fn duplicate_names_pick_the_first_node_in_play() {
        let mut state = EditorState::default();
        let first = id(&state, "Cube");
        let other = Transform::from_position(Vec3::new(8.0, 0.5, 0.0));
        let second = state.scene.add_node("cube", None, other);
        state.scene.script = "on start:\n    cube move up 3\n".to_string();
        state.play();
        step(&mut state, 1);
        assert!(position(&state, first).y > 3.0);
        assert!(position(&state, second).y < 1.0);
    }

    #[test]
    fn renaming_to_a_taken_name_gets_a_free_one() {
        let mut state = EditorState::default();
        let sphere = id(&state, "Sphere");
        state.scene.node_mut(sphere).unwrap().name = "cube".into();
        state.note_rename(sphere);
        state.settle_rename();
        assert_eq!(state.scene.node(sphere).unwrap().name, "cube 2");
    }
}
