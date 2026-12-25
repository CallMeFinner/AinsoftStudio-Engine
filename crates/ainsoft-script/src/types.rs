//! Optional types: `let hp: number = 1`, `function f(a: text) -> bool:`.

use std::collections::HashMap;

use super::stdlib::Lib;
use super::{Binary, Builtin, Op};
use crate::value::Value;
use crate::{err, ScriptError};

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Type {
    Number,
    Text,
    Bool,
    List,
    Map,
    Vec3,
    ListNumber,
    ListText,
    ListBool,
}

impl Type {
    /// `any` means no check.
    fn parse(word: &str, line: usize) -> Result<Option<Self>, ScriptError> {
        Ok(Some(match word.trim().to_ascii_lowercase().as_str() {
            "number" => Self::Number,
            "text" => Self::Text,
            "bool" => Self::Bool,
            "list" => Self::List,
            "map" => Self::Map,
            "vec3" => Self::Vec3,
            "list<number>" => Self::ListNumber,
            "list<text>" => Self::ListText,
            "list<bool>" => Self::ListBool,
            "any" => return Ok(None),
            other => {
                return Err(err(
                    line,
                    format!("unknown type '{other}'. Use number/text/bool/list/map/any"),
                ))
            }
        }))
    }

    fn name(self) -> &'static str {
        match self {
            Self::Number => "number",
            Self::Text => "text",
            Self::Bool => "bool",
            Self::List => "list",
            Self::Map => "map",
            Self::Vec3 => "vec3",
            Self::ListNumber => "list<number>",
            Self::ListText => "list<text>",
            Self::ListBool => "list<bool>",
        }
    }

    fn of(value: &Value) -> Self {
        match value {
            Value::Number(_) => Self::Number,
            Value::Text(_) => Self::Text,
            Value::Bool(_) => Self::Bool,
            Value::List(_) => Self::List,
            Value::Map(_) => Self::Map,
        }
    }

    pub(crate) fn mismatch(self, found: Self, what: &str, line: usize) -> ScriptError {
        err(
            line,
            format!("'{what}' must be {}, got {}", self.name(), found.name()),
        )
    }

    pub(crate) fn check(self, value: &Value, what: &str, line: usize) -> Result<(), ScriptError> {
        if matches!(self, Self::ListNumber | Self::ListText | Self::ListBool) {
            let item = match self {
                Self::ListNumber => Self::Number,
                Self::ListText => Self::Text,
                _ => Self::Bool,
            };
            let ok = matches!(value, Value::List(items) if items.iter().all(|value| Self::of(value) == item));
            return if ok {
                Ok(())
            } else {
                Err(err(line, format!("'{what}' must be {}", self.name())))
            };
        }
        if self == Self::Vec3 {
            let ok = matches!(value, Value::Map(map) if ["x", "y", "z"].iter().all(|key| matches!(map.get(*key), Some(Value::Number(_)))));
            return if ok {
                Ok(())
            } else {
                Err(err(line, format!("'{what}' must be vec3")))
            };
        }
        let found = Self::of(value);
        if found == self {
            Ok(())
        } else {
            Err(self.mismatch(found, what, line))
        }
    }
}

