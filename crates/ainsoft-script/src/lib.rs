//! AE, the engine's own beginner scripting language.
//!
//! Phase 1 syntax:
//! ```text
//! on start:
//!     cube move up 2
//!     cube spin y 90
//!     wait 1
//!     cube move down 2
//!
//! on tap cube:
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
    /// End of a `repeat forever:` body: jump back `back` commands.
    Loop {
        back: usize,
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
    Collide(String),
    Key(String),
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

impl ScriptError {
    /// Where to underline in `source`: (column, length), 1-based, in
    /// characters. Picks the quoted word of the message if the line has
    /// it, else the whole line.
    pub fn span(&self, source: &str) -> (usize, usize) {
        let raw = source
            .lines()
            .nth(self.line.saturating_sub(1))
            .unwrap_or("");
        let code = strip_comment(raw).trim_end();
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
fn suggest(word: &str) -> Option<&'static str> {
    let word: Vec<char> = word.chars().collect();
    ["move", "spin", "jump", "push", "wait", "say"]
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

fn err(line: usize, message: impl Into<String>) -> ScriptError {
    ScriptError {
        line,
        message: message.into(),
    }
}

/// Removes a `#` comment. A `#` inside quotes is text. On a `say` line
/// only a `#` followed by a space (or ending the line) starts a comment,
/// so `say Level #1` keeps its number.
fn strip_comment(raw: &str) -> &str {
    let is_say = raw
        .split_whitespace()
        .next()
        .is_some_and(|word| word.eq_ignore_ascii_case("say"));
    let mut quoted = false;
    for (at, ch) in raw.char_indices() {
        match ch {
            '"' => quoted = !quoted,
            '#' if !quoted => {
                let next = raw[at + 1..].chars().next();
                if !is_say || next.is_none_or(char::is_whitespace) {
                    return &raw[..at];
                }
            }
            _ => {}
        }
    }
    raw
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

/// Width of a line's leading whitespace; a tab counts as four spaces.
fn indent_width(raw: &str) -> usize {
    raw.chars()
        .take_while(|c| c.is_whitespace())
        .map(|c| if c == '\t' { 4 } else { 1 })
        .sum()
}

/// Rewrites the `node <name>:` shorthand into plain event syntax. Lines
/// keep their relative indentation and their line numbers.
fn expand_shorthand(source: &str) -> String {
    let mut node = String::new();
    // Indent of the first line inside the current `node` section.
    let mut base: Option<usize> = None;
    let mut out = Vec::new();
    for raw in source.lines() {
        let trimmed = raw.trim();
        let lower = trimmed.to_ascii_lowercase();
        if lower.starts_with("node ") && lower.ends_with(':') {
            node = trimmed[5..trimmed.len() - 1].trim().to_string();
            base = None;
            out.push(String::new());
            continue;
        }
        if trimmed.is_empty() || trimmed.starts_with('#') {
            out.push(String::new());
            continue;
        }
        let mut indent = indent_width(raw);
        if !node.is_empty() {
            let base = *base.get_or_insert(indent);
            if indent < base {
                node.clear();
            } else {
                indent -= base;
            }
        }
        let mut text = trimmed.to_string();
        if lower == "on tap:" && !node.is_empty() {
            text = format!("on tap {node}:");
        } else if lower.starts_with("every ") && lower.ends_with("s:") {
            text = format!("every {}:", &trimmed[6..trimmed.len() - 2]);
        } else if lower.starts_with("self.") {
            let inner = trimmed[5..].trim_end_matches(')');
            if let Some((verb, args)) = inner.split_once('(') {
                let args = args.replace(',', " ");
                text = format!("{node} {verb} {args}");
            }
        } else if lower.starts_with("ui.set(") {
            text = format!("say {}", trimmed[7..].trim_end_matches(')'));
        }
        out.push(format!("{}{}", " ".repeat(indent), text));
    }
    out.join("\n")
}

pub fn parse(source: &str) -> Result<Program, ScriptError> {
    let source = expand_shorthand(source);

    let mut pending: Vec<(Event, Vec<SourceLine>)> = Vec::new();
    let mut current: Option<(Event, Vec<SourceLine>)> = None;
    let mut functions: std::collections::HashMap<String, Vec<SourceLine>> =
        std::collections::HashMap::new();
    let mut function: Option<(String, Vec<SourceLine>)> = None;

    for (index, raw) in source.lines().enumerate() {
        let line = index + 1;
        let indent = indent_width(raw);
        let text = strip_comment(raw).trim().to_string();
        if text.is_empty() {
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
        if lower == "on start:"
            || (lower.starts_with("on tap ") && lower.ends_with(':'))
            || (lower.starts_with("every ") && lower.ends_with(':'))
            || (lower.starts_with("on collide ") && lower.ends_with(':'))
            || (lower.starts_with("on key ") && lower.ends_with(':'))
        {
            pending.extend(current.take());
            let event = if lower == "on start:" || lower.starts_with("every ") {
                Event::Play
            } else if lower.starts_with("on collide ") {
                Event::Collide(
                    text[11..text.len() - 1]
                        .trim()
                        .trim_matches('"')
                        .to_string(),
                )
            } else if lower.starts_with("on key ") {
                Event::Key(text[7..text.len() - 1].trim().to_ascii_lowercase())
            } else {
                Event::Tap(text[7..text.len() - 1].trim().trim_matches('"').to_string())
            };
            let mut lines = Vec::new();
            if lower.starts_with("every ") {
                let secs = lower[6..lower.len() - 1].trim();
                lines.push((line, 0, "repeat forever:".to_string()));
                lines.push((line, 4, format!("wait {secs}")));
            }
            current = Some((event, lines));
            continue;
        }
        let Some((_, lines)) = current.as_mut() else {
            return Err(err(line, "start with 'on start:'"));
        };
        lines.push((line, indent, text));
    }
    if let Some(done) = function.take() {
        functions.insert(done.0, done.1);
    }
    pending.extend(current.take());
    let mut blocks = Vec::new();
    for (event, lines) in pending {
        let commands = parse_commands(&lines, &functions, 0)?;
        blocks.push(Block { event, commands });
    }
    for body in functions.values() {
        parse_commands(body, &functions, 0)?;
    }
    if blocks.is_empty() {
        return Err(err(1, "start with 'on start:'"));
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
            let forever = count_text == "forever";
            let count = if forever {
                1
            } else {
                let n = parse_number(count_text, line)?;
                if n < 0.0 || n.fract() != 0.0 || n > 1000.0 {
                    return Err(err(line, "repeat count must be a whole number 0 to 1000"));
                }
                n as usize
            };
            let (body_lines, next) = body(i + 1);
            if body_lines.is_empty() {
                return Err(err(line, "'repeat' needs an indented body"));
            }
            let inner = parse_commands(&body_lines, functions, depth + 1)?;
            for _ in 0..count {
                commands.extend(inner.clone());
                if commands.len() > 10000 {
                    return Err(err(line, "script too large (step budget)"));
                }
            }
            if forever {
                commands.push(Command {
                    line,
                    kind: CommandKind::Loop { back: inner.len() },
                });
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
            if body_lines.is_empty() {
                return Err(err(line, "'if' needs an indented body"));
            }
            let inner = parse_commands(&body_lines, functions, depth + 1)?;
            let mut else_inner = Vec::new();
            let mut after = next;
            if next < lines.len() && lines[next].1 == *indent {
                if lines[next].2.eq_ignore_ascii_case("else:") {
                    let (else_lines, next2) = body(next + 1);
                    if else_lines.is_empty() {
                        return Err(err(lines[next].0, "'else' needs an indented body"));
                    }
                    else_inner = parse_commands(&else_lines, functions, depth + 1)?;
                    after = next2;
                } else if is_else_if(&lines[next].2) {
                    // Parse the rest of the chain as an `if` of its own:
                    // this `if`, its body and every later branch.
                    let mut chain = vec![(lines[next].0, *indent, lines[next].2[5..].to_string())];
                    let mut j = next + 1;
                    while j < lines.len() {
                        let (_, ind, txt) = &lines[j];
                        let same_chain = *ind > *indent
                            || (*ind == *indent
                                && (txt.eq_ignore_ascii_case("else:") || is_else_if(txt)));
                        if !same_chain {
                            break;
                        }
                        chain.push(lines[j].clone());
                        j += 1;
                    }
                    else_inner = parse_commands(&chain, functions, depth + 1)?;
                    after = j;
                }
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
        if lower == "else:" || is_else_if(&lower) {
            return Err(err(line, "'else' without a matching 'if'"));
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

fn is_else_if(text: &str) -> bool {
    text.to_ascii_lowercase().starts_with("else if ")
}

fn parse_simple(line: usize, text: &str) -> Result<Command, ScriptError> {
    let words = tokenize(text, line)?;
    let lower_words: Vec<String> = words.iter().map(|w| w.to_ascii_lowercase()).collect();
    let kind = match lower_words.as_slice() {
        [name, eq, value] if eq == "+=" => CommandKind::Assign {
            name: name.clone(),
            value: Expr::Add(name.clone(), parse_number(value, line)?),
        },
        [name, eq, value] if eq == "-=" => CommandKind::Assign {
            name: name.clone(),
            value: Expr::Sub(name.clone(), parse_number(value, line)?),
        },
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
        [w] if w == "say" => return Err(err(line, "say needs text")),
        [_, verb, ..] if matches!(verb.as_str(), "move" | "spin" | "jump" | "push") => {
            return Err(err(line, format!("'{verb}' needs more words")));
        }
        [_, verb, ..] => {
            let hint = match suggest(verb) {
                Some(close) => format!("did you mean '{close}'?"),
                None if verb == "fly" => "did you mean 'move'?".to_string(),
                None => "use move, spin, jump, push, wait, or say".to_string(),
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
    fn say(&mut self, text: &str);
}

pub fn run_block(block: &Block, host: &mut dyn ScriptHost) -> Result<f32, ScriptError> {
    let mut runner = Runner::from_threads(vec![Thread::new(block.commands.clone(), false)]);
    drive(&mut runner, host)
}

/// Runs a runner to the end with instant waits (preview/tests).
/// `repeat forever` bodies run once, so this always returns.
fn drive(runner: &mut Runner, host: &mut dyn ScriptHost) -> Result<f32, ScriptError> {
    runner.preview = true;
    let mut waited = 0.0;
    for _ in 0..1_000_000 {
        if runner.is_done() {
            break;
        }
        // Skip ahead to the next thread that wakes up.
        let step = runner.next_wake();
        waited += step;
        runner.tick(step, host)?;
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
    fn say(&mut self, text: &str) {
        self.said.push(text.to_string());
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
    drive(&mut Runner::new(program), &mut host)
}

/// Most event handlers (tap, collide, key) running at once.
const MAX_EVENT_THREADS: usize = 16;

/// One running block: its own position and wait timer.
struct Thread {
    commands: Vec<Command>,
    index: usize,
    wait_left: f32,
    from_event: bool,
}

impl Thread {
    fn new(commands: Vec<Command>, from_event: bool) -> Self {
        Self {
            commands,
            index: 0,
            wait_left: 0.0,
            from_event,
        }
    }

    fn is_done(&self) -> bool {
        self.index >= self.commands.len() && self.wait_left <= 0.0
    }
}

/// Resumable runner for one Play session: `wait` yields across frames
/// instead of blocking. Every block runs side by side and all of them,
/// event handlers included, share one set of variables.
pub struct Runner {
    threads: Vec<Thread>,
    vars: std::collections::HashMap<String, f32>,
    /// Preview mode: `repeat forever` does not loop.
    preview: bool,
    /// An event handler was refused since the last `take_dropped`.
    dropped: bool,
}

impl Runner {
    /// Starts every `on start:` and `every` block.
    pub fn new(program: &Program) -> Self {
        Self::from_threads(
            program
                .blocks
                .iter()
                .filter(|block| block.event == Event::Play)
                .map(|block| Thread::new(block.commands.clone(), false))
                .collect(),
        )
    }

    fn from_threads(threads: Vec<Thread>) -> Self {
        Self {
            threads,
            vars: std::collections::HashMap::new(),
            preview: false,
            dropped: false,
        }
    }

    /// True once if a handler could not start because too many were running.
    pub fn take_dropped(&mut self) -> bool {
        std::mem::take(&mut self.dropped)
    }

    /// Starts the `on tap/collide/key` blocks matching `event` (names are
    /// case-insensitive), each as its own thread. False when none started.
    pub fn spawn(&mut self, program: &Program, event: &Event) -> bool {
        let matches = |other: &Event| match (other, event) {
            (Event::Tap(a), Event::Tap(b))
            | (Event::Collide(a), Event::Collide(b))
            | (Event::Key(a), Event::Key(b)) => a.eq_ignore_ascii_case(b),
            _ => false,
        };
        let mut running = self.threads.iter().filter(|t| t.from_event).count();
        let mut started = false;
        for block in &program.blocks {
            if !matches(&block.event) || block.commands.is_empty() {
                continue;
            }
            if running >= MAX_EVENT_THREADS {
                self.dropped = true;
                break;
            }
            self.threads.push(Thread::new(block.commands.clone(), true));
            running += 1;
            started = true;
        }
        started
    }

    pub fn is_done(&self) -> bool {
        self.threads.iter().all(Thread::is_done)
    }

    /// Seconds until the earliest unfinished thread can run again.
    fn next_wake(&self) -> f32 {
        let soonest = self
            .threads
            .iter()
            .filter(|t| !t.is_done())
            .map(|t| t.wait_left.max(0.0))
            .fold(f32::MAX, f32::min);
        if soonest == f32::MAX {
            0.0
        } else {
            soonest
        }
    }

    /// Advances every thread by dt seconds. A thread that hits an error
    /// stops; the others keep running. The first error is returned.
    pub fn tick(&mut self, dt: f32, host: &mut dyn ScriptHost) -> Result<(), ScriptError> {
        let preview = self.preview;
        let vars = &mut self.vars;
        let mut first_error = None;
        self.threads
            .retain_mut(|thread| match thread.tick(dt, preview, vars, host) {
                Ok(()) => !thread.is_done(),
                Err(error) => {
                    first_error.get_or_insert(error);
                    false
                }
            });
        first_error.map_or(Ok(()), Err)
    }
}

impl Thread {
    /// Runs at most 100 commands.
    fn tick(
        &mut self,
        dt: f32,
        preview: bool,
        vars: &mut std::collections::HashMap<String, f32>,
        host: &mut dyn ScriptHost,
    ) -> Result<(), ScriptError> {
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
                            vars.get(var).copied().ok_or_else(|| {
                                err(command.line, format!("unknown variable '{var}'"))
                            })? + amount
                        }
                        Expr::Sub(var, amount) => {
                            vars.get(var).copied().ok_or_else(|| {
                                err(command.line, format!("unknown variable '{var}'"))
                            })? - amount
                        }
                    };
                    vars.insert(name.clone(), computed);
                }
                CommandKind::If {
                    name,
                    op,
                    value,
                    skip,
                } => {
                    let current = vars
                        .get(name)
                        .copied()
                        .ok_or_else(|| err(command.line, format!("unknown variable '{name}'")))?;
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
                CommandKind::Loop { back } => {
                    if !preview {
                        // index already points past this command.
                        self.index -= back + 1;
                        // One pass per 1/60 s of script time, so the speed
                        // depends on neither screen nor frame rate.
                        let left = 1.0 / 60.0 - leftover;
                        if left > 0.0 {
                            self.wait_left = left;
                            return Ok(());
                        }
                        leftover = -left;
                    }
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
        drive(&mut Runner::new(&program), &mut host).unwrap();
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
        for _ in 0..MAX_EVENT_THREADS {
            assert!(runner.spawn(&program, &tap));
        }
        assert!(!runner.take_dropped());
        assert!(!runner.spawn(&program, &tap));
        assert!(runner.take_dropped());
        assert!(!runner.take_dropped());
    }
}
