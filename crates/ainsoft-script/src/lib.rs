//! AE, the engine's own beginner scripting language.
//!
//! ```text
//! function boost(power):
//!     return power * 2
//!
//! on start:
//!     speeds = [1, 2, 3]
//!     for s in speeds:
//!         cube move up boost(s) / 2
//!         wait 0.5
//!     say "done at height {y("cube")}"
//!
//! on tap cube:
//!     taps += 1
//!     if taps > 3 and y("cube") < 5:
//!         cube jump 5
//! ```
//! Object, variable and function names are case-insensitive.

pub mod blocks;
mod compile;
mod value;
mod vm;

use ainsoft_core::{glam, Scene};

pub use compile::parse;
pub use value::Value;
pub use vm::Runner;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Event {
    Play,
    Tap(String),
    Collide(String),
    Key(String),
    /// A tap on a button made with `ui_button()`.
    Button(String),
    /// A script message sent with `send()`.
    Message(String),
}

/// Something to show on screen. Positions are percent of the viewport.
#[derive(Clone, Debug, PartialEq)]
pub enum Effect {
    Burst {
        at: glam::Vec3,
        color: String,
        count: u32,
    },
    Text {
        id: String,
        text: String,
        x: f32,
        y: f32,
    },
    Button {
        id: String,
        label: String,
        x: f32,
        y: f32,
    },
    Bar {
        id: String,
        fraction: f32,
        x: f32,
        y: f32,
    },
    Hide(String),
    /// A short synthesized tone sliding from `from` to `to` hertz.
    Sound {
        from: f32,
        to: f32,
        seconds: f32,
    },
}

/// One compiled event handler.
#[derive(Clone, Debug, PartialEq)]
pub struct Block {
    pub event: Event,
    code: vm::Code,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Direction {
    Up,
    Down,
    Left,
    Right,
    Forward,
    Back,
}

impl Direction {
    pub(crate) fn parse(text: &str, line: usize) -> Result<Self, ScriptError> {
        match text {
            "up" => Ok(Self::Up),
            "down" => Ok(Self::Down),
            "left" => Ok(Self::Left),
            "right" => Ok(Self::Right),
            "forward" => Ok(Self::Forward),
            "back" => Ok(Self::Back),
            other => Err(err(
                line,
                format!("unknown direction '{other}'. Use up/down/left/right/forward/back"),
            )),
        }
    }

