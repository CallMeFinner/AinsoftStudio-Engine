//! Aino, the engine's own beginner scripting language.
//!
//! Phase 1 syntax:
//! ```text
//! when play:
//!     cube move up 2
//!     cube spin y 90
//!     wait 1
//!     cube move down 2
//!
//! when tap cube:
//!     cube jump 5
//!     cube push right 3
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
    Jump {
        object: String,
        power: f32,
    },
    Push {
        object: String,
        direction: Direction,
        amount: f32,
    },
    Teleport {
        object: String,
        position: glam::Vec3,
    },
    Scale {
        object: String,
        amount: f32,
    },
    SetVisible {
        object: String,
        visible: bool,
    },
    Wait {
        seconds: f32,
    },
    Say {
        text: String,
    },
    Assign {
        name: String,
        value: Expr,
    },
    If {
        name: String,
        op: String,
        value: f32,
        skip: usize,
    },
    Skip {
        skip: usize,
    },
}

#[derive(Clone, Debug, PartialEq)]
pub enum Expr {
    Number(f32),
    Add(String, f32),
    Sub(String, f32),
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
    fn parse(text: &str, line: usize) -> Result<Self, ScriptError> {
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

type SourceLine = (usize, usize, String); // line, indent, text

pub fn parse(source: &str) -> Result<Program, ScriptError> {
    let mut blocks: Vec<Block> = Vec::new();
    let mut current: Option<(Event, Vec<SourceLine>)> = None;
    let mut functions: std::collections::HashMap<String, Vec<SourceLine>> =
        std::collections::HashMap::new();
    let mut function: Option<(String, Vec<SourceLine>)> = None;

    let finish = |current: &mut Option<(Event, Vec<SourceLine>)>,
                  blocks: &mut Vec<Block>,
                  functions: &std::collections::HashMap<String, Vec<SourceLine>>|
     -> Result<(), ScriptError> {
        if let Some((event, lines)) = current.take() {
            let commands = parse_commands(&lines, functions, 0)?;
            blocks.push(Block { event, commands });
        }
        Ok(())
    };

    for (index, raw) in source.lines().enumerate() {
        let line = index + 1;
        let indent = raw
            .chars()
            .take_while(|c| c.is_whitespace())
            .map(|c| if c == '\t' { 4 } else { 1 })
            .sum::<usize>();
        let text = raw.split('#').next().unwrap_or("").trim().to_string();
        if text.is_empty() || text.starts_with('#') {
            continue;
        }
        let lower = text.to_ascii_lowercase();
        if function.is_some() {
            if indent > 0 {
                function
                    .as_mut()
                    .expect("function")
                    .1
                    .push((line, indent, text));
                continue;
            }
            let done = function.take().expect("function");
            functions.insert(done.0, done.1);
        }
        if lower.starts_with("function ") && lower.ends_with(':') {
            let name = lower[9..lower.len() - 1].trim().to_string();
            function = Some((name, Vec::new()));
            continue;
        }
        if lower == "when play:" || (lower.starts_with("when tap ") && lower.ends_with(':')) {
            finish(&mut current, &mut blocks, &functions)?;
            let event = if lower == "when play:" {
                Event::Play
            } else {
                Event::Tap(text[9..text.len() - 1].trim().trim_matches('"').to_string())
            };
            current = Some((event, Vec::new()));
            continue;
        }
        let Some((_, lines)) = current.as_mut() else {
            return Err(err(line, "start with 'when play:'"));
        };
        lines.push((line, indent, text));
    }
    if let Some(done) = function.take() {
        functions.insert(done.0, done.1);
    }
    finish(&mut current, &mut blocks, &functions)?;
    for body in functions.values() {
        parse_commands(body, &functions, 0)?;
    }
    if blocks.is_empty() {
        return Err(err(1, "start with 'when play:'"));
    }
    Ok(Program { blocks })
}

fn parse_commands(
    lines: &[SourceLine],
    functions: &std::collections::HashMap<String, Vec<SourceLine>>,
    depth: usize,
) -> Result<Vec<Command>, ScriptError> {
    if depth > 16 {
        return Err(err(
            lines.first().map(|l| l.0).unwrap_or(1),
            "blocks nested too deep",
        ));
    }
    let mut commands = Vec::new();
    let mut i = 0;
    while i < lines.len() {
        let (line, indent, text) = &lines[i];
        let line = *line;
        let lower = text.to_ascii_lowercase();
        // Collect indented body for repeat / if / else.
        let body = |from: usize| -> (Vec<SourceLine>, usize) {
            let mut out = Vec::new();
            let mut j = from;
            while j < lines.len() && lines[j].1 > *indent {
                out.push(lines[j].clone());
                j += 1;
            }
            (out, j)
        };
        if lower.starts_with("repeat ") && lower.ends_with(':') {
            let count_text = lower[7..lower.len() - 1].trim();
            let count = if count_text == "forever" {
                1000
            } else {
                let n = parse_number(count_text, line)?;
                if n < 0.0 || n.fract() != 0.0 || n > 1000.0 {
                    return Err(err(line, "repeat count must be a whole number 0 to 1000"));
                }
                n as usize
            };
            let (body_lines, next) = body(i + 1);
            let inner = parse_commands(&body_lines, functions, depth + 1)?;
            for _ in 0..count {
                commands.extend(inner.clone());
                if commands.len() > 10000 {
                    return Err(err(line, "script too large (step budget)"));
                }
            }
            i = next;
            continue;
        }
        if lower.starts_with("if ") && lower.ends_with(':') {
            let cond: Vec<&str> = lower[3..lower.len() - 1].split_whitespace().collect();
            if cond.len() != 3 || !matches!(cond[1], ">" | "<" | ">=" | "<=" | "==") {
                return Err(err(line, "expected 'if <name> > <number>:'"));
            }
            let (body_lines, next) = body(i + 1);
            let inner = parse_commands(&body_lines, functions, depth + 1)?;
            let mut else_inner = Vec::new();
            let mut after = next;
            if next < lines.len()
                && (lines[next].2.eq_ignore_ascii_case("else:")
                    || lines[next].2.to_ascii_lowercase().starts_with("else if "))
            {
                let (else_lines, next2) = {
                    let mut out = Vec::new();
                    let mut j = next + 1;
                    while j < lines.len() && lines[j].1 > *indent {
                        out.push(lines[j].clone());
                        j += 1;
                    }
                    (out, j)
                };
                let else_lines = if lines[next].2.to_ascii_lowercase().starts_with("else if ") {
                    let mut v = vec![(lines[next].0, *indent + 4, lines[next].2[5..].to_string())];
                    v.extend(
                        else_lines
                            .into_iter()
                            .map(|(l, ind, txt)| (l, ind + 4, txt)),
                    );
                    v
                } else {
                    else_lines
                };
                else_inner = parse_commands(&else_lines, functions, depth + 1)?;
                after = next2;
            }
            commands.push(Command {
                line,
                kind: CommandKind::If {
                    name: cond[0].to_string(),
                    op: cond[1].to_string(),
                    value: parse_number(cond[2], line)?,
                    skip: inner.len() + usize::from(!else_inner.is_empty()),
                },
            });
            commands.extend(inner);
            if !else_inner.is_empty() {
                commands.push(Command {
                    line,
                    kind: CommandKind::Skip {
                        skip: else_inner.len(),
                    },
                });
                commands.extend(else_inner);
            }
            i = after;
            continue;
        }
        if let Some(body_lines) = functions.get(&lower) {
            commands.extend(parse_commands(body_lines, functions, depth + 1)?);
            if commands.len() > 10000 {
                return Err(err(line, "script too large (step budget)"));
            }
            i += 1;
            continue;
        }
        commands.push(parse_simple(line, text)?);
        i += 1;
    }
    Ok(commands)
}

fn parse_simple(line: usize, text: &str) -> Result<Command, ScriptError> {
    let words = tokenize(text, line)?;
    let lower_words: Vec<String> = words.iter().map(|w| w.to_ascii_lowercase()).collect();
    let kind = match lower_words.as_slice() {
        [name, eq, value] if eq == "=" => CommandKind::Assign {
            name: name.clone(),
            value: Expr::Number(parse_number(value, line)?),
        },
        [name, eq, var, op, value] if eq == "=" && (op == "+" || op == "-") => {
            let amount = parse_number(value, line)?;
            CommandKind::Assign {
                name: name.clone(),
                value: if op == "+" {
                    Expr::Add(var.clone(), amount)
                } else {
                    Expr::Sub(var.clone(), amount)
                },
            }
        }
        [w, amount] if w == "wait" => CommandKind::Wait {
            seconds: parse_number(amount, line)?,
        },
        [w, ..] if w == "say" => CommandKind::Say {
            text: words[1..].join(" "),
        },
        [_, verb, amount] if verb == "jump" => CommandKind::Jump {
            object: words[0].clone(),
            power: parse_number(amount, line)?,
        },
        [_, verb, direction, amount] if verb == "move" => CommandKind::Move {
            object: words[0].clone(),
            direction: Direction::parse(direction, line)?,
            amount: parse_number(amount, line)?,
        },
        [_, verb, direction, amount] if verb == "push" => CommandKind::Push {
            object: words[0].clone(),
            direction: Direction::parse(direction, line)?,
            amount: parse_number(amount, line)?,
        },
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
        [_, verb, x, y, z] if verb == "teleport" => CommandKind::Teleport {
            object: words[0].clone(),
            position: glam::Vec3::new(
                parse_number(x, line)?,
                parse_number(y, line)?,
                parse_number(z, line)?,
            ),
        },
        [_, verb, amount] if verb == "scale" => CommandKind::Scale {
            object: words[0].clone(),
            amount: parse_number(amount, line)?,
        },
        [_, verb] if verb == "hide" || verb == "show" => CommandKind::SetVisible {
            object: words[0].clone(),
            visible: verb == "show",
        },
        [w] if w == "say" => return Err(err(line, "say needs text")),
        [_, verb, ..] if matches!(verb.as_str(), "move" | "spin" | "jump" | "push") => {
            return Err(err(line, format!("'{verb}' needs more words")));
        }
        [_, verb, ..] => {
            let hint = if verb.starts_with('m') || verb == "fly" {
                "did you mean 'move'?"
            } else if verb.starts_with('s') {
                "did you mean 'spin'?"
            } else {
                "use move, spin, jump, push, wait, or say"
            };
            return Err(err(line, format!("unknown command '{verb}', {hint}")));
        }
        _ => return Err(err(line, "expected '<object> move <direction> <amount>'")),
    };
    Ok(Command { line, kind })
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
    /// Sets upward velocity to `power` (units/second). False = no object.
    fn jump_object(&mut self, name: &str, power: f32) -> bool;
    /// Adds `velocity` (units/second) to the object's velocity.
    fn push_object(&mut self, name: &str, velocity: glam::Vec3) -> bool;
    fn teleport_object(&mut self, _name: &str, _position: glam::Vec3) -> bool {
        false
    }
    fn scale_object(&mut self, _name: &str, _amount: f32) -> bool {
        false
    }
    fn set_visible(&mut self, _name: &str, _visible: bool) -> bool {
        false
    }
    fn say(&mut self, text: &str);
}

pub fn run_block(block: &Block, host: &mut dyn ScriptHost) -> Result<f32, ScriptError> {
    let program = Program {
        blocks: vec![block.clone()],
    };
    let mut runner = Runner::new(&program);
    let mut waited = 0.0;
    // Drive waits instantly for preview/tests.
    for _ in 0..1_000_000 {
        if runner.is_done() {
            break;
        }
        if runner.wait_left > 0.0 {
            waited += runner.wait_left;
            runner.tick(runner.wait_left, host)?;
        } else {
            runner.tick(0.0, host)?;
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
        {
            let mut v: Vec<_> = self
                .scene
                .nodes()
                .iter()
                .filter(|n| n.visible && n.parent.is_none())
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
    fn teleport_object(&mut self, name: &str, position: glam::Vec3) -> bool {
        let Some(id) = find_id(self.scene, name) else {
            return false;
        };
        self.scene.node_mut(id).expect("id").transform.position = position;
        true
    }
    fn scale_object(&mut self, name: &str, amount: f32) -> bool {
        let Some(id) = find_id(self.scene, name) else {
            return false;
        };
        self.scene.node_mut(id).expect("id").transform.scale *= amount.max(0.01);
        true
    }
    fn set_visible(&mut self, name: &str, visible: bool) -> bool {
        let Some(id) = find_id(self.scene, name) else {
            return false;
        };
        self.scene.node_mut(id).expect("id").visible = visible;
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
        .find(|node| node.visible && node.parent.is_none() && node.name.eq_ignore_ascii_case(name))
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
    vars: std::collections::HashMap<String, f32>,
}

impl Runner {
    pub fn new(program: &Program) -> Self {
        Self::from_commands(
            program
                .blocks
                .iter()
                .filter(|block| block.event == Event::Play)
                .flat_map(|block| block.commands.clone())
                .collect(),
        )
    }

    /// Runner for `when tap <name>:` blocks, or `None` when the script
    /// has no tap block for that object.
    pub fn for_tap(program: &Program, object: &str) -> Option<Self> {
        let commands: Vec<Command> = program
            .blocks
            .iter()
            .filter(|block| {
                matches!(&block.event, Event::Tap(name) if name.eq_ignore_ascii_case(object))
            })
            .flat_map(|block| block.commands.clone())
            .collect();
        (!commands.is_empty()).then(|| Self::from_commands(commands))
    }

    fn from_commands(commands: Vec<Command>) -> Self {
        Self {
            commands,
            index: 0,
            wait_left: 0.0,
            vars: std::collections::HashMap::new(),
        }
    }

    pub fn is_done(&self) -> bool {
        self.index >= self.commands.len() && self.wait_left <= 0.0
    }

    /// Advances by dt seconds, running at most 100 commands.
    pub fn tick(&mut self, dt: f32, host: &mut dyn ScriptHost) -> Result<(), ScriptError> {
        let mut leftover = 0.0;
        if self.wait_left > 0.0 {
            self.wait_left -= dt.max(0.0);
            if self.wait_left > 0.0 {
                return Ok(());
            }
            leftover = -self.wait_left;
            self.wait_left = 0.0;
        }
        let mut budget = 100;
        while self.index < self.commands.len() && budget > 0 {
            budget -= 1;
            let command = self.commands[self.index].clone();
            self.index += 1;
            match &command.kind {
                CommandKind::Assign { name, value } => {
                    let computed = match value {
                        Expr::Number(n) => *n,
                        Expr::Add(var, amount) => {
                            self.vars.get(var).copied().ok_or_else(|| {
                                err(command.line, format!("unknown variable '{var}'"))
                            })? + amount
                        }
                        Expr::Sub(var, amount) => {
                            self.vars.get(var).copied().ok_or_else(|| {
                                err(command.line, format!("unknown variable '{var}'"))
                            })? - amount
                        }
                    };
                    self.vars.insert(name.clone(), computed);
                }
                CommandKind::If {
                    name,
                    op,
                    value,
                    skip,
                } => {
                    let current =
                        self.vars.get(name).copied().ok_or_else(|| {
                            err(command.line, format!("unknown variable '{name}'"))
                        })?;
                    let passed = match op.as_str() {
                        ">" => current > *value,
                        "<" => current < *value,
                        ">=" => current >= *value,
                        "<=" => current <= *value,
                        "==" => (current - value).abs() < 0.001,
                        _ => false,
                    };
                    if !passed {
                        self.index += skip;
                    }
                }
                CommandKind::Skip { skip } => {
                    self.index += skip;
                }
                CommandKind::Wait { seconds } => {
                    self.wait_left = (seconds.max(0.0) - leftover).max(0.0);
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
                CommandKind::Jump { object, power } => {
                    if !host.jump_object(object, *power) {
                        return Err(no_object(command.line, object, host));
                    }
                }
                CommandKind::Push {
                    object,
                    direction,
                    amount,
                } => {
                    if !host.push_object(object, direction.vector() * *amount) {
                        return Err(no_object(command.line, object, host));
                    }
                }
                CommandKind::Teleport { object, position } => {
                    if !host.teleport_object(object, *position) {
                        return Err(no_object(command.line, object, host));
                    }
                }
                CommandKind::Scale { object, amount } => {
                    if !host.scale_object(object, *amount) {
                        return Err(no_object(command.line, object, host));
                    }
                }
                CommandKind::SetVisible { object, visible } => {
                    if !host.set_visible(object, *visible) {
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
    fn variables_repeat_if_function() {
        let program = parse(
            "function greet:\n    say hello\nwhen play:\n    score = 0\n    repeat 3:\n        score = score + 1\n    if score > 2:\n        cube move up 1\n    else:\n        cube move down 1\n    greet\n",
        )
        .unwrap();
        let mut scene = Scene::starter();
        run(&program, &mut scene).unwrap();
        assert!((scene.nodes()[1].transform.position.y - 1.5).abs() < 0.001);
    }

    #[test]
    fn tap_block_runs_only_on_tap_with_jump_and_push() {
        let program = parse(
            "when play:\n    say start\nwhen tap Cube:\n    cube jump 5\n    cube push right 3\n    say tapped\n",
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
        assert!(Runner::for_tap(&program, "Sphere").is_none());
        let mut tap = Runner::for_tap(&program, "cube").expect("tap block");
        tap.tick(0.0, &mut host).unwrap();
        assert_eq!(host.said, ["start", "tapped"]);
        assert!(tap.is_done());
        // Bad direction in push names the line.
        assert_eq!(
            parse("when tap cube:\n    cube push sideways 3")
                .unwrap_err()
                .line,
            2
        );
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
