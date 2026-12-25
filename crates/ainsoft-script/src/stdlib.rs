//! Extra AE built-ins: more math, text, lists, random and objects.

use ainsoft_core::glam;

use super::{finite, no_object, number, position_in};
use crate::value::{Value, MAX_SIZE};
use crate::{err, ScriptError, ScriptHost};

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Lib {
    Clamp,
    Lerp,
    Sign,
    Pow,
    Tan,
    Atan2,
    RandInt,
    Chance,
    Pick,
    Shuffle,
    Sum,
    Sort,
    Reverse,
    Insert,
    IndexOf,
    Slice,
    Upper,
    Lower,
    Trim,
    Split,
    Join,
    Replace,
    StartsWith,
    EndsWith,
    Type,
    Time,
    Exists,
    MoveTo,
    MoveToward,
    Values,
    Count,
    Average,
    Wrap,
    Remap,
    Smooth,
    Nearest,
    Speed,
    SetVelocity,
    Grounded,
    Save,
    Load,
    HasSave,
    DeleteSave,
    Debug,
    Vec3,
    Raycast,
    FindAll,
}

/// The built-in called `name` and how many values it takes.
pub(crate) fn lookup(name: &str) -> Option<(Lib, usize, usize)> {
    use Lib::*;
    Some(match name {
        "clamp" => (Clamp, 3, 3),
        "lerp" => (Lerp, 3, 3),
        "sign" => (Sign, 1, 1),
        "pow" => (Pow, 2, 2),
        "tan" => (Tan, 1, 1),
        "atan2" => (Atan2, 2, 2),
        "randint" => (RandInt, 2, 2),
        "chance" => (Chance, 1, 1),
        "pick" => (Pick, 1, 1),
        "shuffle" => (Shuffle, 1, 1),
        "sum" => (Sum, 1, 1),
        "sort" => (Sort, 1, 1),
        "reverse" => (Reverse, 1, 1),
        "insert" => (Insert, 3, 3),
        "index_of" => (IndexOf, 2, 2),
        "slice" => (Slice, 3, 3),
        "upper" => (Upper, 1, 1),
        "lower" => (Lower, 1, 1),
        "trim" => (Trim, 1, 1),
        "split" => (Split, 2, 2),
        "join" => (Join, 2, 2),
        "replace" => (Replace, 3, 3),
        "starts_with" => (StartsWith, 2, 2),
        "ends_with" => (EndsWith, 2, 2),
        "type" => (Type, 1, 1),
        "time" => (Time, 0, 0),
        "exists" => (Exists, 1, 1),
        "move_to" => (MoveTo, 4, 4),
        "move_toward" => (MoveToward, 3, 3),
        "values" => (Values, 1, 1),
        "count" => (Count, 2, 2),
        "average" => (Average, 1, 1),
        "wrap" => (Wrap, 3, 3),
        "remap" => (Remap, 5, 5),
        "smooth" => (Smooth, 3, 3),
        "nearest" => (Nearest, 2, 2),
        "speed" => (Speed, 1, 1),
        "set_velocity" => (SetVelocity, 4, 4),
        "grounded" => (Grounded, 1, 1),
        "save" => (Save, 2, 2),
        "load" => (Load, 1, 2),
        "has_save" => (HasSave, 1, 1),
        "delete_save" => (DeleteSave, 1, 1),
        "debug" => (Debug, 1, 1),
        "vec3" => (Vec3, 3, 3),
        "raycast" => (Raycast, 7, 7),
        "find_all" => (FindAll, 1, 1),
        _ => return None,
    })
}

/// A random number from 0 up to, not including, 1 (xorshift64).
fn unit(seed: &mut u64) -> f64 {
    *seed ^= *seed << 13;
    *seed ^= *seed >> 7;
    *seed ^= *seed << 17;
    (*seed >> 11) as f64 / (1u64 << 53) as f64
}

fn list(value: &Value, line: usize) -> Result<&[Value], ScriptError> {
    match value {
        Value::List(items) => Ok(items),
        other => Err(err(line, format!("'{other}' is not a list"))),
    }
}