    pub fn vector(self) -> glam::Vec3 {
        match self {
            Self::Up => glam::Vec3::Y,
            Self::Down => glam::Vec3::NEG_Y,
            Self::Left => glam::Vec3::NEG_X,
            Self::Right => glam::Vec3::X,
            Self::Forward => glam::Vec3::NEG_Z,
            Self::Back => glam::Vec3::Z,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Axis {
    X,
    Y,
    Z,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Program {
    pub blocks: Vec<Block>,
    functions: std::sync::Arc<Vec<vm::Function>>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ScriptError {
    pub line: usize,
    pub message: String,
}

impl std::fmt::Display for ScriptError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "line {}: {}", self.line, self.message)
    }
}

impl std::error::Error for ScriptError {}

impl ScriptError {
    /// Where to underline in `source`: (column, length), 1-based, in
    /// characters. Picks the quoted word of the message if the line has
    /// it, else the whole line.
    pub fn span(&self, source: &str) -> (usize, usize) {
        let raw = source
            .lines()
            .nth(self.line.saturating_sub(1))
            .unwrap_or("");
        let code = compile::strip_comment(raw).trim_end();
        let found = self.message.split('\'').nth(1).and_then(|word| {
            let lower = code.to_ascii_lowercase();
            let at = lower.find(&word.to_ascii_lowercase())?;
            (!word.is_empty()).then(|| (at, word.chars().count()))
        });
        match found {
            Some((at, len)) => (code[..at].chars().count() + 1, len),
            None => {
                let lead = code.chars().take_while(|c| c.is_whitespace()).count();
                (lead + 1, code.chars().count() - lead)
            }
        }
    }
}

/// The command `word` is most likely a typo of: one wrong, missing or
/// extra letter, or two swapped.
pub(crate) fn suggest(word: &str) -> Option<&'static str> {
    let word: Vec<char> = word.chars().collect();
    [
        "move",
        "spin",
        "jump",
        "push",
        "glide",
        "wait",
        "say",
        "while",
        "for",
        "repeat",
        "return",
        "break",
        "match",
        "stop",
        "grounded",
        "save",
        "load",
        "debug",
        "sound",
        "beep",
        "burst",
        "ui_text",
        "ui_button",
        "ui_bar",
        "ui_hide",
        "random",
        "range",
        "distance",
        "append",
        "len",
        "send",
        "has",
        "remove",
        "keys",
        "values",
        "count",
        "average",
        "speed",
        "set_velocity",
        "move_to",
    ]
    .into_iter()
    .find(|verb| {
        let verb: Vec<char> = verb.chars().collect();
        let same = word.iter().zip(&verb).take_while(|(a, b)| a == b).count();
        let (a, b) = (&word[same..], &verb[same..]);
        match (a, b) {
            ([x, y, rest @ ..], [p, q, tail @ ..]) if x == q && y == p => rest == tail,
            _ => {
                (!a.is_empty() && !b.is_empty() && a[1..] == b[1..])
                    || (!a.is_empty() && a[1..] == *b)
                    || (!b.is_empty() && *a == b[1..])
            }
        }
    })
}

pub(crate) fn err(line: usize, message: impl Into<String>) -> ScriptError {
    ScriptError {
        line,
        message: message.into(),
    }
}

/// Host the script acts on. Play implements this over the physics
/// world, so scripts never write the editor Scene.
pub trait ScriptHost {
    fn object_names(&self) -> Vec<String>;
    fn move_object(&mut self, name: &str, delta: glam::Vec3) -> bool;
    fn rotate_object(&mut self, name: &str, rotation: glam::Quat) -> bool;
    /// Sets upward velocity to `power` (units/second). False = no object.
    fn jump_object(&mut self, name: &str, power: f32) -> bool;
    /// Adds `velocity` (units/second) to the object's velocity.
    fn push_object(&mut self, name: &str, velocity: glam::Vec3) -> bool;
    /// Where the object is now, for `x()`, `y()`, `z()` and `distance()`.
    fn position(&self, name: &str) -> Option<glam::Vec3>;
    fn say(&mut self, text: &str);
    /// Current velocity, for `speed()`. Hosts without physics report rest.
    fn velocity(&self, name: &str) -> Option<glam::Vec3> {
        self.position(name).map(|_| glam::Vec3::ZERO)
    }
    /// Replaces the velocity, for `set_velocity()`. False = no object.
    fn set_velocity(&mut self, name: &str, _velocity: glam::Vec3) -> bool {
        self.position(name).is_some()
    }
    /// Particles and UI. Hosts without a screen ignore them.
    fn effect(&mut self, _effect: Effect) {}
    fn save_data(&mut self, _key: &str, _value: &str) {}
    fn load_data(&self, _key: &str) -> Option<String> {
        None
    }
    fn delete_data(&mut self, _key: &str) {}
    /// Standing on something, for `grounded()`. Physics hosts check real
    /// contacts; preview hosts fall back to the floor height.
    fn grounded(&self, name: &str) -> bool {
        self.position(name).is_some_and(|p| p.y <= 0.6)
    }
    /// Nearest object center within 1m of the ray, or empty text.
    fn raycast(&self, origin: glam::Vec3, dir: glam::Vec3, max: f32) -> String {
        let dir = dir.normalize_or_zero();
        if dir == glam::Vec3::ZERO {
            return String::new();
        }
        let mut best: Option<(f32, String)> = None;
        for name in self.object_names() {
            let Some(pos) = self.position(&name) else {
                continue;
            };
            let to = pos - origin;
            let along = to.dot(dir);
            if !(0.0..=max).contains(&along) {
                continue;
            }
            if (to - dir * along).length() <= 1.0 && best.as_ref().is_none_or(|(at, _)| along < *at)
            {
                best = Some((along, name));
            }
        }
        best.map(|(_, name)| name).unwrap_or_default()
    }
}

/// Unused `let`/`lock` names, as editor warnings.
pub fn warnings(source: &str) -> Vec<String> {
    let mut out = Vec::new();
    for (number, line) in source.lines().enumerate() {
        let text = line.trim();
        let rest = text
            .strip_prefix("let ")
            .or_else(|| text.strip_prefix("lock "));
        let Some(rest) = rest else { continue };
        let Some((name, _)) = rest.split_once('=') else {
            continue;
        };
        let name = name.split(':').next().unwrap_or("").trim();
        let used = source
            .lines()
            .enumerate()
            .any(|(at, other)| at != number && other.contains(name));
        if !name.is_empty() && !used {
            out.push(format!("line {}: '{name}' is never used", number + 1));
        }
    }
    out
}

/// Runs one block to the end with instant waits (preview/tests).
pub fn run_block(
    program: &Program,
    block: &Block,
    host: &mut dyn ScriptHost,
) -> Result<f32, ScriptError> {
    Runner::single(program, block).drive(host)
}

/// Scene host for tests and editor preview.
pub struct SceneHost<'a> {
    pub scene: &'a mut Scene,
    pub said: Vec<String>,
}

impl ScriptHost for SceneHost<'_> {
    fn object_names(&self) -> Vec<String> {
        {
            let scene_ref: &Scene = self.scene;
            let mut v: Vec<_> = scene_ref
                .nodes()
                .iter()
                .filter(|n| n.visible && addressable(n))
                .map(|n| n.name.clone())
                .collect();
            v.sort();
            v
        }
    }
    fn move_object(&mut self, name: &str, delta: glam::Vec3) -> bool {
        let Some(id) = find_id(self.scene, name) else {
            return false;
        };
        self.scene.node_mut(id).expect("id").transform.position += delta;
        true
    }
    fn rotate_object(&mut self, name: &str, rotation: glam::Quat) -> bool {
        let Some(id) = find_id(self.scene, name) else {
            return false;
        };
        let node = self.scene.node_mut(id).expect("id");
        node.transform.rotation = (rotation * node.transform.rotation).normalize();
        true
    }
    // Preview has no physics world, so jump/push only check the object
    // exists; Play applies the real velocity.
    fn jump_object(&mut self, name: &str, _power: f32) -> bool {
        find_id(self.scene, name).is_some()
    }
    fn push_object(&mut self, name: &str, _velocity: glam::Vec3) -> bool {
        find_id(self.scene, name).is_some()
    }
    fn position(&self, name: &str) -> Option<glam::Vec3> {
        let id = find_id(self.scene, name)?;
        let node = self.scene.nodes().iter().find(|n| n.id == id)?;
        Some(node.transform.position)
    }
    fn say(&mut self, text: &str) {
        self.said.push(text.to_string());
    }
    fn save_data(&mut self, key: &str, value: &str) {
        self.scene
            .saved_data
            .insert(key.to_string(), value.to_string());
    }
    fn load_data(&self, key: &str) -> Option<String> {
        self.scene.saved_data.get(key).cloned()
    }
    fn delete_data(&mut self, key: &str) {
        self.scene.saved_data.remove(key);
    }
}

