//! One Play session: a physics world and the script running on it.
//!
//! The `Scene` is only read. Dropping the session is all it takes to
//! get back to the scene as it was before Play.

use std::collections::HashMap;

use ainsoft_core::{Node, Scene, Transform};
use ainsoft_script::{Event, Program, Runner, ScriptError};

use crate::hud::Hud;
use crate::physics::{PhysicsWorld, STEP};

/// Something the creator should see in the console.
pub struct Message {
    pub text: String,
    pub error: bool,
}

pub struct Play {
    world: PhysicsWorld,
    runner: Option<Runner>,
    /// Parsed script; events start handlers from it.
    program: Option<Program>,
    source: String,
    /// `say_count` already reported.
    said_seen: u64,
    /// An error stays reported until the script changes.
    failed: bool,
    /// Off in exported games, which have no debugger to resume from.
    breakpoints: bool,
    message: Option<Message>,
}

impl Play {
    /// Builds a fresh world from `scene` and parses its scripts.
    pub fn start(scene: &Scene) -> Self {
        let mut play = Self {
            world: PhysicsWorld::from_scene(scene),
            runner: None,
            program: None,
            source: joined_source(scene),
            said_seen: 0,
            failed: false,
            breakpoints: true,
            message: None,
        };
        match ainsoft_script::parse(&play.source) {
            Ok(program) => {
                play.load(program);
                play.report("playing".to_string(), false);
            }
            Err(error) => {
                play.failed = true;
                play.report(locate_script_error(scene, &error), true);
            }
        }
        play
    }

    fn load(&mut self, program: Program) {
        let mut runner = Runner::new(&program);
        if !self.breakpoints {
            runner.ignore_breakpoints();
        }
        self.runner = Some(runner);
        self.program = Some(program);
        self.failed = false;
    }

    /// Makes `breakpoint` lines do nothing, for exported games.
    pub fn ignore_breakpoints(&mut self) {
        self.breakpoints = false;
        if let Some(runner) = self.runner.as_mut() {
            runner.ignore_breakpoints();
        }
    }

    fn report(&mut self, text: String, error: bool) {
        self.message = Some(Message { text, error });
    }

    /// The newest message since the last call.
    pub fn take_message(&mut self) -> Option<Message> {
        self.message.take()
    }

    /// Feeds one frame of real time to the game and returns the seconds
    /// simulated. A changed script that parses is picked up at once.
    pub fn advance(&mut self, scene: &Scene, dt: f32) -> f32 {
        let source = joined_source(scene);
        if source != self.source {
            self.source = source;
            match ainsoft_script::parse(&self.source) {
                Ok(program) => {
                    self.load(program);
                    self.report("hot reloaded".to_string(), false);
                }
                // The last good script keeps running.
                Err(error) => {
                    self.failed = true;
                    let at = locate_script_error(scene, &error);
                    self.report(format!("still running the old script. {at}"), true);
                }
            }
        }
        // A breakpoint freezes the whole game, not only the script.
        if self.is_paused() {
            return 0.0;
        }
        let dt = self.world.advance(dt) as f32 * STEP;
        self.world.hud.advance(dt);
        let collisions = self.world.take_collisions();
        if let (Some(runner), Some(program)) = (self.runner.as_mut(), &self.program) {
            for name in collisions {
                runner.spawn(program, &Event::Collide(name));
            }
        }
        let error = match self.runner.as_mut() {
            Some(runner) => runner.tick(dt, &mut self.world).err(),
            None => None,
        };
        if let Some(error) = error {
            self.failed = true;
            self.report(locate_script_error(scene, &error), true);
        } else if self.world.say_count != self.said_seen && !self.failed {
            if let Some(said) = self.world.said.last() {
                self.report(said.clone(), false);
            }
        }
        self.said_seen = self.world.say_count;
        self.report_dropped_handlers();
        dt
    }

    fn report_dropped_handlers(&mut self) {
        let dropped = self
            .runner
            .as_mut()
            .is_some_and(|runner| runner.take_dropped());
        if dropped && !self.failed {
            self.report(
                "too many handlers running: event skipped".to_string(),
                false,
            );
        }
    }

