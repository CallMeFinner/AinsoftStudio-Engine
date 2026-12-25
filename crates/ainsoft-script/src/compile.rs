//! Turns AE source into stack machine code.

use std::collections::HashMap;
use std::sync::Arc;

use crate::value::Value;
use crate::vm::types::{self, Type};
use crate::vm::{stdlib, Binary, Builtin, Function, Op};
use crate::{err, suggest, Axis, Block, Direction, Event, Program, ScriptError};

type SourceLine = (usize, usize, String); // line, indent, text

/// Deepest nesting of blocks, and of brackets inside one expression.
const MAX_DEPTH: usize = 16;
const MAX_NESTING: usize = 32;
/// Most tokens in one expression.
const MAX_TOKENS: usize = 256;

const RESERVED: [&str; 17] = [
    "if", "elif", "else", "while", "for", "in", "repeat", "break", "continue", "return", "let",
    "and", "or", "not", "true", "false", "function",
];

/// Removes a `#` comment. A `#` inside quotes is text. On a `say` line
/// only a `#` followed by a space (or ending the line) starts a comment,
/// so `say Level #1` keeps its number.
pub(crate) fn strip_comment(raw: &str) -> &str {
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

/// Width of a line's leading whitespace; a tab counts as four spaces.
fn indent_width(raw: &str) -> usize {
    raw.chars()
        .take_while(|c| c.is_whitespace())
        .map(|c| if c == '\t' { 4 } else { 1 })
        .sum()
}

/// Turns the commas outside brackets and quotes into spaces.
fn split_args(args: &str) -> String {
    let (mut depth, mut quoted) = (0i32, false);
    args.chars()
        .map(|c| {
            match c {
                '"' => quoted = !quoted,
                '(' | '[' | '{' if !quoted => depth += 1,
                ')' | ']' | '}' if !quoted => depth -= 1,
                ',' if !quoted && depth == 0 => return ' ',
                _ => {}
            }
            c
        })
        .collect()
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
        } else if (lower.starts_with("every ") || lower.starts_with("after "))
            && lower.ends_with("s:")
        {
            text = format!("{} {}:", &lower[..5], &trimmed[6..trimmed.len() - 2]);
        } else if lower.starts_with("self.") {
            let inner = trimmed[5..].strip_suffix(')').unwrap_or(&trimmed[5..]);
            if let Some((verb, args)) = inner.split_once('(') {
                let node = if node.contains(char::is_whitespace) {
                    format!("\"{node}\"")
                } else {
                    node.clone()
                };
                let args = split_args(args);
                let parts: Vec<&str> = args.split_whitespace().collect();
                text = if verb == "glide" && parts.len() >= 3 {
                    let ease = if parts.len() > 3 {
                        format!(" ease {}", parts[3])
                    } else {
                        String::new()
                    };
                    format!(
                        "{node} glide {} {} over {}{ease}",
                        parts[0], parts[1], parts[2]
                    )
                } else {
                    format!("{node} {verb} {args}")
                };
            }
        } else if lower.starts_with("ui.set(") {
            text = format!("say {}", trimmed[7..].trim_end_matches(')'));
        }
        out.push(format!("{}{}", " ".repeat(indent), text));
    }
    out.join("\n")
}

#[derive(Clone, Debug, PartialEq)]
enum Token {
    Number(f64),
    Text(String),
    Name(String),
    Symbol(&'static str),
}

const SYMBOLS: [&str; 25] = [
    "==", "!=", "<=", ">=", "+=", "-=", "*=", "/=", "<", ">", "=", "+", "-", "*", "/", "%", "(",
    ")", "[", "]", ",", ".", "{", "}", ":",
];

fn lex(text: &str, line: usize) -> Result<Vec<Token>, ScriptError> {
    let mut tokens = Vec::new();
    let mut rest = text.trim_start();
    while let Some(first) = rest.chars().next() {
        let used = if first == '"' {
            let mut text = String::new();
            let mut chars = rest[1..].char_indices();
            let end = loop {
                match chars.next() {
                    Some((at, '"')) => break at,
                    Some((_, '\\')) => match chars.next() {
                        Some((_, '"')) => text.push('"'),
                        Some((_, '\\')) => text.push('\\'),
                        Some((_, 'n')) => text.push('\n'),
                        Some((_, other)) => {
                            text.push('\\');
                            text.push(other);
                        }
                        None => return Err(err(line, "missing closing quote")),
                    },
                    Some((_, c)) => text.push(c),
                    None => return Err(err(line, "missing closing quote")),
                }
            };
            tokens.push(Token::Text(text));
            end + 2
        } else if first.is_ascii_digit()
            || (first == '.' && rest[1..].starts_with(|c: char| c.is_ascii_digit()))
        {
            let end = rest
                .find(|c: char| !(c.is_ascii_digit() || c == '.'))
                .unwrap_or(rest.len());
            let word = &rest[..end];
            let value: f64 = word
                .parse()
                .map_err(|_| err(line, format!("'{word}' is not a number")))?;
            if !(value as f32).is_finite() {
                return Err(err(line, "number must be finite"));
            }
            tokens.push(Token::Number(value));
            end
        } else if first.is_alphabetic() || first == '_' {
            let end = rest
                .find(|c: char| !(c.is_alphanumeric() || c == '_'))
                .unwrap_or(rest.len());
            tokens.push(Token::Name(rest[..end].to_ascii_lowercase()));
            end
        } else {
            let symbol = SYMBOLS
                .iter()
                .find(|s| rest.starts_with(**s))
                .ok_or_else(|| err(line, format!("unexpected '{first}'")))?;
            tokens.push(Token::Symbol(symbol));
            symbol.len()
        };
        rest = rest[used..].trim_start();
        if tokens.len() > MAX_TOKENS {
            return Err(err(line, "line is too long, split it up"));
        }
    }
    Ok(tokens)
}

fn builtin(name: &str) -> Option<(Builtin, usize, usize)> {
    use Builtin::*;
    Some(match name {
        "abs" => (Abs, 1, 1),
        "floor" => (Floor, 1, 1),
        "ceil" => (Ceil, 1, 1),
        "round" => (Round, 1, 1),
        "sqrt" => (Sqrt, 1, 1),
        "sin" => (Sin, 1, 1),
        "cos" => (Cos, 1, 1),
        "min" => (Min, 1, 16),
        "max" => (Max, 1, 16),
        "random" => (Random, 2, 2),
        "len" => (Len, 1, 1),
        "str" => (Str, 1, 1),
        "num" => (Num, 1, 1),
        "range" => (Range, 1, 2),
        "append" => (Append, 2, 2),
        "has" => (Has, 2, 2),
        "remove" => (Remove, 2, 2),
        "keys" => (Keys, 1, 1),
        "x" => (X, 1, 1),
        "y" => (Y, 1, 1),
        "z" => (Z, 1, 1),
        "distance" => (Distance, 2, 2),
        "burst" => (Burst, 3, 3),
        "sound" => (Sound, 1, 1),
        "beep" => (Beep, 2, 2),
        "ui_text" => (UiText, 4, 4),
        "ui_button" => (UiButton, 4, 4),
        "ui_bar" => (UiBar, 5, 5),
        "ui_hide" => (UiHide, 1, 1),
        "send" => (Send, 1, 2),
        _ => return None,
    })
}

/// Name to (index, parameter count).
type Signatures = HashMap<String, (usize, usize)>;

struct Loop {
    breaks: Vec<usize>,
    continues: Vec<usize>,
}

struct Compiler<'a> {
    signatures: &'a Signatures,
    code: Vec<(usize, Op)>,
    loops: Vec<Loop>,
    in_function: bool,
    /// Declared variable types visible here.
    types: HashMap<String, Type>,
    returns: &'a [Option<Type>],
    result: Option<Type>,
    locks: std::collections::HashSet<String>,
}