/// Scripts can name any object; folders are not objects.
fn addressable(node: &ainsoft_core::Node) -> bool {
    node.kind != ainsoft_core::NodeKind::Group
}

fn find_id(scene: &Scene, name: &str) -> Option<ainsoft_core::NodeId> {
    scene
        .nodes()
        .iter()
        .find(|node| node.visible && addressable(node) && node.name.eq_ignore_ascii_case(name))
        .map(|node| node.id)
}

/// Runs the `on start:` block against a scene (preview/tests).
pub fn run(program: &Program, scene: &mut Scene) -> Result<f32, ScriptError> {
    let mut host = SceneHost {
        scene,
        said: Vec::new(),
    };
    // One runner for every `on start:` block, exactly like Play, so
    // variables carry over the same way in both.
    Runner::new(program).drive(&mut host)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn move_spin_wait_run_on_scene() {
        let program = parse(
            "on start:\n    cube move up 2\n    cube spin y 90\n    wait 1\n    cube move down 2\n",
        )
        .unwrap();
        let mut scene = Scene::starter();
        let waited = run(&program, &mut scene).unwrap();
        assert_eq!(waited, 1.0);
        let cube = &scene.nodes()[1];
        assert!((cube.transform.position.y - 0.5).abs() < 0.001);
        assert!(!cube
            .transform
            .rotation
            .abs_diff_eq(glam::Quat::IDENTITY, 0.001));
    }

    #[test]
    fn variables_repeat_if_function() {
        let program = parse(
            "function greet:\n    say hello\non start:\n    score = 0\n    repeat 3:\n        score = score + 1\n    if score > 2:\n        cube move up 1\n    else:\n        cube move down 1\n    greet\n",
        )
        .unwrap();
        let mut scene = Scene::starter();
        run(&program, &mut scene).unwrap();
        assert!((scene.nodes()[1].transform.position.y - 1.5).abs() < 0.001);
    }

    #[test]
    fn tap_block_runs_only_on_tap_with_jump_and_push() {
        let program = parse(
            "on start:\n    say start\non tap Cube:\n    cube jump 5\n    cube push right 3\n    say tapped\n",
        )
        .unwrap();
        let mut scene = Scene::starter();
        let mut host = SceneHost {
            scene: &mut scene,
            said: Vec::new(),
        };
        let mut play = Runner::new(&program);
        play.tick(0.0, &mut host).unwrap();
        assert_eq!(host.said, ["start"]);
        assert!(!play.spawn(&program, &Event::Tap("Sphere".into())));
        assert!(play.spawn(&program, &Event::Tap("cube".into())));
        play.tick(0.0, &mut host).unwrap();
        assert_eq!(host.said, ["start", "tapped"]);
        assert!(play.is_done());
        // Bad direction in push names the line.
        assert_eq!(
            parse("on tap cube:\n    cube push sideways 3")
                .unwrap_err()
                .line,
            2
        );
    }

    #[test]
    fn errors_name_the_line() {
        assert_eq!(parse("cube move up 2").unwrap_err().line, 1);
        assert_eq!(parse("on start:\n    cube fly up 2").unwrap_err().line, 2);
        let program = parse("on start:\n\n# comment\n    ghost move up 1").unwrap();
        let error = run(&program, &mut Scene::starter()).unwrap_err();
        assert_eq!(error.line, 4);
        assert!(error.message.contains("Objects:"));
        // Quoted names and case-insensitive verbs.
        let program = parse("on start:\n    \"Cube\" MOVE UP 1").unwrap();
        assert!(run(&program, &mut Scene::starter()).is_ok());
        // Parser never panics on junk.
        for junk in ["", "when", "\"open", "on start:\n x", "on tap :"] {
            let _ = parse(junk);
        }
    }

    fn said(source: &str) -> Vec<String> {
        let program = parse(source).unwrap();
        let mut scene = Scene::starter();
        let mut host = SceneHost {
            scene: &mut scene,
            said: Vec::new(),
        };
        Runner::new(&program).drive(&mut host).unwrap();
        host.said
    }

    #[test]
    fn else_if_chains_pick_one_branch() {
        for (n, expected) in [(1, "a"), (2, "b"), (3, "c"), (4, "d")] {
            let source = format!(
                "on start:\n    n = {n}\n    if n == 1:\n        say a\n    else if n == 2:\n        say b\n    else if n == 3:\n        say c\n    else:\n        say d\n    say end\n"
            );
            assert_eq!(said(&source), [expected, "end"]);
        }
    }

    #[test]
    fn hash_in_text_and_names_is_not_a_comment() {
        assert_eq!(
            said("on start: # start\n    say Level #1 # note\n"),
            ["Level #1"]
        );
        assert!(parse("on start:\n    \"Cube #2\" move up 1\n").is_ok());
    }

    #[test]
    fn missing_indented_body_is_an_error() {
        let error = parse("on start:\n    repeat 3:\n    say a\n").unwrap_err();
        assert_eq!(error.line, 2);
        assert!(parse("on start:\n    else:\n        say a\n").is_err());
    }

    #[test]
    fn repeat_forever_keeps_going_in_play_and_once_in_preview() {
        let body = "        say x\n".repeat(11);
        let source = format!("on start:\n    repeat forever:\n{body}");
        assert_eq!(said(&source).len(), 11);
        let program = parse("on start:\n    repeat forever:\n        say x\n").unwrap();
        let mut scene = Scene::starter();
        let mut host = SceneHost {
            scene: &mut scene,
            said: Vec::new(),
        };
        let mut runner = Runner::new(&program);
        for _ in 0..2000 {
            runner.tick(1.0 / 60.0, &mut host).unwrap();
        }
        assert_eq!(host.said.len(), 2000);
        assert!(!runner.is_done());
    }

    #[test]
    fn preview_shares_variables_between_play_blocks() {
        let program = parse("on start:\n    n = 1\non start:\n    n = n + 1\n").unwrap();
        assert!(run(&program, &mut Scene::starter()).is_ok());
    }
}