/// The type the last instruction leaves behind, when it is certain.
pub(crate) fn infer(
    code: &[(usize, Op)],
    vars: &HashMap<String, Type>,
    returns: &[Option<Type>],
) -> Option<Type> {
    use Binary as B;
    use Builtin as F;
    let op = &code.last()?.1;
    Some(match op {
        Op::Push(value) => Type::of(value),
        Op::Load(name) => return vars.get(name).copied(),
        Op::Call(id) => return returns.get(*id).copied().flatten(),
        Op::Not | Op::ToBool => Type::Bool,
        Op::Neg => Type::Number,
        Op::Binary(B::Add) => {
            // Text on either side makes text; two numbers make a number.
            let operand = |back: usize| match code.get(code.len().checked_sub(back)?) {
                Some((_, Op::Push(value))) => Some(Type::of(value)),
                Some((_, Op::Load(name))) => vars.get(name).copied(),
                _ => None,
            };
            match (operand(3), operand(2)) {
                (Some(Type::Text), Some(_)) | (Some(_), Some(Type::Text)) => Type::Text,
                (Some(Type::Number), Some(Type::Number)) => Type::Number,
                _ => return None,
            }
        }
        Op::Binary(B::Sub | B::Mul | B::Div | B::Rem) => Type::Number,
        Op::Binary(B::Eq | B::Ne | B::Lt | B::Le | B::Gt | B::Ge | B::In) => Type::Bool,
        Op::List(_) => Type::List,
        Op::Map(_) => Type::Map,
        Op::Builtin(function, _) => match function {
            F::Abs | F::Floor | F::Ceil | F::Round | F::Sqrt | F::Sin | F::Cos => Type::Number,
            F::Min | F::Max | F::Random | F::Len | F::Num => Type::Number,
            F::X | F::Y | F::Z | F::Distance => Type::Number,
            F::Str => Type::Text,
            F::Range | F::Append | F::Keys => Type::List,
            F::Has => Type::Bool,
            F::Burst | F::UiText | F::UiButton | F::UiBar | F::UiHide | F::Sound | F::Beep => {
                Type::Bool
            }
            F::Remove | F::Send => return None,
        },
        Op::Lib(function, _) => match function {
            Lib::Clamp | Lib::Lerp | Lib::Sign | Lib::Pow | Lib::Tan => Type::Number,
            Lib::Atan2 | Lib::RandInt | Lib::Sum | Lib::IndexOf | Lib::Time => Type::Number,
            Lib::Upper | Lib::Lower | Lib::Trim | Lib::Join => Type::Text,
            Lib::Replace | Lib::Type | Lib::Debug => Type::Text,
            Lib::Split | Lib::Shuffle | Lib::Sort | Lib::Insert => Type::List,
            Lib::Chance | Lib::StartsWith | Lib::EndsWith => Type::Bool,
            Lib::Exists
            | Lib::Grounded
            | Lib::Save
            | Lib::HasSave
            | Lib::DeleteSave
            | Lib::MoveTo
            | Lib::MoveToward
            | Lib::SetVelocity => Type::Bool,
            Lib::Count | Lib::Average | Lib::Wrap | Lib::Remap => Type::Number,
            Lib::Smooth | Lib::Speed => Type::Number,
            Lib::Values => Type::List,
            Lib::Vec3 => Type::Vec3,
            Lib::Raycast => Type::Text,
            Lib::FindAll => Type::List,
            Lib::Nearest => Type::Text,
            Lib::Pick | Lib::Slice | Lib::Reverse | Lib::Load => return None,
        },
        _ => return None,
    })
}

/// Splits `name: type` into the name and its type.
pub(crate) fn annotated(text: &str, line: usize) -> Result<(&str, Option<Type>), ScriptError> {
    match text.split_once(':') {
        Some((name, kind)) => Ok((name.trim(), Type::parse(kind, line)?)),
        None => Ok((text.trim(), None)),
    }
}

/// The name and type of a `let` line, if `text` is one.
fn declared(text: &str, line: usize) -> Result<Option<(String, Option<Type>)>, ScriptError> {
    let lower = text.to_ascii_lowercase();
    if lower.split_whitespace().next() != Some("let") {
        return Ok(None);
    }
    let Some((left, _)) = lower[3..].split_once('=') else {
        return Ok(None);
    };
    let (name, kind) = annotated(left, line)?;
    Ok(Some((name.to_string(), kind)))
}

/// Types of shared variables, from every `let` in the event blocks.
pub(crate) fn globals<'a>(
    blocks: impl Iterator<Item = &'a [(usize, usize, String)]>,
) -> Result<HashMap<String, Type>, ScriptError> {
    let mut vars = HashMap::new();
    for (line, _, text) in blocks.flatten() {
        if let Some((name, Some(kind))) = declared(text, *line)? {
            if let Some(old) = vars.insert(name.clone(), kind) {
                if old != kind {
                    return Err(old.mismatch(kind, &name, *line));
                }
            }
        }
    }
    Ok(vars)
}

/// Lets a function's parameters and locals hide the shared types.
pub(crate) fn locals(
    vars: &mut HashMap<String, Type>,
    params: &[String],
    header: &Header,
    lines: &[(usize, usize, String)],
) -> Result<(), ScriptError> {
    for name in params {
        vars.remove(name);
    }
    vars.extend(header.params.iter().cloned());
    for (line, _, text) in lines {
        match declared(text, *line)? {
            Some((name, Some(kind))) => {
                vars.insert(name, kind);
            }
            Some((name, None)) if !params.contains(&name) => {
                vars.remove(&name);
            }
            _ => {}
        }
    }
    Ok(())
}

