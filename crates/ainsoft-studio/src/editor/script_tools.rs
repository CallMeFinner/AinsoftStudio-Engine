//! Text operations behind the script editor's touch toolbar. All cursor
//! positions count characters, as egui does.

const INDENT: &str = "    ";

pub(crate) const SNIPPETS: [(&str, &str); 15] = [
    ("Map", "on start:\n    bag = {\"gold\": 0}\n    bag.gold += 5\n    say \"gold: {bag.gold}\"\n"),
    ("Sound", "on tap cube:\n    sound(\"coin\")\n"),
    ("Button", "on button jump:\n    cube jump 5\n    burst(\"cube\", \"gold\", 30)\n"),
    ("UI", "on start:\n    ui_button(\"jump\", \"Jump\", 85, 80)\n    ui_bar(\"hp\", 75, 100, 3, 12)\n"),
    ("On tap", "on tap cube:\n    cube jump 5\n"),
    ("On key", "on key space:\n    cube jump 5\n"),
    ("Every", "every 1s:\n    cube spin y 15\n"),
    (
        "If / else",
        "if score > 5:\n    say win\nelse:\n    say again\n",
    ),
    ("For loop", "for i in range(5):\n    say {i}\n"),
    (
        "While",
        "while y(\"cube\") < 5:\n    cube move up 0.5\n    wait 0.1\n",
    ),
    ("Function", "function hop(power):\n    cube jump power\n"),
    ("Message", "on tap cube:\n    send(\"hit\", 5)\n\non message hit:\n    say \"hit for {data}\"\n"),
    ("Match", "on key space:\n    match round(y(\"cube\")):\n        case 0, 1:\n            cube jump 5\n        else:\n            say \"in the air\"\n"),
    ("Glide", "on tap cube:\n    cube glide up 2 over 1\n    cube glide down 2 over 1\n"),
    ("After", "after 3s:\n    say \"go!\"\n"),
];

const WORDS: [&str; 75] = [
    "breakpoint",
    "bp",
    "grounded(",
    "save(",
    "load(",
    "has_save(",
    "delete_save(",
    "debug(",
    "has(",
    "remove(",
    "keys(",
    "sound(",
    "beep(",
    "on button",
    "burst(",
    "ui_text(",
    "ui_button(",
    "ui_bar(",
    "ui_hide(",
    "node ",
    "self.",
    "on start:",
    "on tap",
    "on collide",
    "on key",
    "every",
    "say",
    "wait",
    "move",
    "spin",
    "jump",
    "push",
    "up",
    "down",
    "left",
    "right",
    "forward",
    "back",
    "if",
    "elif",
    "else:",
    "while",
    "for",
    "repeat",
    "forever:",
    "break",
    "continue",
    "function",
    "return",
    "random(",
    "range(",
    "distance(",
    "append(",
    "len(",
    "on message",
    "after",
    "send(",
    "glide",
    "over",
    "ease in",
    "ease out",
    "ease inout",
    "match",
    "case",
    "stop",
    "in",
    "values(",
    "count(",
    "average(",
    "wrap(",
    "remap(",
    "smooth(",
    "nearest(",
    "speed(",
    "set_velocity(",
];

/// Reindents by block depth and trims trailing space. Text inside
/// quotes is never touched.
pub(crate) fn format_script(source: &str) -> String {
    let mut depth = 0usize;
    let mut out: Vec<String> = Vec::new();
    for raw in source.lines() {
        let text = raw.trim();
        if text.is_empty() {
            if out.last().is_some_and(|l: &String| !l.is_empty()) {
                out.push(String::new());
            }
            continue;
        }
        let lower = text.to_ascii_lowercase();
        let dedent =
            lower.starts_with("else") || lower.starts_with("elif") || lower.starts_with("case ");
        let level = if dedent {
            depth.saturating_sub(1)
        } else {
            depth
        };
        out.push(format!("{}{text}", INDENT.repeat(level)));
        if text.ends_with(':') && !text.starts_with('#') {
            depth = level + 1;
        } else if dedent {
            depth = level;
        }
    }
    while out.last().is_some_and(|l| l.is_empty()) {
        out.pop();
    }
    out.join("\n") + "\n"
}

fn byte(text: &str, chars: usize) -> usize {
    text.char_indices()
        .nth(chars)
        .map_or(text.len(), |(at, _)| at)
}

fn chars(text: &str) -> usize {
    text.chars().count()
}

fn line_start(text: &str, at: usize) -> usize {
    text[..at].rfind('\n').map_or(0, |i| i + 1)
}

/// Replaces the `back` characters before the cursor with `add`.
pub(crate) fn insert(text: &mut String, cursor: usize, back: usize, add: &str) -> usize {
    let from = cursor.saturating_sub(back);
    let range = byte(text, from)..byte(text, cursor);
    text.replace_range(range, add);
    from + chars(add)
}

/// Puts a whole block on its own lines, with no indent.
pub(crate) fn insert_block(text: &mut String, cursor: usize, block: &str) -> usize {
    let at = byte(text, cursor);
    let end = text[at..].find('\n').map_or(text.len(), |i| at + i);
    let blank = text[line_start(text, at)..end].trim().is_empty();
    let (from, lead) = if blank {
        (line_start(text, at), "")
    } else {
        (end, "\n\n")
    };
    let add = format!("{lead}{}", block.trim_end());
    text.replace_range(from..end, &add);
    chars(&text[..from]) + chars(&add)
}