#[cfg(test)]
mod frame_rate_tests {
    use super::*;

    #[test]
    fn repeat_forever_speed_is_independent_of_frame_rate() {
        let program = parse("on start:\n    repeat forever:\n        say x\n").unwrap();
        for (frames, dt) in [(120, 1.0 / 120.0), (60, 1.0 / 60.0), (30, 1.0 / 30.0)] {
            let mut scene = Scene::starter();
            let mut host = SceneHost {
                scene: &mut scene,
                said: Vec::new(),
            };
            let mut runner = Runner::new(&program);
            for _ in 0..frames {
                runner.tick(dt, &mut host).unwrap();
            }
            let count = host.said.len();
            assert!((59..=62).contains(&count), "{count} passes at dt {dt}");
        }
    }
}

#[cfg(test)]
mod regression_tests {
    use super::*;

    fn play(source: &str, frames: u32) -> Vec<String> {
        let program = parse(source).expect("parses");
        let mut scene = Scene::starter();
        let mut host = SceneHost {
            scene: &mut scene,
            said: Vec::new(),
        };
        let mut runner = Runner::new(&program);
        for _ in 0..frames {
            runner.tick(1.0 / 60.0, &mut host).expect("runs");
        }
        host.said
    }

    #[test]
    fn every_blocks_run_side_by_side() {
        let said = play(
            "every 1s:\n    say A\non start:\n    say S\nevery 1s:\n    say B\n",
            200,
        );
        for word in ["A", "B", "S"] {
            assert!(said.iter().any(|s| s == word), "{word} missing: {said:?}");
        }
    }

    #[test]
    fn tabs_and_two_space_indents_parse() {
        assert_eq!(play("on start:\n\trepeat 2:\n\t\tsay a\n", 3), ["a", "a"]);
        assert_eq!(play("function f:\n  say hi\non start:\n  f\n", 3), ["hi"]);
    }

