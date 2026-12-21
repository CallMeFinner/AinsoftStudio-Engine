//! Aino, the engine's own beginner scripting language.
//!
//! Phase 1 syntax:
//! ```text
//! when play:
//!     cube move up 2
//!     cube spin y 90
//!     wait 1
//!     cube move down 2
//! ```
//! Object names match scene node names, case-insensitive.

use ainsoft_core::{glam, Scene};

#[derive(Clone, Debug, PartialEq)]
pub struct Command {
    pub line: usize,
    pub kind: CommandKind,
}

#[derive(Clone, Debug, PartialEq)]
pub enum CommandKind {
    Move {
        object: String,
        direction: Direction,
        amount: f32,
    },
    Spin {
        object: String,
        axis: Axis,
        degrees: f32,
    },
    Wait {
        seconds: f32,
    },
    Say {
        text: String,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Event {
    Play,
    Tap(String),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Block {
    pub event: Event,
    pub commands: Vec<Command>,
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
    fn vector(self) -> glam::Vec3 {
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

fn err(line: usize, message: impl Into<String>) -> ScriptError {
    ScriptError {
        line,
        message: message.into(),
    }
}

/// Tokenizer: words, quoted names ("Cube 2"), and numbers.
fn tokenize(text: &str, line: usize) -> Result<Vec<String>, ScriptError> {
    let mut tokens = Vec::new();
    let mut chars = text.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch.is_whitespace() {
            continue;
        }
        if ch == '"' {
            let mut word = String::new();
            let mut closed = false;
            for next in chars.by_ref() {
                if next == '"' {
                    closed = true;
                    break;
                }
                word.push(next);
            }
            if !closed {
                return Err(err(line, "missing closing quote"));
            }
            tokens.push(word);
        } else {
            let mut word = String::from(ch);
            while let Some(&next) = chars.peek() {
                if next.is_whitespace() {
                    break;
                }
                word.push(next);
                chars.next();
            }
            tokens.push(word);
        }
    }
    Ok(tokens)
}

pub fn parse(source: &str) -> Result<Program, ScriptError> {
    let mut blocks: Vec<Block> = Vec::new();
    for (index, raw) in source.lines().enumerate() {
        let line = index + 1;
        let text = raw.trim();
        if text.is_empty() || text.starts_with('#') {
            continue;
        }
        let lower = text.to_ascii_lowercase();
        if lower == "when play:" {
            blocks.push(Block {
                event: Event::Play,
                commands: Vec::new(),
            });
            continue;
        }
        if lower.starts_with("when tap ") && lower.ends_with(':') {
            let name = text[9..text.len() - 1].trim().trim_matches('"').to_string();
            blocks.push(Block {
                event: Event::Tap(name),
                commands: Vec::new(),
            });
            continue;
        }
        let Some(block) = blocks.last_mut() else {
            return Err(err(line, "start with 'when play:'"));
        };
        let words = tokenize(text, line)?;
        let lower_words: Vec<String> = words.iter().map(|w| w.to_ascii_lowercase()).collect();
        let kind = match lower_words.as_slice() {
            [w, amount] if w == "wait" => CommandKind::Wait {
                seconds: parse_number(amount, line)?,
            },
            [w, ..] if w == "say" => CommandKind::Say {
                text: words[1..].join(" "),
            },
            [_, verb, direction, amount] if verb == "move" => {
                let direction = match direction.as_str() {
                    "up" => Direction::Up,
                    "down" => Direction::Down,
                    "left" => Direction::Left,
                    "right" => Direction::Right,
                    "forward" => Direction::Forward,
                    "back" => Direction::Back,
                    other => {
                        return Err(err(
                            line,
                            format!(
                                "unknown direction '{other}'. Use up/down/left/right/forward/back"
                            ),
                        ))
                    }
                };
                CommandKind::Move {
                    object: words[0].clone(),
                    direction,
                    amount: parse_number(amount, line)?,
                }
            }
            [_, verb, axis, degrees] if verb == "spin" => {
                let axis = match axis.as_str() {
                    "x" => Axis::X,
                    "y" => Axis::Y,
                    "z" => Axis::Z,
                    other => return Err(err(line, format!("unknown axis '{other}'"))),
                };
                CommandKind::Spin {
                    object: words[0].clone(),
                    axis,
                    degrees: parse_number(degrees, line)?,
                }
            }
            [_, verb, ..] => {
                let hint = if verb.starts_with('m') || verb == "fly" {
                    "did you mean 'move'?"
                } else if verb.starts_with('s') {
                    "did you mean 'spin'?"
                } else {
                    "use move, spin, wait, or say"
                };
                return Err(err(line, format!("unknown command '{verb}', {hint}")));
            }
            _ => return Err(err(line, "expected '<object> move <direction> <amount>'")),
        };
        block.commands.push(Command { line, kind });
    }
    if blocks.is_empty() {
        return Err(err(1, "start with 'when play:'"));
    }
    Ok(Program { blocks })
}

fn parse_number(text: &str, line: usize) -> Result<f32, ScriptError> {
    let value: f32 = text
        .parse()
        .map_err(|_| err(line, format!("'{text}' is not a number")))?;
    if !value.is_finite() {
        return Err(err(line, "number must be finite"));
    }
    Ok(value)
}

/// Host the script acts on. Play implements this over the physics
/// world, so scripts never write the editor Scene.
pub trait ScriptHost {
    fn object_names(&self) -> Vec<String>;
    fn move_object(&mut self, name: &str, delta: glam::Vec3) -> bool;
    fn rotate_object(&mut self, name: &str, rotation: glam::Quat) -> bool;
    fn say(&mut self, text: &str);
}

pub fn run_block(block: &Block, host: &mut dyn ScriptHost) -> Result<f32, ScriptError> {
    let mut waited = 0.0;
    for command in &block.commands {
        match &command.kind {
            CommandKind::Wait { seconds } => waited += seconds.max(0.0),
            CommandKind::Say { text } => host.say(text),
            CommandKind::Move {
                object,
                direction,
                amount,
            } => {
                if !host.move_object(object, direction.vector() * *amount) {
                    return Err(no_object(command.line, object, host));
                }
            }
            CommandKind::Spin {
                object,
                axis,
                degrees,
            } => {
                let rotation = match axis {
                    Axis::X => glam::Quat::from_rotation_x(degrees.to_radians()),
                    Axis::Y => glam::Quat::from_rotation_y(degrees.to_radians()),
                    Axis::Z => glam::Quat::from_rotation_z(degrees.to_radians()),
                };
                if !host.rotate_object(object, rotation) {
                    return Err(no_object(command.line, object, host));
                }
            }
        }
    }
    Ok(waited)
}

fn no_object(line: usize, object: &str, host: &dyn ScriptHost) -> ScriptError {
    err(
        line,
        format!(
            "no object '{object}'. Objects: {}",
            host.object_names().join(", ")
        ),
    )
}

/// Scene host for tests and editor preview.
pub struct SceneHost<'a> {
    pub scene: &'a mut Scene,
    pub said: Vec<String>,
}

impl ScriptHost for SceneHost<'_> {
    fn object_names(&self) -> Vec<String> {
        self.scene.nodes().iter().map(|n| n.name.clone()).collect()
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
        node.transform.rotation = rotation * node.transform.rotation;
        true
    }
    fn say(&mut self, text: &str) {
        self.said.push(text.to_string());
    }
}

fn find_id(scene: &Scene, name: &str) -> Option<ainsoft_core::NodeId> {
    scene
        .nodes()
        .iter()
        .find(|node| node.name.eq_ignore_ascii_case(name))
        .map(|node| node.id)
}

/// Runs the `when play:` block against a scene (preview/tests).
pub fn run(program: &Program, scene: &mut Scene) -> Result<f32, ScriptError> {
    let mut host = SceneHost {
        scene,
        said: Vec::new(),
    };
    let mut waited = 0.0;
    for block in &program.blocks {
        if block.event == Event::Play {
            waited += run_block(block, &mut host)?;
        }
    }
    Ok(waited)
}

/// Resumable runner: `wait` yields across frames instead of blocking.
pub struct Runner {
    commands: Vec<Command>,
    index: usize,
    wait_left: f32,
}

impl Runner {
    pub fn new(program: &Program) -> Self {
        let commands = program
            .blocks
            .iter()
            .filter(|block| block.event == Event::Play)
            .flat_map(|block| block.commands.clone())
            .collect();
        Self {
            commands,
            index: 0,
            wait_left: 0.0,
        }
    }

    pub fn is_done(&self) -> bool {
        self.index >= self.commands.len()
    }

    /// Advances by dt seconds, running at most 100 commands.
    pub fn tick(&mut self, dt: f32, host: &mut dyn ScriptHost) -> Result<(), ScriptError> {
        if self.wait_left > 0.0 {
            self.wait_left -= dt.max(0.0);
            if self.wait_left > 0.0 {
                return Ok(());
            }
        }
        let mut budget = 100;
        while self.index < self.commands.len() && budget > 0 {
            budget -= 1;
            let command = self.commands[self.index].clone();
            self.index += 1;
            match &command.kind {
                CommandKind::Wait { seconds } => {
                    self.wait_left = seconds.max(0.0);
                    return Ok(());
                }
                CommandKind::Say { text } => host.say(text),
                CommandKind::Move {
                    object,
                    direction,
                    amount,
                } => {
                    if !host.move_object(object, direction.vector() * *amount) {
                        return Err(no_object(command.line, object, host));
                    }
                }
                CommandKind::Spin {
                    object,
                    axis,
                    degrees,
                } => {
                    let rotation = match axis {
                        Axis::X => glam::Quat::from_rotation_x(degrees.to_radians()),
                        Axis::Y => glam::Quat::from_rotation_y(degrees.to_radians()),
                        Axis::Z => glam::Quat::from_rotation_z(degrees.to_radians()),
                    };
                    if !host.rotate_object(object, rotation) {
                        return Err(no_object(command.line, object, host));
                    }
                }
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn move_spin_wait_run_on_scene() {
        let program = parse(
            "when play:\n    cube move up 2\n    cube spin y 90\n    wait 1\n    cube move down 2\n",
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
    fn errors_name_the_line() {
        assert_eq!(parse("cube move up 2").unwrap_err().line, 1);
        assert_eq!(parse("when play:\n    cube fly up 2").unwrap_err().line, 2);
        let program = parse("when play:\n\n# comment\n    ghost move up 1").unwrap();
        let error = run(&program, &mut Scene::starter()).unwrap_err();
        assert_eq!(error.line, 4);
        assert!(error.message.contains("Objects:"));
        // Quoted names and case-insensitive verbs.
        let program = parse("when play:\n    \"Cube\" MOVE UP 1").unwrap();
        assert!(run(&program, &mut Scene::starter()).is_ok());
        // Parser never panics on junk.
        for junk in ["", "when", "\"open", "when play:\n x", "when tap :"] {
            let _ = parse(junk);
        }
    }
}