/// Cursor over one expression's tokens.
struct Cursor<'t> {
    tokens: &'t [Token],
    at: usize,
    line: usize,
    nesting: usize,
}

impl Cursor<'_> {
    fn peek(&self) -> Option<&Token> {
        self.tokens.get(self.at)
    }

    fn next(&mut self) -> Option<Token> {
        let token = self.tokens.get(self.at).cloned();
        self.at += 1;
        token
    }

    fn eat(&mut self, symbol: &str) -> bool {
        let found = matches!(self.peek(), Some(Token::Symbol(s)) if *s == symbol);
        self.at += usize::from(found);
        found
    }

    fn word(&mut self, word: &str) -> bool {
        let found = matches!(self.peek(), Some(Token::Name(n)) if n == word);
        self.at += usize::from(found);
        found
    }

    fn expect(&mut self, symbol: &str) -> Result<(), ScriptError> {
        if self.eat(symbol) {
            Ok(())
        } else {
            Err(err(self.line, format!("expected '{symbol}'")))
        }
    }

    fn deeper(&mut self) -> Result<(), ScriptError> {
        self.nesting += 1;
        if self.nesting > MAX_NESTING {
            return Err(err(self.line, "expression nested too deep"));
        }
        Ok(())
    }
}

impl Compiler<'_> {
    fn emit(&mut self, line: usize, op: Op) -> usize {
        self.code.push((line, op));
        self.code.len() - 1
    }

    /// Checks the value just compiled, now if possible and again when run.
    fn check(&mut self, line: usize, want: Option<Type>, what: &str) -> Result<(), ScriptError> {
        let Some(want) = want else {
            return Ok(());
        };
        if let Some(found) = types::infer(&self.code, &self.types, self.returns) {
            let compatible = found == want
                || (found == Type::List
                    && matches!(want, Type::ListNumber | Type::ListText | Type::ListBool))
                || (found == Type::Map && want == Type::Vec3);
            if !compatible {
                return Err(want.mismatch(found, what, line));
            }
        }
        self.emit(line, Op::Check(want, what.to_string()));
        Ok(())
    }

    /// Points the jump at `at` to the next instruction.
    fn patch(&mut self, at: usize) {
        let here = self.code.len();
        match &mut self.code[at].1 {
            Op::Jump(to)
            | Op::JumpUnless(to)
            | Op::RepeatNext(to)
            | Op::ForNext(_, to)
            | Op::ShortCircuit { to, .. } => *to = here,
            _ => unreachable!("not a jump"),
        }
    }

    /// Compiles `text`, which must be exactly one expression.
    fn expression(&mut self, text: &str, line: usize) -> Result<(), ScriptError> {
        let tokens = lex(text, line)?;
        if tokens.is_empty() {
            return Err(err(line, "something is missing here"));
        }
        let mut cursor = Cursor {
            tokens: &tokens,
            at: 0,
            line,
            nesting: 0,
        };
        self.or(&mut cursor)?;
        if cursor.at < tokens.len() {
            return Err(err(line, format!("could not read '{}'", text.trim())));
        }
        Ok(())
    }

    fn or(&mut self, c: &mut Cursor) -> Result<(), ScriptError> {
        self.and(c)?;
        while c.word("or") {
            self.short_circuit(c, true, Self::and)?;
        }
        Ok(())
    }

    fn and(&mut self, c: &mut Cursor) -> Result<(), ScriptError> {
        self.not(c)?;
        while c.word("and") {
            self.short_circuit(c, false, Self::not)?;
        }
        Ok(())
    }

    fn short_circuit(
        &mut self,
        c: &mut Cursor,
        when: bool,
        right: fn(&mut Self, &mut Cursor) -> Result<(), ScriptError>,
    ) -> Result<(), ScriptError> {
        let jump = self.emit(c.line, Op::ShortCircuit { when, to: 0 });
        right(self, c)?;
        self.patch(jump);
        self.emit(c.line, Op::ToBool);
        Ok(())
    }

    fn not(&mut self, c: &mut Cursor) -> Result<(), ScriptError> {
        if c.word("not") {
            c.deeper()?;
            self.not(c)?;
            c.nesting -= 1;
            self.emit(c.line, Op::Not);
            return Ok(());
        }
        self.comparison(c)
    }

    fn comparison(&mut self, c: &mut Cursor) -> Result<(), ScriptError> {
        use Binary::*;
        self.sum(c)?;
        for (symbol, op) in [
            ("==", Eq),
            ("!=", Ne),
            ("<=", Le),
            (">=", Ge),
            ("<", Lt),
            (">", Gt),
        ] {
            if c.eat(symbol) {
                self.sum(c)?;
                self.emit(c.line, Op::Binary(op));
                return Ok(());
            }
        }
        // `item in list`, `item not in list`.
        let negated = c.word("not");
        if c.word("in") {
            self.sum(c)?;
            self.emit(c.line, Op::Binary(In));
            if negated {
                self.emit(c.line, Op::Not);
            }
        } else if negated {
            return Err(err(c.line, "expected 'in' after 'not'"));
        }
        Ok(())
    }

    fn sum(&mut self, c: &mut Cursor) -> Result<(), ScriptError> {
        self.product(c)?;
        loop {
            let op = if c.eat("+") {
                Binary::Add
            } else if c.eat("-") {
                Binary::Sub
            } else {
                return Ok(());
            };
            self.product(c)?;
            self.emit(c.line, Op::Binary(op));
        }
    }

    fn product(&mut self, c: &mut Cursor) -> Result<(), ScriptError> {
        self.unary(c)?;
        loop {
            let op = if c.eat("*") {
                Binary::Mul
            } else if c.eat("/") {
                Binary::Div
            } else if c.eat("%") {
                Binary::Rem
            } else {
                return Ok(());
            };
            self.unary(c)?;
            self.emit(c.line, Op::Binary(op));
        }
    }

    fn unary(&mut self, c: &mut Cursor) -> Result<(), ScriptError> {
        if c.eat("-") {
            c.deeper()?;
            self.unary(c)?;
            c.nesting -= 1;
            self.emit(c.line, Op::Neg);
            return Ok(());
        }
        self.primary(c)?;
        loop {
            if c.eat("[") {
                self.nested(c)?;
                c.expect("]")?;
            } else if c.eat(".") {
                // `stats.hp` is `stats["hp"]`.
                let Some(Token::Name(key)) = c.next() else {
                    return Err(err(c.line, "expected a name after '.'"));
                };
                self.emit(c.line, Op::Push(Value::Text(key)));
            } else {
                break;
            }
            self.emit(c.line, Op::Index);
        }
        Ok(())
    }

    fn nested(&mut self, c: &mut Cursor) -> Result<(), ScriptError> {
        c.deeper()?;
        self.or(c)?;
        c.nesting -= 1;
        Ok(())
    }

    /// Comma separated expressions up to `close`; returns how many.
    fn items(&mut self, c: &mut Cursor, close: &str) -> Result<usize, ScriptError> {
        let mut count = 0;
        while !c.eat(close) {
            if count > 0 {
                c.expect(",")?;
            }
            self.nested(c)?;
            count += 1;
        }
        Ok(count)
    }

    fn primary(&mut self, c: &mut Cursor) -> Result<(), ScriptError> {
        let line = c.line;
        match c.next() {
            Some(Token::Number(n)) => {
                self.emit(line, Op::Push(Value::Number(n)));
            }
            Some(Token::Text(t)) => {
                self.emit(line, Op::Push(Value::Text(t)));
            }
            Some(Token::Symbol("(")) => {
                self.nested(c)?;
                c.expect(")")?;
            }
            Some(Token::Symbol("[")) => {
                let count = self.items(c, "]")?;
                self.emit(line, Op::List(count));
            }
            Some(Token::Symbol("{")) => {
                let mut count = 0;
                while !c.eat("}") {
                    if count > 0 {
                        c.expect(",")?;
                    }
                    self.nested(c)?;
                    c.expect(":")?;
                    self.nested(c)?;
                    count += 1;
                }
                self.emit(line, Op::Map(count));
            }
            Some(Token::Name(name)) if name == "true" || name == "false" => {
                self.emit(line, Op::Push(Value::Bool(name == "true")));
            }
            Some(Token::Name(name)) if !RESERVED.contains(&name.as_str()) => {
                if c.eat("(") {
                    let count = self.items(c, ")")?;
                    self.call(&name, count, line)?;
                } else {
                    self.emit(line, Op::Load(name));
                }
            }
            _ => return Err(err(line, "expected a number, text or name")),
        }
        Ok(())
    }

    fn call(&mut self, name: &str, count: usize, line: usize) -> Result<(), ScriptError> {
        let wrong = |wanted: usize| err(line, format!("'{name}' needs {wanted} value(s)"));
        if let Some(&(id, params)) = self.signatures.get(name) {
            if count != params {
                return Err(wrong(params));
            }
            self.emit(line, Op::Call(id));
        } else if let Some((builtin, min, max)) = builtin(name) {
            if count < min || count > max {
                return Err(wrong(min));
            }
            self.emit(line, Op::Builtin(builtin, count));
        } else if let Some((function, min, max)) = stdlib::lookup(name) {
            if count < min || count > max {
                return Err(wrong(min));
            }
            self.emit(line, Op::Lib(function, count));
        } else {
            let hint = match suggest(name) {
                Some(close) => format!(", did you mean '{close}'?"),
                None => String::new(),
            };
            return Err(err(line, format!("unknown function '{name}'{hint}")));
        }
        Ok(())
    }

    fn block(&mut self, lines: &[SourceLine], depth: usize) -> Result<(), ScriptError> {
        if depth > MAX_DEPTH {
            let line = lines.first().map_or(1, |l| l.0);
            return Err(err(line, "blocks nested too deep"));
        }
        let mut i = 0;
        while i < lines.len() {
            let (line, indent, text) = &lines[i];
            let (line, indent) = (*line, *indent);
            let lower = text.to_ascii_lowercase();
            let word = lower
                .split(|c: char| !(c.is_alphanumeric() || c == '_'))
                .next()
                .unwrap_or("");
            let opens =
                matches!(word, "if" | "while" | "for" | "repeat" | "match") && text.ends_with(':');
            if !opens {
                if matches!(word, "if" | "while" | "for" | "repeat" | "match") {
                    return Err(err(
                        line,
                        format!("missing ':' at the end of the '{word}' line"),
                    ));
                }
                if matches!(word, "else" | "elif") {
                    return Err(err(line, "'else' without a matching 'if'"));
                }
                if word == "case" && text.ends_with(':') {
                    return Err(err(line, "'case' without a matching 'match'"));
                }
                self.statement(line, text)?;
                i += 1;
                continue;
            }
            let end = body_end(lines, i);
            let body = &lines[i + 1..end];
            if body.is_empty() {
                return Err(err(line, format!("'{word}' needs an indented body")));
            }
            let head = text[word.len()..text.len() - 1].trim();
            i = end;
            match word {
                "match" => self.cases(line, head, body, depth)?,
                "if" => i = self.branches(lines, end, indent, line, head, body, depth)?,
                "while" => {
                    let top = self.code.len();
                    self.expression(head, line)?;
                    self.check(line, Some(Type::Bool), "while condition")?;
                    let exit = self.emit(line, Op::JumpUnless(0));
                    let ended = self.loop_body(body, depth)?;
                    self.emit(line, Op::Jump(top));
                    self.patch(exit);
                    self.finish_loop(ended, top);
                }
                "for" => {
                    let (name, list) = head
                        .split_once(" in ")
                        .ok_or_else(|| err(line, "expected 'for <name> in <list>:'"))?;
                    let name = variable(name, line)?;
                    self.unlocked(&name, line)?;
                    self.expression(list, line)?;
                    self.emit(line, Op::Push(Value::Number(0.0)));
                    let top = self.emit(line, Op::ForNext(name.clone(), 0));
                    if let Some(want) = self.types.get(&name).copied() {
                        self.emit(line, Op::Load(name.clone()));
                        self.emit(line, Op::Check(want, name));
                        self.emit(line, Op::Pop(1));
                    }
                    let ended = self.loop_body(body, depth)?;
                    self.emit(line, Op::Jump(top));
                    self.patch(top);
                    self.finish_loop(ended, top);
                    self.emit(line, Op::Pop(2));
                }
                _ if head.eq_ignore_ascii_case("forever") => {
                    let top = self.code.len();
                    let ended = self.loop_body(body, depth)?;
                    let pass = self.emit(line, Op::Yield);
                    self.emit(line, Op::Jump(top));
                    self.finish_loop(ended, pass);
                }
                _ => {
                    if let Ok(n) = head.parse::<f64>() {
                        if !(0.0..=10_000.0).contains(&n) || n.fract() != 0.0 {
                            return Err(err(
                                line,
                                "repeat count must be a whole number 0 to 10000",
                            ));
                        }
                    }
                    self.expression(head, line)?;
                    // Rejects text and negative counts when the script runs.
                    self.emit(line, Op::Builtin(Builtin::Range, 1));
                    self.emit(line, Op::Builtin(Builtin::Len, 1));
                    let top = self.emit(line, Op::RepeatNext(0));
                    let ended = self.loop_body(body, depth)?;
                    self.emit(line, Op::Jump(top));
                    self.patch(top);
                    self.finish_loop(ended, top);
                    self.emit(line, Op::Pop(1));
                }
            }
        }
        Ok(())
    }

    /// `match value:` with `case a, b:` branches and an optional `else:`.
    /// The value stays on the stack until a branch is chosen.
    fn cases(
        &mut self,
        line: usize,
        head: &str,
        body: &[SourceLine],
        depth: usize,
    ) -> Result<(), ScriptError> {
        self.expression(head, line)?;
        let indent = body[0].1;
        let mut exits = Vec::new();
        let mut otherwise = None;
        let mut i = 0;
        while i < body.len() {
            let (at, level, text) = &body[i];
            let (at, end) = (*at, body_end(body, i));
            let inner = &body[i + 1..end];
            let lower = text.to_ascii_lowercase();
            let is_else = lower == "else:";
            let is_case = lower.starts_with("case ") && lower.ends_with(':');
            if *level != indent || !(is_else || is_case) {
                return Err(err(at, "'match' only holds 'case' and 'else:' lines"));
            }
            if otherwise.is_some() {
                return Err(err(at, "'else:' must be the last branch"));
            }
            if inner.is_empty() {
                return Err(err(at, "this branch needs an indented body"));
            }
            i = end;
            if is_else {
                otherwise = Some(inner);
                continue;
            }
            let count = self.values(text[5..text.len() - 1].trim(), at)?;
            self.emit(at, Op::Case(count));
            let skip = self.emit(at, Op::JumpUnless(0));
            self.emit(at, Op::Pop(1));
            self.block(inner, depth + 1)?;
            exits.push(self.emit(at, Op::Jump(0)));
            self.patch(skip);
        }
        self.emit(line, Op::Pop(1));
        if let Some(inner) = otherwise {
            self.block(inner, depth + 1)?;
        }
        for at in exits {
            self.patch(at);
        }
        Ok(())
    }

    /// Compiles a comma separated list of expressions; returns how many.
    fn values(&mut self, text: &str, line: usize) -> Result<usize, ScriptError> {
        let tokens = lex(text, line)?;
        let mut cursor = Cursor {
            tokens: &tokens,
            at: 0,
            line,
            nesting: 0,
        };
        let mut count = 0;
        loop {
            self.or(&mut cursor)?;
            count += 1;
            if !cursor.eat(",") {
                break;
            }
        }
        if cursor.at < tokens.len() {
            return Err(err(line, format!("could not read '{text}'")));
        }
        Ok(count)
    }

    fn loop_body(&mut self, body: &[SourceLine], depth: usize) -> Result<Loop, ScriptError> {
        self.loops.push(Loop {
            breaks: Vec::new(),
            continues: Vec::new(),
        });
        self.block(body, depth + 1)?;
        Ok(self.loops.pop().expect("loop"))
    }

    /// `break` lands here; `continue` lands on `next`.
    fn finish_loop(&mut self, ended: Loop, next: usize) {
        for at in ended.breaks {
            self.patch(at);
        }
        for at in ended.continues {
            self.code[at].1 = Op::Jump(next);
        }
    }

    /// An `if` with its `elif` / `else if` / `else` branches. Returns the
    /// first line after the chain.
    #[allow(clippy::too_many_arguments)]
    fn branches<'a>(
        &mut self,
        lines: &'a [SourceLine],
        mut next: usize,
        indent: usize,
        mut line: usize,
        mut head: &'a str,
        mut body: &'a [SourceLine],
        depth: usize,
    ) -> Result<usize, ScriptError> {
        let mut exits = Vec::new();
        loop {
            self.expression(head, line)?;
            self.check(line, Some(Type::Bool), "if condition")?;
            let skip = self.emit(line, Op::JumpUnless(0));
            self.block(body, depth + 1)?;
            let branch = lines.get(next).filter(|l| l.1 == indent).and_then(|l| {
                let lower = l.2.to_ascii_lowercase();
                let start = ["else if ", "elif "]
                    .iter()
                    .find(|p| lower.starts_with(**p))
                    .map(|p| p.len());
                if start.is_some() && lower.ends_with(':') {
                    Some((l, start))
                } else {
                    (lower == "else:").then_some((l, None))
                }
            });
            let Some((found, start)) = branch else {
                self.patch(skip);
                break;
            };
            exits.push(self.emit(line, Op::Jump(0)));
            self.patch(skip);
            line = found.0;
            let end = body_end(lines, next);
            body = &lines[next + 1..end];
            next = end;
            if body.is_empty() {
                return Err(err(line, "'else' needs an indented body"));
            }
            match start {
                Some(start) => head = found.2[start..found.2.len() - 1].trim(),
                None => {
                    self.block(body, depth + 1)?;
                    break;
                }
            }
        }
        for at in exits {
            self.patch(at);
        }
        Ok(next)
    }

    /// One line that does not open a block.
    fn statement(&mut self, line: usize, text: &str) -> Result<(), ScriptError> {
        let lower = text.to_ascii_lowercase();
        let (first, rest) = head_word(text, line)?;
        let (second, tail) = head_word(rest, line)?;
        let verb = second.to_ascii_lowercase();
        match lower.split_whitespace().next().unwrap_or("") {
            "say" => return self.say(line, text[3..].trim()),
            "breakpoint" | "bp" | "@bp"
                if lower == "breakpoint" || lower == "bp" || lower == "@bp" =>
            {
                self.emit(line, Op::Breakpoint);
                return Ok(());
            }
            "wait" => {
                let rest = lower[4..].trim_start();
                if rest.starts_with("until ") {
                    // Checks the condition once per pass until it is true.
                    let top = self.code.len();
                    self.expression(&text[text.len() - rest.len() + 6..], line)?;
                    self.emit(line, Op::Not);
                    let done = self.emit(line, Op::JumpUnless(0));
                    self.emit(line, Op::Yield);
                    self.emit(line, Op::Jump(top));
                    self.patch(done);
                } else {
                    self.expression(&text[4..], line)?;
                    self.emit(line, Op::Wait);
                }
                return Ok(());
            }
            "break" | "continue" if lower == "break" || lower == "continue" => {
                let at = self.emit(line, Op::Jump(0));
                let Some(current) = self.loops.last_mut() else {
                    return Err(err(line, format!("'{lower}' only works inside a loop")));
                };
                if lower == "break" {
                    current.breaks.push(at);
                } else {
                    current.continues.push(at);
                }
                return Ok(());
            }
            "return" => {
                if !self.in_function {
                    return Err(err(line, "'return' only works inside a function"));
                }
                if lower == "return" {
                    self.emit(line, Op::Push(Value::Bool(false)));
                } else {
                    self.expression(&text[6..], line)?;
                }
                self.check(line, self.result, "return value")?;
                self.emit(line, Op::Return);
                return Ok(());
            }
            "let" | "lock" => {
                let locked = lower.starts_with("lock");
                let (name, value) = text[if locked { 4 } else { 3 }..]
                    .split_once('=')
                    .ok_or_else(|| err(line, "expected 'let <name> = <value>'"))?;
                let (name, _) = types::annotated(name, line)?;
                let name = variable(name, line)?;
                // Inside a function this makes a separate local.
                if !self.in_function && !locked {
                    self.unlocked(&name, line)?;
                }
                self.expression(value, line)?;
                let want = self.types.get(&name).copied();
                self.check(line, want, &name)?;
                self.emit(line, Op::Declare(name.clone()));
                if locked {
                    self.locks.insert(name);
                }
                return Ok(());
            }
            _ => {}
        }
        // A function with no parameters may be called by its name alone.
        if let Some(&(id, 0)) = self.signatures.get(&lower) {
            self.emit(line, Op::Call(id));
            self.emit(line, Op::Pop(1));
            return Ok(());
        }
        if lower == "stop" {
            self.emit(line, Op::Stop);
            return Ok(());
        }
        let call_tokens = lex(text, line).unwrap_or_default();
        if matches!(
            call_tokens.as_slice(),
            [Token::Name(_), Token::Symbol("("), ..]
        ) {
            self.expression(text, line)?;
            self.emit(line, Op::Pop(1));
            return Ok(());
        }
        if is_verb(&verb) {
            return self.object_command(line, first, &verb, tail);
        }
        if self.assignment(line, text)? {
            return Ok(());
        }
        // `Cube 2 move up 1`: a name with spaces, without quotes.
        if let Some((object, verb, tail)) = spaced_command(text) {
            return self.object_command(line, object, &verb, tail);
        }
        let tokens = lex(text, line).unwrap_or_default();
        if matches!(tokens.as_slice(), [Token::Name(_), Token::Symbol("("), ..]) {
            self.expression(text, line)?;
            self.emit(line, Op::Pop(1));
            return Ok(());
        }
        if verb.is_empty() {
            return Err(err(line, "expected '<object> move <direction> <amount>'"));
        }
        let hint = match suggest(&verb) {
            Some(close) => format!("did you mean '{close}'?"),
            None if verb == "fly" => "did you mean 'move'?".to_string(),
            None => "use move, spin, jump, push, glide, wait, or say".to_string(),
        };
        Err(err(line, format!("unknown command '{verb}', {hint}")))
    }

    /// `name = value`, `name += value`, `name[i] = value`. False when the
    /// line is not an assignment.
    fn assignment(&mut self, line: usize, text: &str) -> Result<bool, ScriptError> {
        // The first `=` outside quotes that is not part of a comparison.
        let mut quoted = false;
        let bytes = text.as_bytes();
        let found = (0..bytes.len()).find(|&i| {
            if bytes[i] == b'"' && (i == 0 || bytes[i - 1] != b'\\') {
                quoted = !quoted;
            }
            !quoted
                && bytes[i] == b'='
                && bytes.get(i + 1) != Some(&b'=')
                && !matches!(
                    i.checked_sub(1).map(|p| bytes[p]),
                    Some(b'=' | b'!' | b'<' | b'>')
                )
        });
        let Some(at) = found else {
            return Ok(false);
        };
        let (mut target, value) = (&text[..at], &text[at + 1..]);
        let compound = [
            ('+', Binary::Add),
            ('-', Binary::Sub),
            ('*', Binary::Mul),
            ('/', Binary::Div),
            ('%', Binary::Rem),
        ]
        .into_iter()
        .find(|(symbol, _)| target.ends_with(*symbol));
        if compound.is_some() {
            target = &target[..target.len() - 1];
        }
        let target = target.trim();
        // `name[key]`, `name.key` and deeper change one item of a list or map.
        if let Some(split) = target.find(['[', '.']) {
            let name = variable(&target[..split], line)?;
            self.unlocked(&name, line)?;
            let depth = self.path(&target[split..], line)?;
            self.expression(value, line)?;
            self.emit(
                line,
                Op::StoreIndex(name, depth, compound.map(|(_, op)| op)),
            );
            return Ok(true);
        }
        let name = variable(target, line)?;
        self.unlocked(&name, line)?;
        if compound.is_some() {
            self.emit(line, Op::Load(name.clone()));
        }
        self.expression(value, line)?;
        if let Some((_, op)) = compound {
            self.emit(line, Op::Binary(op));
        }
        let want = self.types.get(&name).copied();
        self.check(line, want, &name)?;
        self.emit(line, Op::Store(name));
        Ok(true)
    }

    fn unlocked(&self, name: &str, line: usize) -> Result<(), ScriptError> {
        if self.locks.contains(name) {
            return Err(err(line, format!("'{name}' is locked and cannot change")));
        }
        Ok(())
    }

    /// Compiles `[a].b[c]...` and returns how many indexes it pushed.
    fn path(&mut self, text: &str, line: usize) -> Result<usize, ScriptError> {
        let tokens = lex(text, line)?;
        let mut cursor = Cursor {
            tokens: &tokens,
            at: 0,
            line,
            nesting: 0,
        };
        let mut depth = 0;
        while cursor.at < tokens.len() {
            if cursor.eat("[") {
                self.nested(&mut cursor)?;
                cursor.expect("]")?;
            } else if cursor.eat(".") {
                let Some(Token::Name(key)) = cursor.next() else {
                    return Err(err(line, "expected a name after '.'"));
                };
                self.emit(line, Op::Push(Value::Text(key)));
            } else {
                return Err(err(line, format!("could not read '{text}'")));
            }
            depth += 1;
        }
        Ok(depth)
    }

    fn object_command(
        &mut self,
        line: usize,
        object: &str,
        verb: &str,
        tail: &str,
    ) -> Result<(), ScriptError> {
        let more = || err(line, format!("'{verb}' needs more words"));
        let object = object.to_string();
        if verb == "jump" {
            if tail.is_empty() {
                return Err(more());
            }
            self.expression(tail, line)?;
            self.emit(line, Op::JumpObject(object));
            return Ok(());
        }
        let (way, amount) = tail.split_once(char::is_whitespace).ok_or_else(more)?;
        let way = way.to_ascii_lowercase();
        if verb == "glide" {
            let (distance, seconds) = amount.rsplit_once(" over ").ok_or_else(|| {
                err(
                    line,
                    "expected '<object> glide <direction> <amount> over <seconds>'",
                )
            })?;
            let direction = Direction::parse(&way, line)?;
            let (seconds, ease) = match seconds.rsplit_once(" ease ") {
                Some((seconds, name)) => (
                    seconds,
                    match name.trim().to_ascii_lowercase().as_str() {
                        "linear" => crate::vm::Ease::Linear,
                        "in" => crate::vm::Ease::In,
                        "out" => crate::vm::Ease::Out,
                        "inout" => crate::vm::Ease::InOut,
                        other => {
                            return Err(err(
                                line,
                                format!("unknown ease '{other}', use linear, in, out, or inout"),
                            ))
                        }
                    },
                ),
                None => (seconds, crate::vm::Ease::Linear),
            };
            self.expression(distance, line)?;
            self.expression(seconds, line)?;
            self.emit(line, Op::Glide(object, direction, ease));
            return Ok(());
        }
        let op = match verb {
            "move" => Op::Move(object, Direction::parse(&way, line)?),
            "push" => Op::PushObject(object, Direction::parse(&way, line)?),
            _ => Op::Spin(
                object,
                match way.as_str() {
                    "x" => Axis::X,
                    "y" => Axis::Y,
                    "z" => Axis::Z,
                    other => return Err(err(line, format!("unknown axis '{other}'"))),
                },
            ),
        };
        self.expression(amount, line)?;
        self.emit(line, op);
        Ok(())
    }

    /// `say` prints plain words, filling in `{expressions}`. A line that
    /// starts with a quote may also be an expression: `say "hi " + name`.
    fn say(&mut self, line: usize, text: &str) -> Result<(), ScriptError> {
        if text.is_empty() {
            return Err(err(line, "say needs text"));
        }
        let single = text.len() >= 2 && text.ends_with('"') && text.matches('"').count() == 2;
        if text.starts_with('"') && !single {
            let start = self.code.len();
            if self.expression(text, line).is_ok() {
                self.emit(line, Op::Say(1));
                return Ok(());
            }
            self.code.truncate(start);
        }
        // Old plain form: quotes dropped, runs of spaces joined. A quoted
        // line with quotes inside, like "{y("cube")}", drops the outer two.
        let quoted = text.len() >= 2 && text.starts_with('"') && text.ends_with('"');
        let plain = if single || quoted {
            text[1..text.len() - 1]
                .replace("\\\"", "\"")
                .replace("\\\\", "\\")
        } else {
            text.split_whitespace().collect::<Vec<_>>().join(" ")
        };
        let mut parts = 0;
        let mut literal = String::new();
        let mut rest = plain.as_str();
        while let Some(open) = rest.find('{') {
            literal.push_str(&rest[..open]);
            rest = &rest[open..];
            let Some(close) = closing_brace(rest) else {
                break;
            };
            let inner = &rest[1..close];
            let start = self.code.len();
            if !literal.is_empty() {
                self.emit(line, Op::Push(Value::Text(literal.clone())));
            }
            match self.expression(inner, line) {
                Ok(()) => {
                    parts += 1 + usize::from(!literal.is_empty());
                    literal.clear();
                }
                // Not code: keep the braces as they are.
                Err(_) => {
                    self.code.truncate(start);
                    literal.push_str(&rest[..=close]);
                }
            }
            rest = &rest[close + 1..];
        }
        literal.push_str(rest);
        if !literal.is_empty() || parts == 0 {
            self.emit(line, Op::Push(Value::Text(literal)));
            parts += 1;
        }
        self.emit(line, Op::Say(parts));
        Ok(())
    }
}