    #[test]
    fn functions_may_be_defined_after_their_use() {
        let source = "on start:\n    f\non tap cube:\n    say t\nfunction f:\n    say hi\n";
        assert_eq!(play(source, 3), ["hi"]);
    }

    #[test]
    fn tap_handlers_share_variables() {
        let program = parse(
            "on start:\n    score = 0\non tap cube:\n    score += 1\n    if score == 2:\n        say two\n",
        )
        .expect("parses");
        let mut scene = Scene::starter();
        let mut host = SceneHost {
            scene: &mut scene,
            said: Vec::new(),
        };
        let mut runner = Runner::new(&program);
        runner.tick(0.0, &mut host).expect("start");
        for _ in 0..2 {
            assert!(runner.spawn(&program, &Event::Tap("Cube".into())));
            runner.tick(0.0, &mut host).expect("tap");
        }
        assert_eq!(host.said, ["two"]);
    }

    #[test]
    fn typos_get_a_suggestion_and_a_span() {
        for (typo, verb) in [("jupm", "jump"), ("mvoe", "move"), ("spn", "spin")] {
            let source = format!("on start:\n  cube {typo} 5\n");
            let error = parse(&source).expect_err("typo");
            assert!(error.message.contains(&format!("did you mean '{verb}'?")));
            assert_eq!(error.span(&source), (8, typo.len()));
        }
        assert_eq!(
            play(
                "on start:\n  x = 3\n  x -= 1\n  if x == 2:\n    say ok\n",
                3
            ),
            ["ok"]
        );
        // Function typos and a missing colon get a plain hint too.
        let error = parse("on start:\n  x = grouded(\"cube\")\n").expect_err("typo");
        assert!(
            error.message.contains("did you mean 'grounded'?"),
            "{}",
            error.message
        );
        let error = parse("on start:\n  if true\n    say ok\n").expect_err("colon");
        assert!(error.message.contains("missing ':'"), "{}", error.message);
    }

    #[test]
    fn node_shorthand_keeps_line_numbers() {
        let error = parse("node cube:\n  on tap:\n    self.fly(up, 2)\n").expect_err("bad verb");
        assert_eq!(error.line, 3);
        assert!(parse("node cube:\n  on tap:\n    self.jump(5)\non start:\n    say a\n").is_ok());
    }

    #[test]
    fn same_event_blocks_run_side_by_side() {
        let program =
            parse("on tap A:\n    wait 5\n    say slow\non tap A:\n    say fast\n").unwrap();
        let mut scene = Scene::new("t");
        let mut host = SceneHost {
            scene: &mut scene,
            said: Vec::new(),
        };
        let mut runner = Runner::new(&program);
        assert!(runner.spawn(&program, &Event::Tap("a".into())));
        runner.tick(0.1, &mut host).unwrap();
        assert_eq!(host.said, ["fast"]);
    }

    #[test]
    fn refused_handlers_are_reported_once() {
        let program = parse("on tap A:\n    wait 5\n").unwrap();
        let mut runner = Runner::new(&program);
        let tap = Event::Tap("A".into());
        for _ in 0..vm::MAX_EVENT_THREADS {
            assert!(runner.spawn(&program, &tap));
        }
        assert!(!runner.take_dropped());
        assert!(!runner.spawn(&program, &tap));
        assert!(runner.take_dropped());
        assert!(!runner.take_dropped());
    }
}

#[cfg(test)]
mod language_tests {
    use super::*;

    fn said(source: &str) -> Vec<String> {
        let program = parse(source).expect("parses");
        let mut scene = Scene::starter();
        let mut host = SceneHost {
            scene: &mut scene,
            said: Vec::new(),
        };
        Runner::new(&program).drive(&mut host).expect("runs");
        host.said
    }

    fn fails(source: &str) -> ScriptError {
        match parse(source) {
            Err(error) => error,
            Ok(program) => run(&program, &mut Scene::starter()).expect_err("should fail"),
        }
    }

    fn start(body: &str) -> String {
        let mut source = "on start:\n".to_string();
        for line in body.lines() {
            source.push_str("    ");
            source.push_str(line);
            source.push('\n');
        }
        source
    }

    #[test]
    fn math_follows_precedence() {
        let out = said(&start(
            "say {2 + 3 * 4}\nsay {(2 + 3) * 4}\nsay {-7 % 3}\nsay {10 / 4}\nx = 2\nx *= 5\nx /= 4\nsay {x}",
        ));
        assert_eq!(out, ["14", "20", "2", "2.5", "2.5"]);
    }

    #[test]
    fn logic_short_circuits_and_elif_works() {
        let out = said(&start(
            "a = 0\nif a != 0 and 1 / a > 0:\n    say bad\nelif not false or missing > 1:\n    say good",
        ));
        assert_eq!(out, ["good"]);
    }

