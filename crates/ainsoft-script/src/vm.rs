//! A small stack machine. Each running block keeps its own call stack,
//! so `wait` can pause anywhere, even inside a function.

use std::collections::HashMap;
use std::sync::Arc;

use ainsoft_core::glam;

use crate::value::{Value, MAX_SIZE};
use crate::{err, Axis, Block, Direction, Effect, Event, Program, ScriptError, ScriptHost};

#[path = "stdlib.rs"]
pub(crate) mod stdlib;
#[path = "types.rs"]
pub(crate) mod types;

/// Most event handlers (tap, collide, key) running at once.
pub(crate) const MAX_EVENT_THREADS: usize = 16;
/// Instructions one block may run per frame before it yields.
const FRAME_BUDGET: u32 = 10_000;
/// Instructions one block may run in a preview, so it always ends.
const PREVIEW_BUDGET: u32 = 100_000;
const MAX_CALL_DEPTH: usize = 64;
/// Most messages waiting to be delivered at the end of one frame.
const MAX_MESSAGES: usize = 64;
/// Messages a preview delivers, so two blocks cannot ping-pong forever.
const PREVIEW_MESSAGES: u32 = 1_000;
/// Rounding left over from adding up frame times; a wait this close is over.
const WAKE_SLACK: f32 = 1e-4;
/// Most values waiting on one block's stack.
const MAX_STACK: usize = 1_000;