/// A function's first line with its types taken out.
pub(crate) struct Header {
    pub plain: String,
    pub params: Vec<(String, Type)>,
    pub result: Option<Type>,
    pub line: usize,
}

pub(crate) fn header(text: &str, line: usize) -> Result<Header, ScriptError> {
    let body = &text[..text.len() - 1];
    let (body, result) = match body.split_once("->") {
        Some((body, kind)) => (body.trim_end(), Type::parse(kind, line)?),
        None => (body, None),
    };
    let mut params = Vec::new();
    let plain = match body.split_once('(') {
        Some((start, rest)) => {
            let inner = rest
                .trim_end()
                .strip_suffix(')')
                .ok_or_else(|| err(line, "expected ')'"))?;
            let mut names = Vec::new();
            for part in inner.split(',') {
                let (name, kind) = annotated(part, line)?;
                if let Some(kind) = kind {
                    params.push((name.to_ascii_lowercase(), kind));
                }
                names.push(name);
            }
            format!("{start}({}):", names.join(", "))
        }
        None => format!("{body}:"),
    };
    Ok(Header {
        plain,
        params,
        result,
        line,
    })
}

#[cfg(test)]
mod tests {
    use crate::{parse, Runner, SceneHost, ScriptError};
    use ainsoft_core::Scene;

    fn play(source: &str) -> Result<Vec<String>, ScriptError> {
        let program = parse(source)?;
        let mut scene = Scene::starter();
        let mut host = SceneHost {
            scene: &mut scene,
            said: Vec::new(),
        };
        Runner::new(&program).tick(0.0, &mut host)?;
        Ok(host.said)
    }

    #[test]
    fn typed_code_runs() {
        let source = concat!(
            "function add(a: number, b: number) -> number:\n",
            "    return a + b\n",
            "on start:\n",
            "    let hp: number = add(1, 2)\n",
            "    say {hp}\n",
        );
        assert_eq!(play(source).unwrap(), ["3"]);
    }

    #[test]
    fn typed_load_is_checked_at_runtime() {
        let good = concat!(
            "on start:\n",
            "    save(\"hp\", 7)\n",
            "    let hp: number = load(\"hp\")\n",
            "    say {hp}\n",
        );
        assert_eq!(play(good).unwrap(), ["7"]);
        let bad = good.replace("7)", "\"full\")");
        assert!(play(&bad).is_err());
    }

    #[test]
    fn strict_builtin_and_add_types() {
        // Effects give back false, so they are bool, caught before Play.
        assert!(parse("on start:\n    let hp: number = ui_text(\"a\", \"hi\", 1, 1)\n").is_err());
        assert!(parse("on start:\n    let s: text = 1 + 2\n").is_err());
        assert!(parse("on start:\n    let n: number = \"a\" + \"b\"\n").is_err());
        assert!(parse("on start:\n    let s: text = \"a\" + \"b\"\n").is_ok());
        // Unknown left side: no false compile error, runtime check decides.
        assert!(parse("on start:\n    let s: text = hp + 1\n").is_ok());
        // Conditions must be bool, like .bb: a number is not true/false.
        assert!(parse("on start:\n    if 1:\n        say hi\n").is_err());
        assert!(parse("on start:\n    if 1 > 0:\n        say hi\n").is_ok());
        assert!(parse("on start:\n    while \"x\":\n        say hi\n").is_err());
        assert!(parse("on start:\n    lock MAX = 10\n    say {MAX}\n").is_ok());
        assert!(parse("on start:\n    lock MAX = 10\n    MAX = 11\n").is_err());
        assert_eq!(
            play("on start:\n    let pos: vec3 = vec3(1, 2, 3)\n    say {pos.y}\n").unwrap(),
            ["2"]
        );
        assert!(parse("on start:\n    let pos: vec3 = 5\n").is_err());
        assert!(
            play("on start:\n    let scores: list<number> = [1, 2]\n    say {scores[1]}\n").is_ok()
        );
        assert!(play("on start:\n    let scores: list<number> = [1, \"x\"]\n").is_err());
    }

    #[test]
    fn wrong_types_are_refused() {
        let early = "on start:\n    let hp: number = 1\n    hp = \"full\"\n";
        assert_eq!(parse(early).unwrap_err().line, 3);
        let late = "function f(a: number):\n    say a\non start:\n    f(\"x\")\n";
        assert!(play(late).is_err());
        let none = "function f() -> text:\n    say a\non start:\n    f()\n";
        assert!(play(none).is_err());
    }
}