    #[test]
    fn loops_break_and_continue() {
        let out = said(&start(
            "total = 0\nfor i in range(10):\n    if i == 2:\n        continue\n    if i == 5:\n        break\n    total += i\nwhile total < 20:\n    total += 5\nrepeat total - 21:\n    say r\nsay {total}",
        ));
        assert_eq!(out, ["r", "r", "23"]);
    }

    #[test]
    fn functions_take_arguments_return_and_recurse() {
        let source = "function fact(n):\n    if n <= 1:\n        return 1\n    return n * fact(n - 1)\nfunction bump():\n    score += 1\non start:\n    score = 0\n    bump()\n    bump\n    say {fact(5)} and {score}\n";
        assert_eq!(said(source), ["120 and 2"]);
    }

    #[test]
    fn lists_text_and_builtins() {
        let out = said(&start(
            "names = [\"a\", \"b\"]\nnames = append(names, \"c\")\nnames[0] = \"Z\"\nsay \"count \" + len(names)\nsay {names}\nsay {max(1, 9, 3) + floor(2.7) + abs(-1)}\nsay Level #1 {names[2]} {not real code}",
        ));
        assert_eq!(
            out,
            ["count 3", "[Z, b, c]", "12", "Level #1 c {not real code}"]
        );
    }

    #[test]
    fn scripts_can_read_positions() {
        let out = said(&start("cube move up 2\nsay {y(\"Cube\")}"));
        assert_eq!(out, ["2.5"]);
    }

    #[test]
    fn wait_inside_a_function_resumes() {
        let source = "function later(t):\n    wait t\n    return t\non start:\n    say {later(1) + later(2)}\n";
        let program = parse(source).unwrap();
        let mut scene = Scene::starter();
        assert_eq!(run(&program, &mut scene).unwrap(), 3.0);
    }

    #[test]
    fn runaway_scripts_are_contained() {
        assert!(said(&start("while true:\n    x = 1")).is_empty());
        for source in [
            "function f():\n    f()\non start:\n    f()\n".to_string(),
            start("a = [1]\nwhile true:\n    a = [a, a]"),
            start("s = \"ab\"\nwhile true:\n    s += s"),
            start("x = 1 / 0"),
            start("x = [1][3]"),
            start("repeat -1:\n    say a"),
            start(&format!("x = {}1{}", "(".repeat(5000), ")".repeat(5000))),
            start(&format!("x = {}1", "-".repeat(5000))),
            start(&format!("x = 1{}", " + 1".repeat(50000))),
        ] {
            fails(&source);
        }
    }

    #[test]
    fn mistakes_are_reported_with_the_line() {
        assert_eq!(fails(&start("break")).line, 2);
        assert_eq!(fails(&start("return 1")).line, 2);
        assert_eq!(fails(&start("x = nope(1)")).line, 2);
        assert_eq!(fails(&start("say {ghost}")).line, 2);
        assert_eq!(
            fails("function f(a):\n    say a\non start:\n    f()\n").line,
            4
        );
        for junk in [
            "x = é",
            "for in :",
            "function (:",
            "say {",
            "say }{",
            "x[ = 1",
        ] {
            let _ = parse(&start(junk));
        }
    }
}

#[cfg(test)]
mod effect_tests {
    use super::*;

    struct Screen(Vec<Effect>);
    impl ScriptHost for Screen {
        fn object_names(&self) -> Vec<String> {
            Vec::new()
        }
        fn move_object(&mut self, _: &str, _: glam::Vec3) -> bool {
            false
        }
        fn rotate_object(&mut self, _: &str, _: glam::Quat) -> bool {
            false
        }
        fn jump_object(&mut self, _: &str, _: f32) -> bool {
            false
        }
        fn push_object(&mut self, _: &str, _: glam::Vec3) -> bool {
            false
        }
        fn position(&self, _: &str) -> Option<glam::Vec3> {
            Some(glam::Vec3::ONE)
        }
        fn say(&mut self, _: &str) {}
        fn effect(&mut self, effect: Effect) {
            self.0.push(effect);
        }
    }

    #[test]
    fn sounds_reach_the_host_and_bad_names_fail() {
        let program = parse("on start:\n    beep(9, 60)\n    sound(\"boom\")\n").unwrap();
        let mut screen = Screen(Vec::new());
        let error = Runner::new(&program).tick(0.0, &mut screen).unwrap_err();
        assert_eq!(error.line, 3);
        assert_eq!(
            screen.0,
            [Effect::Sound {
                from: 50.0,
                to: 50.0,
                seconds: 2.0
            }]
        );
    }