/// Sorts a list that is all numbers or all text.
fn sorted(value: &Value, line: usize) -> Result<Value, ScriptError> {
    let mut items = list(value, line)?.to_vec();
    if items.iter().all(|i| matches!(i, Value::Number(_))) {
        items.sort_by(|a, b| match (a, b) {
            (Value::Number(a), Value::Number(b)) => a.total_cmp(b),
            _ => std::cmp::Ordering::Equal,
        });
    } else if items.iter().all(|i| matches!(i, Value::Text(_))) {
        items.sort_by_key(Value::to_string);
    } else {
        return Err(err(line, "sort() needs all numbers or all text"));
    }
    Ok(Value::List(items))
}

fn too_big(line: usize) -> ScriptError {
    err(line, "list or text is too big")
}

fn to_json(v: &Value) -> serde_json::Value {
    match v {
        Value::Number(n) => serde_json::json!(n),
        Value::Bool(b) => serde_json::json!(b),
        Value::Text(t) => serde_json::json!(t),
        Value::List(l) => serde_json::Value::Array(l.iter().map(to_json).collect()),
        Value::Map(m) => {
            serde_json::Value::Object(m.iter().map(|(k, v)| (k.clone(), to_json(v))).collect())
        }
    }
}

fn from_json(v: &serde_json::Value) -> Value {
    match v {
        serde_json::Value::Number(n) => Value::Number(n.as_f64().unwrap_or(0.0)),
        serde_json::Value::Bool(b) => Value::Bool(*b),
        serde_json::Value::String(t) => Value::Text(t.clone()),
        serde_json::Value::Array(l) => Value::List(l.iter().map(from_json).collect()),
        serde_json::Value::Object(m) => {
            Value::Map(m.iter().map(|(k, v)| (k.clone(), from_json(v))).collect())
        }
        serde_json::Value::Null => Value::Text(String::new()),
    }
}

/// Saved as JSON (`j:` + JSON) so nested lists/maps and text containing
/// separators or quotes survive exactly.
fn encode(v: &Value) -> String {
    format!("j:{}", to_json(v))
}

fn decode(s: &str) -> Value {
    if let Some(json) = s.strip_prefix("j:") {
        if let Ok(value) = serde_json::from_str::<serde_json::Value>(json) {
            return from_json(&value);
        }
    }
    decode_legacy(s)
}

/// The old prefix/separator format, kept so saves from older builds load.
fn decode_legacy(s: &str) -> Value {
    let (kind, rest) = s.split_at(2.min(s.len()));
    match kind {
        "n:" => Value::Number(rest.parse().unwrap_or(0.0)),
        "b:" => Value::Bool(rest == "true"),
        "l:" => Value::List(if rest.is_empty() {
            vec![]
        } else {
            rest.split('\u{1}').map(decode_legacy).collect()
        }),
        "m:" => Value::Map(
            rest.split('\u{1}')
                .filter_map(|e| {
                    e.split_once('\u{2}')
                        .map(|(k, v)| (k.to_string(), decode_legacy(v)))
                })
                .collect(),
        ),
        "t:" => Value::Text(rest.to_string()),
        _ => Value::Text(s.to_string()),
    }
}

