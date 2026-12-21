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
pub enum Command {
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
    pub commands: Vec<Command>,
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

/// Lexer + parser in one pass over lines; Aino v1 is line-based so
/// errors always point at one exact line.
pub fn parse(source: &str) -> Result<Program, ScriptError> {
    let mut commands = Vec::new();
    let mut in_play = false;
    for (index, raw) in source.lines().enumerate() {
        let line = index + 1;
        let text = raw.trim();
        if text.is_empty() || text.starts_with('#') {
            continue;
        }
        if text.eq_ignore_ascii_case("when play:") {
            in_play = true;
            continue;
        }
        if !in_play {
            return Err(err(line, "start with 'when play:'"));
        }
        let words: Vec<&str> = text.split_whitespace().collect();
        match words.as_slice() {
            ["wait", amount] => {
                let seconds = parse_number(amount, line)?;
                commands.push(Command::Wait { seconds });
            }
            [object, "move", direction, amount] => {
                let direction = match direction.to_ascii_lowercase().as_str() {
                    "up" => Direction::Up,
                    "down" => Direction::Down,
                    "left" => Direction::Left,
                    "right" => Direction::Right,
                    "forward" => Direction::Forward,
                    "back" => Direction::Back,
                    other => return Err(err(line, format!("unknown direction '{other}'"))),
                };
                commands.push(Command::Move {
                    object: (*object).to_string(),
                    direction,
                    amount: parse_number(amount, line)?,
                });
            }
            [object, "spin", axis, degrees] => {
                let axis = match axis.to_ascii_lowercase().as_str() {
                    "x" => Axis::X,
                    "y" => Axis::Y,
                    "z" => Axis::Z,
                    other => return Err(err(line, format!("unknown axis '{other}'"))),
                };
                commands.push(Command::Spin {
                    object: (*object).to_string(),
                    axis,
                    degrees: parse_number(degrees, line)?,
                });
            }
            _ => {
                return Err(err(
                    line,
                    "expected '<object> move <direction> <amount>', \
                     '<object> spin <x|y|z> <degrees>', or 'wait <seconds>'",
                ))
            }
        }
    }
    if !in_play {
        return Err(err(1, "start with 'when play:'"));
    }
    Ok(Program { commands })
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

/// Runs a program against scene transforms. Returns total wait
/// seconds; timed execution arrives with the Play integration.
pub fn run(program: &Program, scene: &mut Scene) -> Result<f32, ScriptError> {
    let mut waited = 0.0;
    for (index, command) in program.commands.iter().enumerate() {
        let line = index + 2;
        match command {
            Command::Wait { seconds } => waited += seconds.max(0.0),
            Command::Move {
                object,
                direction,
                amount,
            } => {
                let node = find_mut(scene, object, line)?;
                node.transform.position += direction.vector() * *amount;
            }
            Command::Spin {
                object,
                axis,
                degrees,
            } => {
                let node = find_mut(scene, object, line)?;
                let rotation = match axis {
                    Axis::X => glam::Quat::from_rotation_x(degrees.to_radians()),
                    Axis::Y => glam::Quat::from_rotation_y(degrees.to_radians()),
                    Axis::Z => glam::Quat::from_rotation_z(degrees.to_radians()),
                };
                node.transform.rotation = rotation * node.transform.rotation;
            }
        }
    }
    Ok(waited)
}

fn find_mut<'a>(
    scene: &'a mut Scene,
    object: &str,
    line: usize,
) -> Result<&'a mut ainsoft_core::Node, ScriptError> {
    let id = scene
        .nodes()
        .iter()
        .find(|node| node.name.eq_ignore_ascii_case(object))
        .map(|node| node.id)
        .ok_or_else(|| err(line, format!("no object named '{object}'")))?;
    Ok(scene.node_mut(id).expect("id came from scene"))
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
        let program = parse("when play:\n    ghost move up 1").unwrap();
        assert!(run(&program, &mut Scene::starter()).is_err());
    }
}