/// Where the `{` that starts `text` closes, skipping quoted text.
fn closing_brace(text: &str) -> Option<usize> {
    let (mut depth, mut quoted) = (0usize, false);
    for (at, c) in text.char_indices() {
        match c {
            '"' => quoted = !quoted,
            '{' if !quoted => depth += 1,
            '}' if !quoted => {
                depth -= 1;
                if depth == 0 {
                    return Some(at);
                }
            }
            _ => {}
        }
    }
    None
}

fn is_verb(word: &str) -> bool {
    matches!(word, "move" | "spin" | "jump" | "push" | "glide")
}

/// Splits an object command whose unquoted name has several words.
fn spaced_command(text: &str) -> Option<(&str, String, &str)> {
    if text.starts_with('"') {
        return None;
    }
    let mut from = 0;
    for word in text.split_whitespace() {
        let at = from + text[from..].find(word)?;
        from = at + word.len();
        let verb = word.to_ascii_lowercase();
        if at == 0 || !is_verb(&verb) {
            continue;
        }
        let tail = text[from..].trim_start();
        let next = tail.split_whitespace().next()?.to_ascii_lowercase();
        let fits = match verb.as_str() {
            "jump" => !is_verb(&next),
            "spin" => matches!(next.as_str(), "x" | "y" | "z"),
            _ => Direction::parse(&next, 0).is_ok(),
        };
        if fits {
            return Some((text[..at].trim_end(), verb, tail));
        }
    }
    None
}