/// Called after Enter: copies the previous line's indent, one step deeper
/// after a `:`.
pub(crate) fn auto_indent(text: &mut String, cursor: usize) -> usize {
    let at = byte(text, cursor);
    if !text[..at].ends_with('\n') {
        return cursor;
    }
    let previous = &text[line_start(text, at - 1)..at - 1];
    let mut indent: String = previous
        .chars()
        .take_while(|c| *c == ' ' || *c == '\t')
        .collect();
    if previous.trim_end().ends_with(':') {
        indent.push_str(INDENT);
    }
    text.insert_str(at, &indent);
    cursor + chars(&indent)
}

/// Adds or removes one indent step on the cursor's line.
pub(crate) fn indent_line(text: &mut String, cursor: usize, out: bool) -> usize {
    let start = line_start(text, byte(text, cursor));
    if !out {
        text.insert_str(start, INDENT);
        return cursor + INDENT.len();
    }
    let spaces = text[start..]
        .chars()
        .take(4)
        .take_while(|c| *c == ' ')
        .count();
    let width = if text[start..].starts_with('\t') {
        1
    } else {
        spaces
    };
    text.replace_range(start..start + width, "");
    cursor.saturating_sub(width).max(chars(&text[..start]))
}

/// Comments or uncomments the cursor's line.
pub(crate) fn toggle_comment(text: &mut String, cursor: usize) -> usize {
    let start = line_start(text, byte(text, cursor));
    let code = start + text[start..].len() - text[start..].trim_start_matches([' ', '\t']).len();
    let column = chars(&text[..code]);
    if text[code..].starts_with('#') {
        let width = if text[code..].starts_with("# ") { 2 } else { 1 };
        text.replace_range(code..code + width, "");
        cursor.saturating_sub(width).max(column.min(cursor))
    } else {
        text.insert_str(code, "# ");
        cursor + 2
    }
}

/// The word being typed before the cursor.
pub(crate) fn prefix(text: &str, cursor: usize) -> &str {
    let head = &text[..byte(text, cursor)];
    let start = head
        .char_indices()
        .rev()
        .take_while(|(_, c)| c.is_alphanumeric() || *c == '_')
        .last()
        .map_or(head.len(), |(i, _)| i);
    &head[start..]
}

/// Up to six words that finish `prefix`: object names first, then AE.
pub(crate) fn completions(prefix: &str, objects: &[String]) -> Vec<String> {
    if prefix.is_empty() {
        return Vec::new();
    }
    let typed = prefix.to_lowercase();
    let names = objects.iter().map(|name| {
        if name.contains(' ') {
            format!("\"{name}\"")
        } else {
            name.clone()
        }
    });
    names
        .chain(WORDS.iter().map(|w| w.to_string()))
        .filter(|w| {
            let w = w.trim_start_matches('"').to_lowercase();
            w.starts_with(&typed) && w != typed
        })
        .take(6)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn enter_after_a_colon_indents() {
        let mut text = "on start:\n".to_string();
        assert_eq!(auto_indent(&mut text, 10), 14);
        assert_eq!(text, "on start:\n    ");
    }

    #[test]
    fn indent_and_comment_round_trip() {
        let mut text = "say é".to_string();
        let at = indent_line(&mut text, 5, false);
        let at = toggle_comment(&mut text, at);
        assert_eq!(text, "    # say é");
        let at = toggle_comment(&mut text, at);
        assert_eq!(indent_line(&mut text, at, true), 5);
        assert_eq!(text, "say é");
    }

    #[test]
    fn completion_replaces_the_typed_word() {
        let mut text = "cu".to_string();
        let found = completions(prefix(&text, 2), &["Cube".to_string()]);
        assert_eq!(found, ["Cube"]);
        assert_eq!(insert(&mut text, 2, 2, &found[0]), 4);
        assert_eq!(text, "Cube");
    }

    #[test]
    fn format_reindents_blocks() {
        let messy =
            "on start:\n  score=0\n      if score>5:\n  say win\n  else:\n     say again  \n\n\n";
        assert_eq!(
            format_script(messy),
            "on start:\n    score=0\n    if score>5:\n        say win\n    else:\n        say again\n"
        );
    }

    #[test]
    fn new_builtins_complete() {
        for (typed, want) in [
            ("gro", "grounded("),
            ("sav", "save("),
            ("loa", "load("),
            ("deb", "debug("),
        ] {
            assert!(
                completions(typed, &[]).contains(&want.to_string()),
                "{typed}"
            );
        }
    }

    #[test]
    fn snippets_parse_and_never_split_a_line() {
        for (name, code) in SNIPPETS {
            let mut text = "on start:\n    score = 0".to_string();
            insert_block(&mut text, 12, code);
            assert!(text.starts_with("on start:\n    score = 0\n\n"), "{name}");
            // Loose statements only make sense inside an event.
            if !code.starts_with("if") && !code.starts_with("for") && !code.starts_with("while") {
                ainsoft_script::parse(&text).expect(name);
            }
        }
    }
}