pub(super) fn call(
    function: Lib,
    args: &[Value],
    seed: &mut u64,
    clock: f64,
    host: &mut dyn ScriptHost,
    line: usize,
) -> Result<Value, ScriptError> {
    use Lib::*;
    let n = |i: usize| number(&args[i], line);
    let text = |i: usize| args[i].to_string();
    let value = match function {
        Clamp => {
            let (a, b) = (n(1)?, n(2)?);
            finite(n(0)?.clamp(a.min(b), a.max(b)), line)?
        }
        Lerp => {
            let (a, b) = (n(0)?, n(1)?);
            finite(a + (b - a) * n(2)?, line)?
        }
        Sign => {
            let v = n(0)?;
            Value::Number(if v == 0.0 { 0.0 } else { v.signum() })
        }
        Pow => finite(n(0)?.powf(n(1)?), line)?,
        Tan => finite(n(0)?.to_radians().tan(), line)?,
        Atan2 => finite(n(0)?.atan2(n(1)?).to_degrees(), line)?,
        RandInt => {
            let (low, high) = (n(0)?.ceil(), n(1)?.floor());
            if high < low {
                return Err(err(line, "randint() needs low <= high"));
            }
            finite(low + (unit(seed) * (high - low + 1.0)).floor(), line)?
        }
        Chance => Value::Bool(unit(seed) * 100.0 < n(0)?),
        Pick => {
            let items = list(&args[0], line)?;
            if items.is_empty() {
                return Err(err(line, "pick() needs a list with items"));
            }
            let at = (unit(seed) * items.len() as f64) as usize;
            items[at.min(items.len() - 1)].clone()
        }
        Shuffle => {
            let mut items = list(&args[0], line)?.to_vec();
            for i in (1..items.len()).rev() {
                let j = (unit(seed) * (i + 1) as f64) as usize;
                items.swap(i, j.min(i));
            }
            Value::List(items)
        }
        Sum => {
            let mut total = 0.0;
            for item in list(&args[0], line)? {
                total += number(item, line)?;
            }
            finite(total, line)?
        }
        Sort => sorted(&args[0], line)?,
        Reverse => match &args[0] {
            Value::Text(t) => Value::Text(t.chars().rev().collect()),
            other => Value::List(list(other, line)?.iter().rev().cloned().collect()),
        },
        Insert => {
            let mut items = list(&args[0], line)?.to_vec();
            let at = position_in(&args[1], items.len() + 1, line)?;
            items.insert(at, args[2].clone());
            Value::List(items)
        }
        IndexOf => {
            let found = match &args[0] {
                Value::Text(t) => t.find(&text(1)).map(|at| t[..at].chars().count()),
                other => list(other, line)?.iter().position(|i| i.same(&args[1])),
            };
            Value::Number(found.map_or(-1.0, |at| at as f64))
        }
        Slice => {
            // Items from `from` up to, not including, `to`.
            let from = n(1)?.max(0.0) as usize;
            let count = (n(2)?.max(0.0) as usize).saturating_sub(from);
            match &args[0] {
                Value::Text(t) => Value::Text(t.chars().skip(from).take(count).collect()),
                other => {
                    let items = list(other, line)?.iter().skip(from).take(count);
                    Value::List(items.cloned().collect())
                }
            }
        }
        Upper => Value::Text(text(0).to_uppercase()),
        Lower => Value::Text(text(0).to_lowercase()),
        Trim => Value::Text(text(0).trim().to_string()),
        Split => {
            let (whole, mark) = (text(0), text(1));
            let parts: Vec<Value> = if mark.is_empty() {
                whole.chars().map(|c| Value::Text(c.to_string())).collect()
            } else {
                let parts = whole.split(mark.as_str());
                parts.map(|p| Value::Text(p.to_string())).collect()
            };
            Value::List(parts)
        }
        Join => {
            let items = list(&args[0], line)?;
            let mark = text(1);
            // Checked first so a long separator cannot eat the memory.
            if mark.len().saturating_mul(items.len()) > MAX_SIZE {
                return Err(too_big(line));
            }
            let parts: Vec<String> = items.iter().map(Value::to_string).collect();
            Value::Text(parts.join(&mark))
        }
        Replace => {
            let (whole, old, new) = (text(0), text(1), text(2));
            if old.is_empty() {
                return Err(err(line, "replace() needs text to look for"));
            }
            let found = whole.matches(old.as_str()).count();
            if new.len().saturating_mul(found) > MAX_SIZE {
                return Err(too_big(line));
            }
            Value::Text(whole.replace(&old, &new))
        }
        StartsWith => Value::Bool(text(0).starts_with(&text(1))),
        EndsWith => Value::Bool(text(0).ends_with(&text(1))),
        Type => {
            let kind = match &args[0] {
                Value::Number(_) => "number",
                Value::Text(_) => "text",
                Value::Bool(_) => "bool",
                Value::List(_) => "list",
                Value::Map(_) => "map",
            };
            Value::Text(kind.to_string())
        }
        Time => finite(clock, line)?,
        Exists => Value::Bool(host.position(&text(0)).is_some()),
        Grounded => Value::Bool(host.grounded(&text(0))),
        Save => {
            host.save_data(&text(0), &encode(&args[1]));
            Value::Bool(true)
        }
        Load => host.load_data(&text(0)).map_or_else(
            || args.get(1).cloned().unwrap_or(Value::Text(String::new())),
            |v| decode(&v),
        ),
        HasSave => Value::Bool(host.load_data(&text(0)).is_some()),
        DeleteSave => {
            host.delete_data(&text(0));
            Value::Bool(true)
        }
        FindAll => {
            // Object names are listed in lower case.
            let prefix = text(0).to_lowercase();
            Value::List(
                host.object_names()
                    .into_iter()
                    .filter(|name| name.to_lowercase().starts_with(&prefix))
                    .map(Value::Text)
                    .collect(),
            )
        }
        Raycast => Value::Text(host.raycast(
            glam::Vec3::new(n(0)? as f32, n(1)? as f32, n(2)? as f32),
            glam::Vec3::new(n(3)? as f32, n(4)? as f32, n(5)? as f32),
            n(6)? as f32,
        )),
        Vec3 => Value::Map(
            [("x", &args[0]), ("y", &args[1]), ("z", &args[2])]
                .into_iter()
                .map(|(key, value)| (key.to_string(), value.clone()))
                .collect(),
        ),
        Debug => Value::Text(format!(
            "{}: {}",
            match &args[0] {
                Value::Number(_) => "number",
                Value::Text(_) => "text",
                Value::Bool(_) => "bool",
                Value::List(_) => "list",
                Value::Map(_) => "map",
            },
            args[0]
        )),
        MoveTo | MoveToward => {
            let name = text(0);
            let Some(from) = host.position(&name) else {
                return Err(no_object(line, &name, &*host));
            };
            let (delta, arrived) = if function == MoveTo {
                let to = glam::Vec3::new(n(1)? as f32, n(2)? as f32, n(3)? as f32);
                (to - from, true)
            } else {
                let target = text(1);
                let Some(to) = host.position(&target) else {
                    return Err(no_object(line, &target, &*host));
                };
                let step = n(2)?.max(0.0) as f32;
                let gap = to - from;
                if gap.length() <= step {
                    (gap, true)
                } else {
                    (gap.normalize() * step, false)
                }
            };
            if !host.move_object(&name, delta) {
                return Err(no_object(line, &name, &*host));
            }
            Value::Bool(arrived)
        }
        Values => {
            let Value::Map(map) = &args[0] else {
                return Err(err(line, "values() needs a map"));
            };
            Value::List(map.values().cloned().collect())
        }
        Count => {
            let found = match &args[0] {
                Value::Text(t) if !text(1).is_empty() => t.matches(&text(1)).count(),
                Value::Text(_) => 0,
                other => list(other, line)?
                    .iter()
                    .filter(|i| i.same(&args[1]))
                    .count(),
            };
            Value::Number(found as f64)
        }
        Average => {
            let items = list(&args[0], line)?;
            if items.is_empty() {
                return Err(err(line, "average() needs a list with items"));
            }
            let mut total = 0.0;
            for item in items {
                total += number(item, line)?;
            }
            finite(total / items.len() as f64, line)?
        }
        Wrap => {
            let (v, low, high) = (n(0)?, n(1)?, n(2)?);
            if high <= low {
                return Err(err(line, "wrap() needs low < high"));
            }
            finite(low + (v - low).rem_euclid(high - low), line)?
        }
        Remap => {
            let (v, a, b, c, d) = (n(0)?, n(1)?, n(2)?, n(3)?, n(4)?);
            if a == b {
                return Err(err(line, "remap() needs two different input ends"));
            }
            finite(c + (v - a) / (b - a) * (d - c), line)?
        }
        Smooth => {
            // lerp with a gentle start and end; t is kept in 0 to 1.
            let (a, b, t) = (n(0)?, n(1)?, n(2)?.clamp(0.0, 1.0));
            finite(a + (b - a) * t * t * (3.0 - 2.0 * t), line)?
        }
        Nearest => {
            let name = text(0);
            let Some(from) = host.position(&name) else {
                return Err(no_object(line, &name, &*host));
            };
            // Names that are not in the world (hidden, collected) are skipped.
            let best = list(&args[1], line)?
                .iter()
                .map(Value::to_string)
                .filter(|other| !other.eq_ignore_ascii_case(&name))
                .filter_map(|other| Some((host.position(&other)?.distance(from), other)))
                .min_by(|a, b| a.0.total_cmp(&b.0));
            Value::Text(best.map_or_else(String::new, |(_, other)| other))
        }
        Speed => {
            let name = text(0);
            let Some(velocity) = host.velocity(&name) else {
                return Err(no_object(line, &name, &*host));
            };
            finite(f64::from(velocity.length()), line)?
        }
        SetVelocity => {
            let name = text(0);
            let velocity = glam::Vec3::new(n(1)? as f32, n(2)? as f32, n(3)? as f32);
            if !host.set_velocity(&name, velocity) {
                return Err(no_object(line, &name, &*host));
            }
            Value::Bool(false)
        }
    };
    Ok(value)
}

