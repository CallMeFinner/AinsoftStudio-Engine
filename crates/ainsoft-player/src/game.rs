//! The loaded game: its scene, the running session and the save file.

use std::path::PathBuf;

use ainsoft_core::glam::Mat4;
use ainsoft_core::{NodeId, Scene};
use ainsoft_runtime::play::Play;
use ainsoft_runtime::zoom::ZoomLock;

use crate::game_save::GameSave;

pub(crate) struct Game {
    pub(crate) scene: Scene,
    /// `None` only when the pack could not be read.
    pub(crate) play: Option<Play>,
    save: Option<GameSave>,
    error: Option<String>,
    zoom: ZoomLock,
}

impl Game {
    /// Loads the pack and starts playing. A pack that cannot be read
    /// gives a game that only says so.
    pub(crate) fn open(pack: Option<&[u8]>, data_dir: Option<PathBuf>) -> Self {
        let loaded = pack
            .ok_or_else(|| "there is no game in this app".to_string())
            .and_then(ainsoft_core::pack::unpack);
        let mut scene = match loaded {
            Ok(scene) => scene,
            Err(error) => {
                log::error!("game not loaded: {error}");
                return Self {
                    scene: Scene::new("Empty"),
                    play: None,
                    save: None,
                    error: Some(format!("This game cannot start: {error}")),
                    zoom: ZoomLock::default(),
                };
            }
        };
        let save = data_dir.map(GameSave::open);
        match &save {
            Some(save) => scene.saved_data.clone_from(save.data()),
            None => log::warn!("no writable folder; progress will not be kept"),
        }
        let mut session = Play::start(&scene);
        session.ignore_breakpoints();
        let play = Some(session);
        let mut game = Self {
            scene,
            play,
            save,
            error: None,
            zoom: ZoomLock::default(),
        };
        game.log_messages();
        game
    }

    /// There is no console here, so script errors go to the log.
    fn log_messages(&mut self) {
        if let Some(message) = self.play.as_mut().and_then(Play::take_message) {
            if message.error {
                log::warn!("script: {}", message.text);
            }
        }
    }

    pub(crate) fn advance(&mut self, dt: f32) {
        if let Some(play) = self.play.as_mut() {
            let simulated = play.advance(&self.scene, dt);
            if let Some(save) = self.save.as_mut() {
                save.tick(simulated, play.saved_data());
            }
        }
        self.log_messages();
    }

    /// Writes progress now; call before Android may kill the app.
    pub(crate) fn flush(&mut self) {
        if let (Some(save), Some(play)) = (self.save.as_mut(), self.play.as_ref()) {
            save.flush(play.saved_data());
        }
    }

    pub(crate) fn key(&mut self, name: &str) {
        if let Some(play) = self.play.as_mut() {
            play.key(name);
        }
        self.log_messages();
    }

    /// A press on a canvas button.
    pub(crate) fn button(&mut self, id: &str) {
        if let Some(play) = self.play.as_mut() {
            play.button(id);
        }
        self.log_messages();
    }

    /// A tap on an object in the 3D view.
    pub(crate) fn tap(&mut self, id: NodeId) {
        let name = self.scene.node(id).map(|node| node.name.clone());
        if let (Some(play), Some(name)) = (self.play.as_mut(), name) {
            play.tap(&name);
        }
        self.log_messages();
    }