    #[test]
    fn ui_and_particles_reach_the_host() {
        let program = parse(
            "on start:\n    ui_bar(\"HP\", 5, 10, 3, 4)\non button Go:\n    burst(\"cube\", \"gold\", 999)\n",
        )
        .unwrap();
        let mut screen = Screen(Vec::new());
        let mut runner = Runner::new(&program);
        runner.tick(0.0, &mut screen).unwrap();
        assert!(runner.spawn(&program, &Event::Button("go".into())));
        runner.tick(0.0, &mut screen).unwrap();
        assert!(matches!(screen.0[0], Effect::Bar { fraction, .. } if fraction == 0.5));
        assert!(matches!(screen.0[1], Effect::Burst { count: 200, .. }));
    }
}

#[cfg(test)]
mod map_tests {
    use super::*;

    struct Log(Vec<String>);
    impl ScriptHost for Log {
        fn object_names(&self) -> Vec<String> {
            Vec::new()
        }
        fn move_object(&mut self, _: &str, _: glam::Vec3) -> bool {
            false
        }
        fn rotate_object(&mut self, _: &str, _: glam::Quat) -> bool {
            false
        }
        fn jump_object(&mut self, _: &str, _: f32) -> bool {
            false
        }
        fn push_object(&mut self, _: &str, _: glam::Vec3) -> bool {
            false
        }
        fn position(&self, _: &str) -> Option<glam::Vec3> {
            None
        }
        fn say(&mut self, text: &str) {
            self.0.push(text.to_string());
        }
    }

    fn run(body: &str) -> Result<Vec<String>, ScriptError> {
        let program = parse(&format!("on start:\n{body}"))?;
        let mut log = Log(Vec::new());
        Runner::new(&program).tick(0.0, &mut log)?;
        Ok(log.0)
    }

    #[test]
    fn maps_read_write_and_loop() {
        let said = run(concat!(
            "    bag = {\"gold\": 5}\n",
            "    bag.gold += 10\n",
            "    bag[\"gem\"] = 1\n",
            "    for item in bag:\n",
            "        say \"{item}={bag[item]}\"\n",
            "    bag = remove(bag, \"gem\")\n",
            "    say \"{bag.gold} {has(bag, \"gem\")} {len(keys(bag))}\"\n",
        ));
        assert_eq!(said.unwrap(), ["gem=1", "gold=15", "15 false 1"]);
    }

    #[test]
    fn list_items_take_compound_changes() {
        let said = run("    a = [1, 2]\n    a[1] *= 5\n    say \"{a} {has(a, 10)}\"\n");
        assert_eq!(said.unwrap(), ["[1, 10] true"]);
    }

    #[test]
    fn missing_key_names_the_line() {
        let error = run("    a = {}\n    say \"{a.hp}\"\n").unwrap_err();
        assert_eq!(error.line, 3);
        assert!(error.message.contains("hp"));
    }
}

#[cfg(test)]
mod feature_tests {
    use super::*;

    fn said(source: &str) -> Vec<String> {
        let program = parse(source).expect("parses");
        let mut scene = Scene::starter();
        let mut host = SceneHost {
            scene: &mut scene,
            said: Vec::new(),
        };
        Runner::new(&program).drive(&mut host).expect("runs");
        host.said
    }

    #[test]
    fn match_picks_one_branch_and_works_in_loops() {
        let source = concat!(
            "on start:\n",
            "    for n in range(6):\n",
            "        match n:\n",
            "            case 0:\n",
            "                continue\n",
            "            case 1, 2:\n",
            "                say low\n",
            "            case 4:\n",
            "                break\n",
            "            else:\n",
            "                say other\n",
            "    say end\n",
        );
        assert_eq!(said(source), ["low", "low", "other", "end"]);
        let bad = "on start:\n    match 1:\n        say a\n";
        assert_eq!(parse(bad).unwrap_err().line, 3);
        assert!(parse("on start:\n    case 1:\n        say a\n").is_err());
    }

    #[test]
    fn in_stop_and_remainder_assignment() {
        let source = concat!(
            "on start:\n",
            "    bag = [\"gem\"]\n",
            "    n = 7\n",
            "    n %= 4\n",
            "    if \"gem\" in bag and \"key\" not in bag:\n",
            "        say {n}\n",
            "    stop\n",
            "    say never\n",
        );
        assert_eq!(said(source), ["3"]);
    }

    #[test]
    fn messages_carry_data_and_cannot_loop_forever_in_preview() {
        let source = "on start:\n    send(\"Hit\", 5)\non message hit:\n    say {data}\n";
        assert_eq!(said(source), ["5"]);
        let ping = "on start:\n    send(\"a\")\non message a:\n    send(\"a\")\n    say x\n";
        assert_eq!(said(ping).len(), 1000);
    }