#[cfg(test)]
mod tests {
    use crate::{parse, Runner, SceneHost};
    use ainsoft_core::Scene;

    fn said(source: &str) -> Vec<String> {
        let program = parse(source).expect("parses");
        let mut scene = Scene::starter();
        let mut host = SceneHost {
            scene: &mut scene,
            said: Vec::new(),
        };
        let mut runner = Runner::new(&program);
        for _ in 0..120 {
            runner.tick(1.0 / 60.0, &mut host).expect("runs");
        }
        host.said
    }

    #[test]
    fn math_text_and_lists() {
        let source = concat!(
            "on start:\n",
            "    say {clamp(15, 0, 10) + pow(2, 3) + sum([1, 2])}\n",
            "    say {join(sort([3, 1, 2]), \"-\")}\n",
            "    say {upper(\"ae\")}\n",
            "    say {index_of([5, 6], 6)}\n",
            "    say {type(split(\"a b\", \" \"))}\n",
        );
        assert_eq!(said(source), ["21", "1-2-3", "AE", "1", "list"]);
    }

    #[test]
    fn debug_reports_each_type() {
        let source = concat!(
            "on start:\n",
            "    say {debug(7)}\n",
            "    say {debug(\"hi\")}\n",
            "    say {debug(true)}\n",
            "    say {debug([1, 2])}\n",
            "    say {debug({\"gold\": 5})}\n",
        );
        assert_eq!(
            said(source),
            [
                "number: 7",
                "text: hi",
                "bool: true",
                "list: [1, 2]",
                "map: {gold: 5}"
            ]
        );
    }