/// The first word, or quoted name, and what follows it.
fn head_word(text: &str, line: usize) -> Result<(&str, &str), ScriptError> {
    if let Some(quoted) = text.strip_prefix('"') {
        let end = quoted
            .find('"')
            .ok_or_else(|| err(line, "missing closing quote"))?;
        return Ok((&quoted[..end], quoted[end + 1..].trim_start()));
    }
    let end = text.find(char::is_whitespace).unwrap_or(text.len());
    Ok((&text[..end], text[end..].trim_start()))
}

fn variable(name: &str, line: usize) -> Result<String, ScriptError> {
    let name = name.trim().to_ascii_lowercase();
    let valid = name.starts_with(|c: char| c.is_alphabetic() || c == '_')
        && name.chars().all(|c| c.is_alphanumeric() || c == '_')
        && !RESERVED.contains(&name.as_str());
    if valid {
        Ok(name)
    } else {
        Err(err(
            line,
            format!("'{name}' can't be used as a variable name"),
        ))
    }
}

/// End of the indented body under `lines[head]`.
fn body_end(lines: &[SourceLine], head: usize) -> usize {
    let indent = lines[head].1;
    (head + 1..lines.len())
        .find(|&j| lines[j].1 <= indent)
        .unwrap_or(lines.len())
}