    /// One egui pass over the whole screen. Returns the rect the 3D
    /// view fills; HUD buttons are listed in `ui_rects`.
    pub(crate) fn show(
        &mut self,
        ctx: &egui::Context,
        surface_px: [u32; 2],
        native_ppp: f32,
        view_proj: impl Fn(f32) -> Mat4,
        ui_rects: &mut Vec<egui::Rect>,
    ) -> egui::Rect {
        self.zoom.fit(ctx, surface_px, native_ppp);
        ui_rects.clear();
        let mut view = egui::Rect::NOTHING;
        let mut pressed = None;
        ctx.root_ui(|ui| {
            egui::CentralPanel::default()
                .frame(egui::Frame::new())
                .show(ui, |ui| {
                    view = ui.max_rect();
                    if let Some(play) = self.play.as_ref() {
                        ainsoft_runtime::draw::canvas_elements(ctx, &self.scene, view);
                        pressed = ainsoft_runtime::draw::script_hud(
                            ctx,
                            play,
                            view_proj(view.aspect_ratio()),
                            view,
                            ui_rects,
                        );
                    }
                    if let Some(message) = &self.error {
                        ui.centered_and_justified(|ui| ui.label(message));
                    }
                });
        });
        if let (Some(play), Some(id)) = (self.play.as_mut(), pressed) {
            play.button(&id);
            self.log_messages();
        }
        view
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pack(scene: &Scene) -> Vec<u8> {
        ainsoft_core::pack::pack(scene).expect("pack")
    }

    fn draw(game: &mut Game) -> (egui::Rect, Vec<egui::Rect>) {
        let ctx = egui::Context::default();
        let mut rects = Vec::new();
        let mut view = egui::Rect::NOTHING;
        for _ in 0..3 {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(1600.0, 720.0),
                )),
                ..Default::default()
            };
            let mut out = ctx.run_pass(input, |ctx| {
                view = game.show(ctx, [1600, 720], 1.0, |_| Mat4::IDENTITY, &mut rects);
            });
            out.textures_delta.clear();
        }
        (view, rects)
    }

    #[test]
    fn a_pack_starts_playing_full_screen() {
        let mut game = Game::open(Some(&pack(&Scene::starter())), None);
        assert!(game.play.is_some());
        let (view, rects) = draw(&mut game);
        assert_eq!(view.size(), egui::vec2(1600.0, 720.0));
        assert!(rects.is_empty());
    }

    #[test]
    fn a_missing_or_damaged_pack_says_so() {
        for bytes in [None, Some(&b"nope"[..])] {
            let mut game = Game::open(bytes, None);
            assert!(game.play.is_none() && game.error.is_some());
            draw(&mut game);
        }
    }

    #[test]
    fn script_button_runs_and_takes_its_area() {
        let mut scene = Scene::starter();
        scene.script = "on start:\n    ui_button(\"go\", \"Go\", 50, 50)\n".into();
        let mut game = Game::open(Some(&pack(&scene)), None);
        for _ in 0..3 {
            game.advance(0.1);
        }
        let (_, rects) = draw(&mut game);
        assert_eq!(rects.len(), 1);
    }

    #[test]
    fn progress_survives_a_restart() {
        let dir = std::env::temp_dir().join(format!("ainsoft-save-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("dir");
        let _ = std::fs::remove_file(dir.join("save.json"));
        let bytes = pack(&Scene::starter());
        let launch = || Game::open(Some(&bytes), Some(dir.clone()));
        let saved = |game: &Game| {
            let play = game.play.as_ref().expect("playing");
            play.saved_data().get("coins").cloned()
        };
        let set = |game: &mut Game, value: &str| {
            let play = game.play.as_mut().expect("playing");
            play.saved_data_mut().insert("coins".into(), value.into());
        };
        let step = ainsoft_runtime::physics::STEP;

        let mut game = launch();
        set(&mut game, "1");
        game.advance(step);
        assert_eq!(saved(&launch()).as_deref(), Some("1"));

        // A change inside the write gap is flushed when backgrounded.
        set(&mut game, "2");
        game.advance(step);
        assert_eq!(saved(&launch()).as_deref(), Some("1"));
        game.flush();
        assert_eq!(saved(&launch()).as_deref(), Some("2"));

        std::fs::write(dir.join("save.json"), "not json").expect("write");
        assert_eq!(saved(&launch()), None);
        let kept = std::fs::read_to_string(dir.join("save.damaged")).expect("kept");
        assert_eq!(kept, "not json");
        let _ = std::fs::remove_dir_all(dir);
    }
}