pub(crate) type Code = Arc<Vec<(usize, Op)>>; // line, operation

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Function {
    pub params: Vec<String>,
    pub code: Code,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Binary {
    Add,
    Sub,
    Mul,
    Div,
    Rem,
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
    In,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Builtin {
    Abs,
    Floor,
    Ceil,
    Round,
    Sqrt,
    Sin,
    Cos,
    Min,
    Max,
    Random,
    Len,
    Str,
    Num,
    Range,
    Append,
    Has,
    Remove,
    Keys,
    X,
    Y,
    Z,
    Distance,
    Burst,
    UiText,
    UiButton,
    UiBar,
    UiHide,
    Sound,
    Beep,
    Send,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Op {
    Push(Value),
    Load(String),
    /// Writes a local if one has this name, else the shared variable.
    Store(String),
    /// `let`: a local inside a function.
    Declare(String),
    /// Stack holds this many indexes, then the value.
    StoreIndex(String, usize, Option<Binary>),
    Pop(usize),
    Neg,
    Not,
    ToBool,
    Binary(Binary),
    List(usize),
    Map(usize),
    Index,
    Call(usize),
    Builtin(Builtin, usize),
    Lib(stdlib::Lib, usize),
    /// Errors unless the top value has this type.
    Check(types::Type, String),
    Return,
    Jump(usize),
    JumpUnless(usize),
    /// `and` / `or`: jump and keep the value, else drop it.
    ShortCircuit {
        when: bool,
        to: usize,
    },
    /// Stack holds the count left.
    RepeatNext(usize),
    /// Stack holds a list and the next position.
    ForNext(String, usize),
    /// End of a `repeat forever` pass; a jump back follows.
    Yield,
    Wait,
    Breakpoint,
    Say(usize),
    Move(String, Direction),
    Spin(String, Axis),
    JumpObject(String),
    PushObject(String, Direction),
    /// Stack holds the distance and the seconds.
    Glide(String, Direction, Ease),
    /// Pops this many values; pushes whether the one below equals any.
    Case(usize),
    /// Ends this block.
    Stop,
}

struct Frame {
    code: Code,
    pc: usize,
    locals: HashMap<String, Value>,
    /// Stack height when the frame started.
    base: usize,
    function: bool,
}

struct Thread {
    frames: Vec<Frame>,
    stack: Vec<Value>,
    wait_left: f32,
    from_event: bool,
    ran: u32,
    /// Waited a frame or more since the last `repeat forever` pass.
    slept: bool,
    glide: Option<Glide>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Ease {
    Linear,
    In,
    Out,
    InOut,
}

impl Ease {
    /// Progress 0..1 reshaped by the easing curve.
    fn at(self, t: f32) -> f32 {
        let t = t.clamp(0.0, 1.0);
        match self {
            Ease::Linear => t,
            Ease::In => t * t,
            Ease::Out => 1.0 - (1.0 - t) * (1.0 - t),
            Ease::InOut => t * t * (3.0 - 2.0 * t),
        }
    }
}

/// A movement spread over several frames.
struct Glide {
    object: String,
    total: glam::Vec3,
    moved: f32,
    elapsed: f32,
    seconds: f32,
    ease: Ease,
    line: usize,
}

/// State every block of one Play session shares.
struct Shared {
    functions: Arc<Vec<Function>>,
    vars: HashMap<String, Value>,
    /// Preview mode: `repeat forever` does not loop.
    preview: bool,
    seed: u64,
    /// Seconds of Play time so far, for `time()`.
    clock: f64,
    /// Messages sent during this frame, with their data.
    outbox: Vec<(String, Value)>,
    paused: bool,
    paused_line: Option<usize>,
    stepping: bool,
    breakpoints: bool,
}

/// Resumable runner for one Play session: `wait` yields across frames
/// instead of blocking. Every block runs side by side and all of them,
/// event handlers included, share one set of variables.
pub struct Runner {
    threads: Vec<Thread>,
    shared: Shared,
    /// The `on message` blocks.
    listeners: Vec<Block>,
    delivered: u32,
    /// An event handler was refused since the last `take_dropped`.
    dropped: bool,
}

impl Runner {
    /// Starts every `on start:` and `every` block.
    pub fn new(program: &Program) -> Self {
        let mut runner = Self::empty(program);
        runner.threads = program
            .blocks
            .iter()
            .filter(|block| block.event == Event::Play)
            .map(|block| Thread::new(block.code.clone(), false))
            .collect();
        runner
    }

    pub(crate) fn single(program: &Program, block: &Block) -> Self {
        let mut runner = Self::empty(program);
        runner.threads = vec![Thread::new(block.code.clone(), false)];
        runner
    }

    fn empty(program: &Program) -> Self {
        let seed = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(1, |d| d.as_nanos() as u64);
        Self {
            threads: Vec::new(),
            shared: Shared {
                functions: program.functions.clone(),
                vars: HashMap::new(),
                preview: false,
                seed: seed | 1,
                clock: 0.0,
                outbox: Vec::new(),
                paused: false,
                paused_line: None,
                stepping: false,
                breakpoints: true,
            },
            listeners: program
                .blocks
                .iter()
                .filter(|b| matches!(b.event, Event::Message(_)) && !b.code.is_empty())
                .cloned()
                .collect(),
            delivered: 0,
            dropped: false,
        }
    }

    /// Live variables for the debugger panel, sorted by name.
    pub fn variables(&self) -> Vec<(String, String)> {
        let mut vars: Vec<(String, String)> = self
            .shared
            .vars
            .iter()
            .map(|(name, value)| (name.clone(), value.to_string()))
            .collect();
        vars.sort();
        vars
    }

    /// Makes `breakpoint` lines do nothing.
    pub fn ignore_breakpoints(&mut self) {
        self.shared.breakpoints = false;
        self.resume();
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
            | (Event::Key(a), Event::Key(b))
            | (Event::Button(a), Event::Button(b))
            | (Event::Message(a), Event::Message(b)) => a.eq_ignore_ascii_case(b),
            _ => false,
        };
        let mut running = self.threads.iter().filter(|t| t.from_event).count();
        let mut started = false;
        for block in &program.blocks {
            if !matches(&block.event) || block.code.is_empty() {
                continue;
            }
            if running >= MAX_EVENT_THREADS {
                self.dropped = true;
                break;
            }
            self.threads.push(Thread::new(block.code.clone(), true));
            running += 1;
            started = true;
        }
        started
    }

    pub fn is_done(&self) -> bool {
        self.threads.iter().all(Thread::is_done)
    }

    /// Advances every thread by dt seconds. A thread that hits an error
    /// stops; the others keep running. The first error is returned.
    pub fn is_paused(&self) -> bool {
        self.shared.paused
    }

    pub fn resume(&mut self) {
        self.shared.paused = false;
        self.shared.paused_line = None;
        self.shared.stepping = false;
    }

    pub fn paused_line(&self) -> Option<usize> {
        self.shared.paused_line
    }

    /// Runs one frame, then pauses again.
    pub fn step(&mut self) {
        self.shared.paused = false;
        self.shared.stepping = true;
    }

    pub fn tick(&mut self, dt: f32, host: &mut dyn ScriptHost) -> Result<(), ScriptError> {
        if self.shared.paused && !self.shared.preview {
            return Ok(());
        }
        let shared = &mut self.shared;
        shared.clock += f64::from(dt.max(0.0));
        let mut first_error = None;
        self.threads
            .retain_mut(|thread| match thread.tick(dt, shared, host) {
                Ok(()) => !thread.is_done(),
                Err(error) => {
                    first_error.get_or_insert(error);
                    false
                }
            });
        self.deliver();
        if self.shared.stepping {
            self.shared.stepping = false;
            if !self.threads.is_empty() {
                self.shared.paused = true;
            }
        }
        first_error.map_or(Ok(()), Err)
    }

    /// Starts the listeners of every message sent this frame. They run
    /// from the next frame, with the sent value in `data`.
    fn deliver(&mut self) {
        for (name, data) in std::mem::take(&mut self.shared.outbox) {
            if self.shared.preview {
                if self.delivered >= PREVIEW_MESSAGES {
                    break;
                }
                self.delivered += 1;
            }
            let mut running = self.threads.iter().filter(|t| t.from_event).count();
            for block in &self.listeners {
                if !matches!(&block.event, Event::Message(n) if *n == name) {
                    continue;
                }
                if running >= MAX_EVENT_THREADS {
                    self.dropped = true;
                    break;
                }
                let mut thread = Thread::new(block.code.clone(), true);
                thread.frames[0].locals.insert("data".into(), data.clone());
                self.threads.push(thread);
                running += 1;
            }
        }
    }

    /// Runs to the end with instant waits and returns the time waited.
    pub(crate) fn drive(&mut self, host: &mut dyn ScriptHost) -> Result<f32, ScriptError> {
        self.shared.preview = true;
        let mut waited = 0.0;
        for _ in 0..1_000_000 {
            if self.is_done() {
                break;
            }
            // Skip ahead to the next thread that wakes up.
            let step = self
                .threads
                .iter()
                .filter(|t| !t.is_done())
                .map(|t| match &t.glide {
                    Some(glide) => glide.seconds,
                    None => t.wait_left.max(0.0),
                })
                .fold(f32::MAX, f32::min);
            waited += step;
            self.tick(step, host)?;
        }
        Ok(waited)
    }
}

impl Thread {
    fn new(code: Code, from_event: bool) -> Self {
        Self {
            frames: vec![Frame {
                code,
                pc: 0,
                locals: HashMap::new(),
                base: 0,
                function: false,
            }],
            stack: Vec::new(),
            wait_left: 0.0,
            from_event,
            ran: 0,
            slept: false,
            glide: None,
        }
    }

    fn is_done(&self) -> bool {
        self.frames.is_empty() && self.wait_left <= 0.0 && self.glide.is_none()
    }

    fn pop(&mut self) -> Value {
        // The compiler balances the stack; the fallback is never used.
        self.stack.pop().unwrap_or(Value::Bool(false))
    }

    fn pop_many(&mut self, count: usize) -> Vec<Value> {
        let at = self.stack.len().saturating_sub(count);
        self.stack.split_off(at)
    }

    fn number(&mut self, line: usize) -> Result<f64, ScriptError> {
        number(&self.pop(), line)
    }

    fn tick(
        &mut self,
        dt: f32,
        shared: &mut Shared,
        host: &mut dyn ScriptHost,
    ) -> Result<(), ScriptError> {
        let mut leftover = 0.0;
        if let Some(glide) = &mut self.glide {
            let step = dt.max(0.0).min(glide.seconds - glide.elapsed);
            glide.elapsed += step;
            let done = glide.seconds - glide.elapsed <= WAKE_SLACK;
            let progress = if done {
                1.0
            } else {
                glide.ease.at(glide.elapsed / glide.seconds)
            };
            let part = glide.total * (progress - glide.moved);
            glide.moved = progress;
            if !host.move_object(&glide.object, part) {
                return Err(no_object(glide.line, &glide.object, host));
            }
            if !done {
                return Ok(());
            }
            leftover = dt.max(0.0) - step;
            self.glide = None;
        } else if self.wait_left > 0.0 {
            self.wait_left -= dt.max(0.0);
            if self.wait_left > WAKE_SLACK {
                return Ok(());
            }
            leftover = -self.wait_left;
            self.wait_left = 0.0;
        }
        let mut budget = FRAME_BUDGET;
        while let Some(frame) = self.frames.last_mut() {
            let Some((line, op)) = frame.code.get(frame.pc).cloned() else {
                // Fell off the end: a function then returns `false`.
                let done = self.frames.pop().expect("frame");
                self.stack.truncate(done.base);
                if done.function {
                    self.stack.push(Value::Bool(false));
                }
                continue;
            };
            if shared.preview && self.ran >= PREVIEW_BUDGET {
                self.frames.clear();
                break;
            }
            if budget == 0 {
                break;
            }
            budget -= 1;
            self.ran = self.ran.saturating_add(1);
            frame.pc += 1;
            match op {
                Op::Push(value) => self.stack.push(value),
                Op::Load(name) => {
                    let value = frame
                        .locals
                        .get(&name)
                        .or_else(|| shared.vars.get(&name))
                        .cloned()
                        .ok_or_else(|| err(line, format!("unknown variable '{name}'")))?;
                    self.stack.push(value);
                }
                Op::Store(name) => {
                    let value = self.pop();
                    let frame = self.frames.last_mut().expect("frame");
                    match frame.locals.get_mut(&name) {
                        Some(local) => *local = value,
                        None => {
                            shared.vars.insert(name, value);
                        }
                    }
                }
                Op::Declare(name) => {
                    let value = self.pop();
                    let frame = self.frames.last_mut().expect("frame");
                    if frame.function {
                        frame.locals.insert(name, value);
                    } else {
                        shared.vars.insert(name, value);
                    }
                }
                Op::StoreIndex(name, depth, change) => {
                    let value = self.pop();
                    let indexes = self.pop_many(depth);
                    let frame = self.frames.last_mut().expect("frame");
                    let target = match frame.locals.get_mut(&name) {
                        Some(local) => local,
                        None => shared
                            .vars
                            .get_mut(&name)
                            .ok_or_else(|| err(line, format!("unknown variable '{name}'")))?,
                    };
                    store_at(target, &indexes, value, change, &name, line)?;
                    check_size(target, line)?;
                }
                Op::Pop(count) => {
                    self.pop_many(count);
                }
                Op::Neg => {
                    let n = self.number(line)?;
                    self.stack.push(Value::Number(-n));
                }
                Op::Not => {
                    let value = self.pop();
                    self.stack.push(Value::Bool(!value.truthy()));
                }
                Op::ToBool => {
                    let value = self.pop();
                    self.stack.push(Value::Bool(value.truthy()));
                }
                Op::Binary(op) => {
                    let b = self.pop();
                    let a = self.pop();
                    self.stack.push(binary(op, a, b, line)?);
                }
                Op::List(count) => {
                    let list = Value::List(self.pop_many(count));
                    check_size(&list, line)?;
                    self.stack.push(list);
                }
                Op::Map(count) => {
                    let mut pairs = self.pop_many(count * 2).into_iter();
                    let mut map = std::collections::BTreeMap::new();
                    while let (Some(key), Some(value)) = (pairs.next(), pairs.next()) {
                        map.insert(key.to_string(), value);
                    }
                    let map = Value::Map(map);
                    check_size(&map, line)?;
                    self.stack.push(map);
                }
                Op::Index => {
                    let index = self.pop();
                    let value = match self.pop() {
                        Value::List(mut items) => {
                            let at = position_in(&index, items.len(), line)?;
                            items.swap_remove(at)
                        }
                        Value::Text(text) => {
                            let at = position_in(&index, text.chars().count(), line)?;
                            Value::Text(text.chars().skip(at).take(1).collect())
                        }
                        Value::Map(mut map) => {
                            let key = index.to_string();
                            map.remove(&key).ok_or_else(|| no_key(line, &key))?
                        }
                        _ => return Err(err(line, "only lists, maps and text have items")),
                    };
                    self.stack.push(value);
                }
                Op::Call(id) => {
                    if self.frames.len() > MAX_CALL_DEPTH {
                        return Err(err(line, "functions call each other too deeply"));
                    }
                    let function = &shared.functions[id];
                    let args = self.pop_many(function.params.len());
                    self.frames.push(Frame {
                        code: function.code.clone(),
                        pc: 0,
                        locals: function.params.iter().cloned().zip(args).collect(),
                        base: self.stack.len(),
                        function: true,
                    });
                }
                Op::Builtin(Builtin::Send, count) => {
                    let mut args = self.pop_many(count).into_iter();
                    let name = args.next().map(|v| v.to_string()).unwrap_or_default();
                    let data = args.next().unwrap_or(Value::Bool(false));
                    if shared.outbox.len() >= MAX_MESSAGES {
                        return Err(err(line, "too many messages at once"));
                    }
                    shared.outbox.push((name.to_ascii_lowercase(), data));
                    self.stack.push(Value::Bool(false));
                }
                Op::Builtin(builtin, count) => {
                    let args = self.pop_many(count);
                    let value = call_builtin(builtin, &args, &mut shared.seed, &mut *host, line)?;
                    check_size(&value, line)?;
                    self.stack.push(value);
                }
                Op::Lib(function, count) => {
                    let args = self.pop_many(count);
                    let (seed, clock) = (&mut shared.seed, shared.clock);
                    let value = stdlib::call(function, &args, seed, clock, &mut *host, line)?;
                    check_size(&value, line)?;
                    self.stack.push(value);
                }
                Op::Check(kind, what) => {
                    if let Some(value) = self.stack.last() {
                        kind.check(value, &what, line)?;
                    }
                }
                Op::Return => {
                    let value = self.pop();
                    let done = self.frames.pop().expect("frame");
                    self.stack.truncate(done.base);
                    self.stack.push(value);
                }
                Op::Jump(to) => frame.pc = to,
                Op::JumpUnless(to) => {
                    if !self.pop().truthy() {
                        self.frames.last_mut().expect("frame").pc = to;
                    }
                }
                Op::ShortCircuit { when, to } => {
                    if self.stack.last().is_some_and(|v| v.truthy() == when) {
                        frame.pc = to;
                    } else {
                        self.pop();
                    }
                }
                Op::RepeatNext(exit) => match self.stack.last_mut() {
                    Some(Value::Number(left)) if *left >= 1.0 => *left -= 1.0,
                    _ => frame.pc = exit,
                },
                Op::ForNext(name, exit) => {
                    let top = self.stack.len();
                    let next = match self.stack.get(top.wrapping_sub(2)..) {
                        Some([Value::List(items), Value::Number(at)]) => {
                            items.get(*at as usize).cloned()
                        }
                        Some([Value::Map(map), Value::Number(at)]) => {
                            map.keys().nth(*at as usize).cloned().map(Value::Text)
                        }
                        _ => return Err(err(line, "'for' needs a list or map")),
                    };
                    let Some(item) = next else {
                        frame.pc = exit;
                        continue;
                    };
                    if let Some(Value::Number(at)) = self.stack.last_mut() {
                        *at += 1.0;
                    }
                    if frame.function {
                        frame.locals.insert(name, item);
                    } else {
                        shared.vars.insert(name, item);
                    }
                }
                Op::Yield => {
                    if shared.preview {
                        // Skip the jump back.
                        frame.pc += 1;
                    } else if std::mem::take(&mut self.slept) {
                        // This pass already took its time.
                    } else {
                        // One pass per 1/60 s of script time, so the speed
                        // depends on neither screen nor frame rate.
                        let left = 1.0 / 60.0 - leftover;
                        if left > 0.0 {
                            // Run the jump back after waking up.
                            self.wait_left = left;
                            return Ok(());
                        }
                        leftover = -left;
                    }
                }
                Op::Breakpoint => {
                    if shared.breakpoints {
                        if !shared.preview {
                            shared.paused = true;
                            shared.paused_line = Some(line);
                        }
                        return Ok(());
                    }
                }
                Op::Wait => {
                    let seconds = self.number(line)? as f32;
                    self.wait_left = (seconds.max(0.0) - leftover).max(0.0);
                    self.slept |= seconds >= 1.0 / 60.0 - WAKE_SLACK;
                    return Ok(());
                }
                Op::Case(count) => {
                    let options = self.pop_many(count);
                    let found = self
                        .stack
                        .last()
                        .is_some_and(|value| options.iter().any(|o| o.same(value)));
                    self.stack.push(Value::Bool(found));
                }
                Op::Stop => {
                    self.frames.clear();
                    self.stack.clear();
                }
                Op::Glide(object, direction, ease) => {
                    let seconds = self.number(line)? as f32;
                    let left = direction.vector() * self.number(line)? as f32;
                    // An instant glide is a move; this also checks the name.
                    let now = if seconds > 0.0 {
                        glam::Vec3::ZERO
                    } else {
                        left
                    };
                    if !host.move_object(&object, now) {
                        return Err(no_object(line, &object, host));
                    }
                    self.slept |= seconds >= 1.0 / 60.0 - WAKE_SLACK;
                    if seconds > 0.0 {
                        self.glide = Some(Glide {
                            object,
                            total: left,
                            moved: 0.0,
                            elapsed: 0.0,
                            seconds,
                            ease,
                            line,
                        });
                        return Ok(());
                    }
                }
                Op::Say(count) => {
                    let text: String = self.pop_many(count).iter().map(Value::to_string).collect();
                    host.say(&text);
                }
                Op::Move(object, direction) => {
                    let amount = self.number(line)? as f32;
                    if !host.move_object(&object, direction.vector() * amount) {
                        return Err(no_object(line, &object, host));
                    }
                }
                Op::Spin(object, axis) => {
                    let angle = (self.number(line)? as f32).to_radians();
                    let rotation = match axis {
                        Axis::X => glam::Quat::from_rotation_x(angle),
                        Axis::Y => glam::Quat::from_rotation_y(angle),
                        Axis::Z => glam::Quat::from_rotation_z(angle),
                    };
                    if !host.rotate_object(&object, rotation) {
                        return Err(no_object(line, &object, host));
                    }
                }
                Op::JumpObject(object) => {
                    let power = self.number(line)? as f32;
                    if !host.jump_object(&object, power) {
                        return Err(no_object(line, &object, host));
                    }
                }
                Op::PushObject(object, direction) => {
                    let amount = self.number(line)? as f32;
                    if !host.push_object(&object, direction.vector() * amount) {
                        return Err(no_object(line, &object, host));
                    }
                }
            }
            if self.stack.len() > MAX_STACK {
                return Err(err(line, "too many values at once"));
            }
        }
        Ok(())
    }
}

/// `target[a][b]... = value`, or a compound change of that item.
fn store_at(
    target: &mut Value,
    indexes: &[Value],
    mut value: Value,
    change: Option<Binary>,
    name: &str,
    line: usize,
) -> Result<(), ScriptError> {
    let Some((index, rest)) = indexes.split_first() else {
        return Ok(());
    };
    match target {
        Value::List(items) => {
            let at = position_in(index, items.len(), line)?;
            if !rest.is_empty() {
                return store_at(&mut items[at], rest, value, change, name, line);
            }
            if let Some(op) = change {
                value = binary(op, items[at].clone(), value, line)?;
            }
            items[at] = value;
        }
        Value::Map(map) => {
            let key = index.to_string();
            if !rest.is_empty() {
                let inner = map.get_mut(&key).ok_or_else(|| no_key(line, &key))?;
                return store_at(inner, rest, value, change, name, line);
            }
            if let Some(op) = change {
                let old = map.get(&key).ok_or_else(|| no_key(line, &key))?;
                value = binary(op, old.clone(), value, line)?;
            }
            map.insert(key, value);
        }
        _ => return Err(err(line, format!("'{name}' is not a list or map"))),
    }
    Ok(())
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

fn number(value: &Value, line: usize) -> Result<f64, ScriptError> {
    match value {
        Value::Number(n) => Ok(*n),
        other => Err(err(line, format!("'{other}' is not a number"))),
    }
}

fn finite(n: f64, line: usize) -> Result<Value, ScriptError> {
    // Hosts work in f32, so stay inside its range.
    if (n as f32).is_finite() {
        Ok(Value::Number(n))
    } else {
        Err(err(line, "math error (divided by zero or number too big)"))
    }
}

fn check_size(value: &Value, line: usize) -> Result<(), ScriptError> {
    if value.size() > MAX_SIZE {
        return Err(err(line, "list or text is too big"));
    }
    Ok(())
}

fn no_key(line: usize, key: &str) -> ScriptError {
    err(line, format!("no key '{key}' in this map"))
}

fn position_in(index: &Value, len: usize, line: usize) -> Result<usize, ScriptError> {
    let n = number(index, line)?;
    if n < 0.0 || n.fract() != 0.0 || n >= len as f64 {
        return Err(err(line, format!("no item {index} (size is {len})")));
    }
    Ok(n as usize)
}

fn binary(op: Binary, a: Value, b: Value, line: usize) -> Result<Value, ScriptError> {
    use Binary::*;
    match op {
        Eq => return Ok(Value::Bool(a.same(&b))),
        Ne => return Ok(Value::Bool(!a.same(&b))),
        In => return contains(&b, &a, line).map(Value::Bool),
        Add if matches!(a, Value::Text(_)) || matches!(b, Value::Text(_)) => {
            let text = Value::Text(format!("{a}{b}"));
            check_size(&text, line)?;
            return Ok(text);
        }
        _ => {}
    }
    let (a, b) = (number(&a, line)?, number(&b, line)?);
    match op {
        Add => finite(a + b, line),
        Sub => finite(a - b, line),
        Mul => finite(a * b, line),
        Div => finite(a / b, line),
        Rem => finite(a.rem_euclid(b), line),
        Lt => Ok(Value::Bool(a < b)),
        Le => Ok(Value::Bool(a <= b)),
        Gt => Ok(Value::Bool(a > b)),
        Ge => Ok(Value::Bool(a >= b)),
        Eq | Ne | In => unreachable!(),
    }
}

fn contains(whole: &Value, item: &Value, line: usize) -> Result<bool, ScriptError> {
    Ok(match whole {
        Value::List(items) => items.iter().any(|i| i.same(item)),
        Value::Map(map) => map.contains_key(&item.to_string()),
        Value::Text(text) => text.contains(&item.to_string()),
        _ => return Err(err(line, "'in' and has() need a list, map or text")),
    })
}

fn call_builtin(
    builtin: Builtin,
    args: &[Value],
    seed: &mut u64,
    host: &mut dyn ScriptHost,
    line: usize,
) -> Result<Value, ScriptError> {
    use Builtin::*;
    let n = |i: usize| number(&args[i], line);
    let at = |i: usize| {
        let name = args[i].to_string();
        host.position(&name)
            .ok_or_else(|| no_object(line, &name, &*host))
    };
    let id = |i: usize| args[i].to_string().to_ascii_lowercase();
    let percent = |i: usize| n(i).map(|v| v.clamp(0.0, 100.0) as f32);
    // Effects show something and give back `false`.
    let effect = match builtin {
        Burst => Some(Effect::Burst {
            at: at(0)?,
            color: id(1),
            count: n(2)?.clamp(0.0, 200.0) as u32,
        }),
        UiText => Some(Effect::Text {
            id: id(0),
            text: args[1].to_string(),
            x: percent(2)?,
            y: percent(3)?,
        }),
        UiButton => Some(Effect::Button {
            id: id(0),
            label: args[1].to_string(),
            x: percent(2)?,
            y: percent(3)?,
        }),
        UiBar => {
            let (value, max) = (n(1)?, n(2)?);
            let fraction = if max > 0.0 {
                (value / max).clamp(0.0, 1.0)
            } else {
                0.0
            };
            Some(Effect::Bar {
                id: id(0),
                fraction: fraction as f32,
                x: percent(3)?,
                y: percent(4)?,
            })
        }
        UiHide => Some(Effect::Hide(id(0))),
        Sound => {
            let (from, to, seconds) = match id(0).as_str() {
                "jump" => (300.0, 700.0, 0.18),
                "coin" => (990.0, 1320.0, 0.15),
                "hit" => (220.0, 60.0, 0.2),
                "win" => (500.0, 1200.0, 0.6),
                "lose" => (500.0, 120.0, 0.7),
                "click" => (800.0, 800.0, 0.05),
                other => {
                    return Err(err(
                        line,
                        format!("unknown sound '{other}'. Use jump/coin/hit/win/lose/click"),
                    ))
                }
            };
            Some(Effect::Sound { from, to, seconds })
        }
        Beep => {
            let hz = n(0)?.clamp(50.0, 5000.0) as f32;
            Some(Effect::Sound {
                from: hz,
                to: hz,
                seconds: n(1)?.clamp(0.02, 2.0) as f32,
            })
        }
        _ => None,
    };
    if let Some(effect) = effect {
        host.effect(effect);
        return Ok(Value::Bool(false));
    }
    let value = match builtin {
        Abs => n(0)?.abs(),
        Floor => n(0)?.floor(),
        Ceil => n(0)?.ceil(),
        Round => n(0)?.round(),
        Sqrt => n(0)?.sqrt(),
        Sin => n(0)?.to_radians().sin(),
        Cos => n(0)?.to_radians().cos(),
        Min | Max => {
            let mut best = n(0)?;
            for i in 1..args.len() {
                let next = n(i)?;
                best = if builtin == Min {
                    best.min(next)
                } else {
                    best.max(next)
                };
            }
            best
        }
        Random => {
            // xorshift64: plenty for games.
            *seed ^= *seed << 13;
            *seed ^= *seed >> 7;
            *seed ^= *seed << 17;
            let unit = (*seed >> 11) as f64 / (1u64 << 53) as f64;
            let (low, high) = (n(0)?, n(1)?);
            low + unit * (high - low)
        }
        Len => match &args[0] {
            Value::List(l) => l.len() as f64,
            Value::Text(t) => t.chars().count() as f64,
            Value::Map(m) => m.len() as f64,
            _ => return Err(err(line, "len() needs a list, map or text")),
        },
        Str => return Ok(Value::Text(args[0].to_string())),
        Num => args[0]
            .to_string()
            .trim()
            .parse()
            .map_err(|_| err(line, format!("'{}' is not a number", args[0])))?,
        Range => {
            let (from, to) = if args.len() == 1 {
                (0.0, n(0)?)
            } else {
                (n(0)?, n(1)?)
            };
            let count = (to - from).ceil().max(0.0);
            if count >= MAX_SIZE as f64 {
                return Err(err(line, "range is too big"));
            }
            let items = (0..count as usize).map(|i| Value::Number(from + i as f64));
            return Ok(Value::List(items.collect()));
        }
        Append => {
            let Value::List(items) = &args[0] else {
                return Err(err(line, "append() needs a list"));
            };
            let mut items = items.clone();
            items.push(args[1].clone());
            return Ok(Value::List(items));
        }
        Has => return contains(&args[0], &args[1], line).map(Value::Bool),
        Remove => {
            return match &args[0] {
                Value::List(items) => {
                    let mut items = items.clone();
                    let at = position_in(&args[1], items.len(), line)?;
                    items.remove(at);
                    Ok(Value::List(items))
                }
                Value::Map(map) => {
                    let mut map = map.clone();
                    map.remove(&args[1].to_string());
                    Ok(Value::Map(map))
                }
                _ => Err(err(line, "remove() needs a list or map")),
            }
        }
        Keys => {
            let Value::Map(map) = &args[0] else {
                return Err(err(line, "keys() needs a map"));
            };
            let keys = map.keys().cloned().map(Value::Text);
            return Ok(Value::List(keys.collect()));
        }
        X => f64::from(at(0)?.x),
        Y => f64::from(at(0)?.y),
        Z => f64::from(at(0)?.z),
        Distance => f64::from(at(0)?.distance(at(1)?)),
        Burst | UiText | UiButton | UiBar | UiHide | Sound | Beep | Send => {
            unreachable!("handled above")
        }
    };
    finite(value, line)
}