    /// Starts the script handlers for an event.
    fn fire(&mut self, event: Event) {
        if let (Some(runner), Some(program)) = (self.runner.as_mut(), &self.program) {
            runner.spawn(program, &event);
        }
        self.report_dropped_handlers();
    }

    /// Runs `on key <name>:`.
    pub fn key(&mut self, name: &str) {
        self.fire(Event::Key(name.to_string()));
    }

    /// Runs `on button <id>:`.
    pub fn button(&mut self, id: &str) {
        self.fire(Event::Button(id.to_string()));
    }

    /// Runs `on tap <name>:`.
    pub fn tap(&mut self, name: &str) {
        self.fire(Event::Tap(name.to_string()));
    }

    /// Where to draw `node`: simulated if it has a body.
    pub fn transform(&self, node: &Node) -> Transform {
        self.world.transform(node.id).unwrap_or(node.transform)
    }

    pub fn hud(&self) -> &Hud {
        &self.world.hud
    }

    /// The script's `save_data` values.
    pub fn saved_data(&self) -> &HashMap<String, String> {
        &self.world.saved_data
    }

    pub fn saved_data_mut(&mut self) -> &mut HashMap<String, String> {
        &mut self.world.saved_data
    }

    pub fn is_paused(&self) -> bool {
        self.runner.as_ref().is_some_and(Runner::is_paused)
    }

    pub fn step(&mut self) {
        if let Some(runner) = self.runner.as_mut() {
            runner.step();
        }
    }

    pub fn paused_line(&self) -> Option<usize> {
        self.runner.as_ref().and_then(Runner::paused_line)
    }

    pub fn resume(&mut self) {
        if let Some(runner) = self.runner.as_mut() {
            runner.resume();
        }
    }

    pub fn variables(&self) -> Vec<(String, String)> {
        self.runner
            .as_ref()
            .map(Runner::variables)
            .unwrap_or_default()
    }
}

/// The world script followed by every node script.
fn joined_source(scene: &Scene) -> String {
    let mut all = scene.script.clone();
    for node in scene.nodes() {
        if !node.script.trim().is_empty() {
            all.push('\n');
            all.push_str(&node.script);
        }
    }
    all
}

/// Turns a line of the joined source back into the script it came from.
fn locate_script_error(scene: &Scene, error: &ScriptError) -> String {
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

#[cfg(test)]
mod tests {
    use super::*;

    fn run(script: &str, height: f32, frames: u32) -> (Play, Scene) {
        let mut scene = Scene::starter();
        scene.script = script.into();
        let cube = scene.nodes()[1].id;
        scene.node_mut(cube).expect("cube").transform.position.y = height;
        let mut play = Play::start(&scene);
        for _ in 0..frames {
            play.advance(&scene, STEP);
        }
        (play, scene)
    }

    fn height(play: &Play, scene: &Scene) -> f32 {
        play.transform(&scene.nodes()[1]).position.y
    }

    #[test]
    fn walking_does_not_cancel_falling() {
        let script = "on start:\n    repeat forever:\n        cube move right 0.01\n";
        let (play, scene) = run(script, 10.0, 60);
        assert!(height(&play, &scene) < 6.0);
    }

    #[test]
    fn breakpoint_freezes_physics_unless_ignored() {
        let script = "on start:\n    breakpoint\n    say after\n";
        let (mut play, scene) = run(script, 10.0, 60);
        assert!(height(&play, &scene) > 9.9);
        play.ignore_breakpoints();
        for _ in 0..60 {
            play.advance(&scene, STEP);
        }
        assert!(height(&play, &scene) < 6.0);
    }

    #[test]
    fn a_broken_edit_is_reported() {
        let (mut play, mut scene) = run("on start:\n    say a\n", 1.0, 2);
        play.take_message();
        scene.script = "on start:\n    cube fly up 1\n".into();
        play.advance(&scene, STEP);
        assert!(play.take_message().is_some_and(|m| m.error));
    }
}
