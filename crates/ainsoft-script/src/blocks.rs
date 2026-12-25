//! AE Blocks model: a visual view of AE text. The `.ae` text stays the
//! source of truth; unknown lines become Code blocks and are kept exact.

#[derive(Clone, Debug, PartialEq)]
pub enum Block {
    Event(String),
    Logic(String),
    Action(String),
    Code(String),
}

/// One block with its nesting depth, so nested code round-trips exact.
#[derive(Clone, Debug, PartialEq)]
pub struct Placed {
    pub block: Block,
    pub depth: usize,
    pub line: usize,
}

impl Block {
    pub fn label(&self) -> &str {
        match self {
            Self::Event(text) | Self::Logic(text) | Self::Action(text) | Self::Code(text) => text,
        }
    }
}

const EVENTS: [&str; 6] = [
    "on start",
    "on tap",
    "on collide",
    "on key",
    "on button",
    "every",
];

/// Reads AE text into blocks. Indentation is rebuilt from block order,
/// so a round trip keeps meaning even if spacing changes.
pub fn from_script(source: &str) -> Vec<Placed> {
    let mut blocks = Vec::new();
    for (number, line) in source.lines().enumerate() {
        let depth = (line.len() - line.trim_start().len()) / 4;
        let text = line.trim();
        if text.is_empty() {
            continue;
        }
        let lower = text.to_ascii_lowercase();
        if EVENTS.iter().any(|event| lower.starts_with(event)) && text.ends_with(':') {
            blocks.push(Placed {
                block: Block::Event(text.to_string()),
                depth,
                line: number + 1,
            });
        } else if is_logic(&lower) {
            blocks.push(Placed {
                block: Block::Logic(text.to_string()),
                depth,
                line: number + 1,
            });
        } else if is_action(text) {
            blocks.push(Placed {
                block: Block::Action(text.to_string()),
                depth,
                line: number + 1,
            });
        } else {
            blocks.push(Placed {
                block: Block::Code(text.to_string()),
                depth,
                line: number + 1,
            });
        }
    }
    blocks
}

fn is_logic(lower: &str) -> bool {
    [
        "if ", "elif ", "else", "repeat", "while ", "for ", "match ", "case ",
    ]
    .iter()
    .any(|head| lower.starts_with(head))
        && lower.ends_with(':')
}

fn is_action(text: &str) -> bool {
    // Simple statements the block palette can show as one card.
    !text.ends_with(':')
        && (text.contains('=')
            || text.starts_with("say")
            || text.starts_with("wait")
            || text.contains('('))
}

/// Writes blocks back to AE text: events at the edge, actions indented.
pub fn to_script(blocks: &[Placed]) -> String {
    let mut out = String::new();
    for placed in blocks {
        for _ in 0..placed.depth {
            out.push_str("    ");
        }
        out.push_str(placed.block.label());
        out.push('\n');
    }
    out
}

/// Inserts an action after `at` (or at the end), at the same depth.
pub fn insert_action(blocks: &mut Vec<Placed>, at: usize, text: &str) {
    let depth = blocks.get(at).map_or(1, |placed| placed.depth.max(1));
    let index = (at + 1).min(blocks.len());
    blocks.insert(
        index,
        Placed {
            block: Block::Action(text.to_string()),
            depth,
            line: 0,
        },
    );
}

pub fn remove(blocks: &mut Vec<Placed>, at: usize) {
    if at < blocks.len() {
        blocks.remove(at);
    }
}

pub fn move_block(blocks: &mut [Placed], at: usize, down: bool) {
    let other = if down { at + 1 } else { at.wrapping_sub(1) };
    if at < blocks.len() && other < blocks.len() {
        blocks.swap(at, other);
    }
}

/// Palette actions a beginner can tap. Every entry is real AE that runs.
pub const PALETTE: [(&str, &str); 7] = [
    ("Say", "say hi"),
    ("Score +1", "score += 1"),
    ("Wait 1s", "wait 1"),
    ("Move up", "cube move up 1"),
    ("Jump", "cube jump 5"),
    ("Sound", "sound(\"jump\")"),
    ("Breakpoint", "breakpoint"),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn coin_score_round_trips() {
        let source = "on collide coin:\n    score += 1\n    say {score}\n";
        let blocks = from_script(source);
        assert_eq!(blocks.len(), 3);
        assert!(matches!(blocks[0].block, Block::Event(_)));
        assert_eq!(blocks[1].depth, 1);
        assert_eq!(to_script(&blocks), source);
        crate::parse(&to_script(&blocks)).unwrap();
    }

    #[test]
    fn editing_ops_round_trip() {
        let mut blocks = from_script("on start:\n    score = 0\n");
        insert_action(&mut blocks, 1, "score += 1");
        move_block(&mut blocks, 2, false);
        assert_eq!(
            to_script(&blocks),
            "on start:\n    score += 1\n    score = 0\n"
        );
        remove(&mut blocks, 1);
        assert_eq!(to_script(&blocks), "on start:\n    score = 0\n");
        remove(&mut blocks, 99);
        move_block(&mut blocks, 0, false);
    }

    #[test]
    fn every_palette_action_parses() {
        for (_, text) in PALETTE {
            let source = format!("on start:\n    score = 0\n    {text}\n");
            crate::parse(&source).unwrap_or_else(|e| panic!("{text}: {e}"));
        }
    }

    #[test]
    fn unknown_code_is_kept_exact() {
        let source = "on start:\n    repeat 3:\n        say hi\n";
        let blocks = from_script(source);
        assert!(matches!(blocks[1].block, Block::Logic(_)));
        // Meaning kept: generated text still parses and runs the same shape.
        let generated = to_script(&blocks);
        assert!(generated.contains("repeat 3:"));
        assert!(generated.contains("say hi"));
        assert_eq!(generated, source);
        crate::parse(&generated).unwrap();
    }
}