/// `function name:` or `function name(a, b):`
fn signature(text: &str, line: usize) -> Result<(String, Vec<String>), ScriptError> {
    let inner = text[9..text.len() - 1].trim();
    let Some((name, params)) = inner.split_once('(') else {
        return Ok((inner.to_ascii_lowercase(), Vec::new()));
    };
    let params = params
        .trim_end()
        .strip_suffix(')')
        .ok_or_else(|| err(line, "expected ')'"))?;
    let params = if params.trim().is_empty() {
        Vec::new()
    } else {
        params
            .split(',')
            .map(|p| variable(p, line))
            .collect::<Result<_, _>>()?
    };
    Ok((name.trim().to_ascii_lowercase(), params))
}

fn event(text: &str, lower: &str) -> Option<Event> {
    if !lower.ends_with(':') {
        return None;
    }
    let name = |from: usize| {
        text[from..text.len() - 1]
            .trim()
            .trim_matches('"')
            .to_string()
    };
    if lower == "on start:" || lower.starts_with("every ") || lower.starts_with("after ") {
        Some(Event::Play)
    } else if lower.starts_with("on tap ") {
        Some(Event::Tap(name(7)))
    } else if lower.starts_with("on collide ") {
        Some(Event::Collide(name(11)))
    } else if lower.starts_with("on key ") {
        Some(Event::Key(name(7).to_ascii_lowercase()))
    } else if lower.starts_with("on button ") {
        Some(Event::Button(name(10).to_ascii_lowercase()))
    } else if lower.starts_with("on message ") {
        Some(Event::Message(name(11).to_ascii_lowercase()))
    } else {
        None
    }
}