    #[test]
    fn move_to_places_an_object() {
        let source = "on start:\n    move_to(\"cube\", 1, 2, 3)\n    say {y(\"cube\")}\n";
        assert_eq!(said(source), ["2"]);
    }

    #[test]
    fn grounded_reports_floor_contact() {
        let source = "on start:\n    say {grounded(\"cube\")}\n";
        assert_eq!(said(source), ["true"]);
    }

    #[test]
    fn grounded_works_in_an_if() {
        let source = concat!(
            "on start:\n",
            "    if grounded(\"cube\"):\n",
            "        say yes\n",
        );
        assert_eq!(said(source), ["yes"]);
    }

    #[test]
    fn save_and_load_data() {
        let source = concat!(
            "on start:\n",
            "    save(\"n\", 7)\n    save(\"t\", \"hi\")\n    save(\"b\", true)\n",
            "    save(\"l\", [1, 2])\n    save(\"m\", {\"gold\": 5})\n",
            "    say {load(\"n\") + 1}\n    say {load(\"t\")}\n    say {load(\"b\")}\n",
            "    say {load(\"l\")}\n    say {load(\"m\")}\n",
        );
        assert_eq!(said(source), ["8", "hi", "true", "[1, 2]", "{gold: 5}"]);
    }

    #[test]
    fn save_load_nested_and_legacy() {
        let source = concat!(
            "on start:\n",
            "    bag = {\"items\": [\"a,b\", {\"gold\": 5}], \"name\": \"x,y:z\"}\n    save(\"bag\", bag)\n",
            "    bag = load(\"bag\")\n",
            "    say {bag.name}\n    say {bag.items}\n",
        );
        assert_eq!(said(source), ["x,y:z", "[a,b, {gold: 5}]"]);
        // Saves written by older builds still load.
        assert_eq!(super::decode("n:7"), crate::value::Value::Number(7.0));
        assert_eq!(
            super::decode("t:hi"),
            crate::value::Value::Text("hi".into())
        );
    }

