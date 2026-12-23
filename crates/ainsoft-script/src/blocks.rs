//! AE Blocks model: a visual view of AE text. The `.ae` text stays the
//! source of truth; unknown lines become Code blocks and are kept exact.

#[derive(Clone, Debug, PartialEq)]
pub enum Block {
    Event(String),
    Action(String),
    Code(String),
}

/// One block with its nesting depth, so nested code round-trips exact.
#[derive(Clone, Debug, PartialEq)]
pub struct Placed {
    pub block: Block,
    pub depth: usize,
}

impl Block {
    pub fn label(&self) -> &str {
        match self {
            Self::Event(text) | Self::Action(text) | Self::Code(text) => text,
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
    for line in source.lines() {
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
            });
        } else if is_action(text) {
            blocks.push(Placed {
                block: Block::Action(text.to_string()),
                depth,
            });
        } else {
            blocks.push(Placed {
                block: Block::Code(text.to_string()),
                depth,
            });
        }
    }
    blocks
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
    fn unknown_code_is_kept_exact() {
        let source = "on start:\n    repeat 3:\n        say hi\n";
        let blocks = from_script(source);
        assert!(matches!(blocks[1].block, Block::Code(_)));
        // Meaning kept: generated text still parses and runs the same shape.
        let generated = to_script(&blocks);
        assert!(generated.contains("repeat 3:"));
        assert!(generated.contains("say hi"));
        assert_eq!(generated, source);
        crate::parse(&generated).unwrap();
    }
}