/// The variable a `let` or `lock` line (`keyword`) declares.
fn declared_name(text: &str, keyword: &str) -> Option<String> {
    let lower = text.to_ascii_lowercase();
    let (left, _) = lower.split_once('=')?;
    let mut words = left.splitn(2, char::is_whitespace);
    if words.next()? != keyword {
        return None;
    }
    let name = words.next()?.split(':').next()?.trim();
    Some(name.to_string())
}

struct Source {
    name: String,
    params: Vec<String>,
    header: types::Header,
    lines: Vec<SourceLine>,
}

pub fn parse(source: &str) -> Result<Program, ScriptError> {
    let source = expand_shorthand(source);
    let mut events: Vec<(Event, Vec<SourceLine>)> = Vec::new();
    let mut functions: Vec<Source> = Vec::new();
    let mut in_function = false;

    for (index, raw) in source.lines().enumerate() {
        let line = index + 1;
        let indent = indent_width(raw);
        let text = strip_comment(raw).trim().to_string();
        if text.is_empty() {
            continue;
        }
        let lower = text.to_ascii_lowercase();
        if indent == 0 {
            in_function = false;
        }
        if in_function {
            let function = functions.last_mut().expect("function");
            function.lines.push((line, indent, text));
            continue;
        }
        if lower.starts_with("function ") && lower.ends_with(':') {
            let header = types::header(&text, line)?;
            let (name, params) = signature(&header.plain, line)?;
            functions.push(Source {
                name,
                params,
                lines: Vec::new(),
                header,
            });
            in_function = true;
            continue;
        }
        if let Some(event) = event(&text, &lower) {
            let mut lines = Vec::new();
            if lower.starts_with("every ") {
                let secs = lower[6..lower.len() - 1].trim();
                lines.push((line, 0, "repeat forever:".to_string()));
                lines.push((line, 4, format!("wait {secs}")));
            }
            if lower.starts_with("after ") {
                let secs = lower[6..lower.len() - 1].trim();
                lines.push((line, 0, format!("wait {secs}")));
            }
            events.push((event, lines));
            continue;
        }
        let Some((_, lines)) = events.last_mut() else {
            return Err(err(line, "start with 'on start:'"));
        };
        lines.push((line, indent, text));
    }

    // A later definition of the same name wins.
    let signatures: Signatures = functions
        .iter()
        .enumerate()
        .map(|(id, f)| (f.name.clone(), (id, f.params.len())))
        .collect();
    let globals = types::globals(events.iter().map(|(_, lines)| lines.as_slice()))?;
    // A `lock` in any event block protects the shared variable everywhere.
    let mut locked = std::collections::HashMap::new();
    for (line, _, text) in events.iter().flat_map(|(_, lines)| lines) {
        if let Some(name) = declared_name(text, "lock") {
            if locked
                .insert(name.clone(), *line)
                .is_some_and(|old| old != *line)
            {
                return Err(err(*line, format!("'{name}' is already locked")));
            }
        }
    }
    let returns: Vec<_> = functions.iter().map(|f| f.header.result).collect();
    let compile = |lines: &[SourceLine], function: Option<&Source>| {
        let mut compiler = Compiler {
            signatures: &signatures,
            code: Vec::new(),
            loops: Vec::new(),
            in_function: function.is_some(),
            types: globals.clone(),
            returns: &returns,
            result: None,
            locks: Default::default(),
        };
        // Event blocks see every lock; a function's own names hide them.
        compiler.locks = locked
            .iter()
            .filter(|(name, _)| {
                function.is_none_or(|f| {
                    !f.params.contains(name)
                        && !f
                            .lines
                            .iter()
                            .any(|(_, _, text)| declared_name(text, "let").as_ref() == Some(*name))
                })
            })
            .map(|(name, _)| name.clone())
            .collect();
        if let Some(f) = function {
            types::locals(&mut compiler.types, &f.params, &f.header, &f.lines)?;
            compiler.result = f.header.result;
            for (name, want) in &f.header.params {
                compiler.emit(f.header.line, Op::Load(name.clone()));
                compiler.emit(f.header.line, Op::Check(*want, name.clone()));
                compiler.emit(f.header.line, Op::Pop(1));
            }
        }
        compiler.block(lines, 0)?;
        if let (Some(f), Some(want)) = (function, compiler.result) {
            // Reaching the end without a `return` is a type error.
            compiler.emit(f.header.line, Op::Push(Value::Bool(false)));
            compiler.emit(f.header.line, Op::Check(want, "return value".into()));
            compiler.emit(f.header.line, Op::Return);
        }
        Ok::<_, ScriptError>(Arc::new(compiler.code))
    };
    let mut blocks = Vec::new();
    for (event, lines) in events {
        blocks.push(Block {
            event,
            code: compile(&lines, None)?,
        });
    }
    let functions = functions
        .into_iter()
        .map(|f| {
            Ok(Function {
                code: compile(&f.lines, Some(&f))?,
                params: f.params,
            })
        })
        .collect::<Result<Vec<_>, ScriptError>>()?;
    if blocks.is_empty() {
        return Err(err(1, "start with 'on start:'"));
    }
    Ok(Program {
        blocks,
        functions: Arc::new(functions),
    })
}