    #[test]
    fn load_default_has_and_delete_save() {
        let source = concat!(
            "on start:\n",
            "    say {load(\"hp\", 100)}\n",
            "    say {has_save(\"hp\")}\n",
            "    save(\"hp\", 42)\n",
            "    say {load(\"hp\", 100)}\n",
            "    say {has_save(\"hp\")}\n",
            "    delete_save(\"hp\")\n",
            "    say {has_save(\"hp\")}\n",
            "    say {load(\"hp\", 100)}\n",
        );
        assert_eq!(said(source), ["100", "false", "42", "true", "false", "100"]);
    }

    #[test]
    fn map_argument_and_escaped_quote() {
        let source = concat!(
            "on start:\n",
            "    save(\"bag\", {\"gold\": 5})\n",
            "    bag = load(\"bag\")\n",
            "    say {bag.gold}\n",
            "    say \"she said \\\"hi\\\"\"\n",
        );
        assert_eq!(said(source), ["5", "she said \"hi\""]);
    }

    #[test]
    fn per_node_self_commands() {
        let source = concat!(
            "node cube:\n",
            "    on start:\n",
            "        self.move(up, 2)\n",
            "        self.glide(up, 1, 1, out)\n",
            "        say {y(\"cube\")}\n",
            "    on tap:\n",
            "        say tapped\n",
        );
        assert_eq!(said(source), ["3.5"]);
    }

    #[test]
    fn runner_exposes_live_variables() {
        let program = crate::parse("on start:\n    score = 7\n    name = \"kai\"\n").unwrap();
        let mut scene = ainsoft_core::Scene::starter();
        let mut host = crate::SceneHost {
            scene: &mut scene,
            said: Vec::new(),
        };
        let mut runner = crate::Runner::new(&program);
        runner.tick(0.0, &mut host).unwrap();
        assert_eq!(
            runner.variables(),
            [
                ("name".to_string(), "kai".to_string()),
                ("score".to_string(), "7".to_string())
            ]
        );
    }

    #[test]
    fn breakpoint_pauses_until_resume() {
        let program =
            crate::parse("on start:\n    score = 1\n    breakpoint\n    score = 2\n").unwrap();
        let mut scene = ainsoft_core::Scene::starter();
        let mut host = crate::SceneHost {
            scene: &mut scene,
            said: Vec::new(),
        };
        let mut runner = crate::Runner::new(&program);
        runner.tick(0.0, &mut host).unwrap();
        assert!(runner.is_paused());
        assert_eq!(runner.paused_line(), Some(3));
        assert_eq!(runner.variables(), [("score".into(), "1".into())]);
        runner.tick(0.0, &mut host).unwrap();
        assert_eq!(runner.variables(), [("score".into(), "1".into())]);
        runner.resume();
        runner.tick(0.0, &mut host).unwrap();
        assert_eq!(runner.variables(), [("score".into(), "2".into())]);
        for alias in ["bp", "@bp"] {
            let source = format!("on start:\n    {alias}\n");
            crate::parse(&source).unwrap();
        }
    }

    #[test]
    #[ignore]
    fn benchmark_loop() {
        let start = std::time::Instant::now();
        let out = said("on start:\n    n = 0\n    repeat 1000:\n        n += 1\n    say {n}\n");
        assert_eq!(out, ["1000"]);
        eprintln!("benchmark {:?}", start.elapsed());
    }

    #[test]
    fn wait_until_resumes_when_true() {
        let source = concat!(
            "on start:\n",
            "    n = 0\n",
            "    wait until n == 1\n",
            "    say done\n",
            "on start:\n",
            "    wait 0.5\n",
            "    n = 1\n",
        );
        assert_eq!(said(source), ["done"]);
    }
}