    #[test]
    fn glide_moves_a_little_each_frame() {
        let program = parse("on start:\n    cube glide up 2 over 1\n    say done\n").unwrap();
        let mut scene = Scene::starter();
        let start = scene.nodes()[1].transform.position.y;
        let mut host = SceneHost {
            scene: &mut scene,
            said: Vec::new(),
        };
        let mut runner = Runner::new(&program);
        runner.tick(0.0, &mut host).unwrap();
        runner.tick(0.5, &mut host).unwrap();
        assert!((host.position("cube").unwrap().y - start - 1.0).abs() < 0.001);
        assert!(host.said.is_empty());
        runner.tick(0.6, &mut host).unwrap();
        assert!((host.position("cube").unwrap().y - start - 2.0).abs() < 0.001);
        assert_eq!(host.said, ["done"]);
        let mut preview = Scene::starter();
        assert_eq!(run(&program, &mut preview).unwrap(), 1.0);
    }

    #[test]
    fn glide_ease_out_starts_fast_and_lands_exact() {
        let program =
            parse("on start:\n    cube glide up 2 over 1 ease out\n    say done\n").unwrap();
        let mut scene = Scene::starter();
        let start = scene.nodes()[1].transform.position.y;
        let mut host = SceneHost {
            scene: &mut scene,
            said: Vec::new(),
        };
        let mut runner = Runner::new(&program);
        runner.tick(0.0, &mut host).unwrap();
        runner.tick(0.5, &mut host).unwrap();
        // Half the time, three quarters of the distance.
        assert!((host.position("cube").unwrap().y - start - 1.5).abs() < 0.001);
        runner.tick(0.6, &mut host).unwrap();
        assert!((host.position("cube").unwrap().y - start - 2.0).abs() < 0.001);
        assert_eq!(host.said, ["done"]);
        assert!(parse("on start:\n    cube glide up 2 over 1 ease wobbly\n").is_err());
    }

    #[test]
    fn after_waits_once() {
        let program = parse("after 2s:\n    say go\n").unwrap();
        let mut scene = Scene::starter();
        assert_eq!(run(&program, &mut scene).unwrap(), 2.0);
    }

    #[test]
    fn new_builtins() {
        let source = concat!(
            "on start:\n",
            "    say {wrap(-1, 0, 10)} {remap(5, 0, 10, 0, 100)} {average([2, 4])}\n",
            "    say {count([1, 2, 1], 1)} {values({\"a\": 1})} {smooth(0, 10, 0.5)}\n",
            "    say {speed(\"cube\")} [{nearest(\"cube\", [\"cube\", \"ghost\"])}]\n",
        );
        assert_eq!(said(source), ["9 50 3", "2 [1] 5", "0 []"]);
    }
}

#[cfg(test)]
mod fix_tests {
    use super::*;

    fn said(source: &str, frames: u32) -> Vec<String> {
        let program = parse(source).expect("parses");
        let mut scene = Scene::starter();
        scene.add_node("Cube 2", None, Default::default());
        let mut host = SceneHost {
            scene: &mut scene,
            said: Vec::new(),
        };
        let mut runner = Runner::new(&program);
        for _ in 0..frames {
            runner.tick(1.0 / 60.0, &mut host).expect("runs");
        }
        host.said
    }

    #[test]
    fn names_with_spaces_work_without_quotes() {
        for source in [
            "on start:\n    Cube 2 move up 1\n    say {y(\"Cube 2\")}\n",
            "node Cube 2:\n    on start:\n        self.move(up, 1)\n        say {y(\"Cube 2\")}\n",
        ] {
            assert_eq!(said(source, 2), ["1"], "{source}");
        }
    }

    #[test]
    fn every_keeps_time() {
        // Ten minutes at 60 frames a second, with a frame of rounding room.
        assert_eq!(said("every 1s:\n    say x\n", 36_002).len(), 600);
    }

    #[test]
    fn lock_holds_in_every_block() {
        for body in [
            "hp = 9",
            "hp += 1",
            "let hp = 9",
            "for hp in [1]:\n        say x",
        ] {
            let source = format!("on start:\n    lock hp = 5\non start:\n    {body}\n");
            assert!(parse(&source).is_err(), "{body}");
        }
        let local = "function f:\n    let hp = 1\n    hp = 2\non start:\n    lock hp = 5\n    f\n";
        assert!(parse(local).is_ok());
    }

    #[test]
    fn nested_items_and_find_all() {
        let source = concat!(
            "on start:\n",
            "    g = [[0, 0], [0, 0]]\n",
            "    g[0][1] = 5\n",
            "    m = {\"a\": {\"b\": 1}}\n",
            "    m.a.b += 2\n",
            "    say {g}\n",
            "    say {m.a.b}\n",
            "    say {len(find_all(\"Cu\"))}\n",
        );
        assert_eq!(said(source, 2), ["[[0, 5], [0, 0]]", "3", "2"]);
    }
}
