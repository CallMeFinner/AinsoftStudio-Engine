//! Script workspace: AE code editor, plus a console with problems and commands.

use egui::{vec2, Color32, FontId, RichText, ScrollArea, TextEdit};

use super::{script_tools, theme, EditorState};

const RED: Color32 = Color32::from_rgb(240, 82, 107);

#[derive(Clone, Default)]
struct Console {
    log: Vec<(f64, bool, String)>,
    seen: String,
    tab: u8,
    errors_only: bool,
    search: String,
    command: String,
    blocks: bool,
    clip: String,
}

impl Console {
    fn push(&mut self, time: f64, error: bool, text: impl Into<String>) {
        self.log.push((time, error, text.into()));
        if self.log.len() > 200 {
            self.log.remove(0);
        }
    }
}

fn card() -> egui::Frame {
    egui::Frame::new()
        .fill(theme::PANEL)
        .stroke(egui::Stroke::new(1.0, theme::LINE))
        .corner_radius(10.0)
        .inner_margin(12.0)
}

pub(crate) fn show(ui: &mut egui::Ui, st: &mut EditorState) {
    egui::CentralPanel::default()
        .frame(egui::Frame::new().fill(theme::BG).inner_margin(14.0))
        .show(ui, |ui| {
            let id = egui::Id::unique("ae_console");
            let mut c: Console = ui.data_mut(|d| d.get_temp(id)).unwrap_or_default();
            let now = ui.input(|i| i.time);
            // Pick up messages written by other parts of the editor.
            if c.seen != st.script_console {
                c.seen = st.script_console.clone();
                c.push(now, st.script_error, c.seen.clone());
            }

            let console_height = if st.show_console { 174.0 } else { 0.0 };
            let height = (ui.available_height() - console_height - 205.0).max(120.0);
            card().show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new("</>").color(theme::ACCENT).strong());
                    ui.label(RichText::new("main.ae").size(15.0).strong());
                    let count = format!("{} lines", st.scene.script.split('\n').count());
                    ui.label(RichText::new(count).size(12.0).color(theme::MUTED));
                    ui.selectable_value(&mut c.blocks, false, "Code");
                    ui.selectable_value(&mut c.blocks, true, "Blocks");
                    if ui.button("Copy").clicked() {
                        c.clip = st.scene.script.clone();
                        ui.ctx().copy_text(c.clip.clone());
                    }
                    if ui
                        .add_enabled(!c.clip.is_empty(), egui::Button::new("Paste"))
                        .clicked()
                    {
                        if !st.scene.script.ends_with('\n') {
                            st.scene.script.push('\n');
                        }
                        st.scene.script.push_str(&c.clip.clone());
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let run = egui::Button::new(RichText::new("Run").color(Color32::WHITE))
                            .fill(theme::ACCENT)
                            .min_size(vec2(88.0, 32.0));
                        if ui.add(run).clicked() {
                            run_check(st, &mut c, now);
                        }
                    });
                });
                ui.separator();
                if c.blocks {
                    blocks_view(ui, st, height);
                } else {
                    editor(ui, st, height);
                }
            });

            if st.show_console {
                ui.add_space(8.0);
                card().show(ui, |ui| console(ui, st, &mut c, now));
            }
            ui.data_mut(|d| d.insert_temp(id, c));
        });
}

fn console(ui: &mut egui::Ui, st: &mut EditorState, c: &mut Console, now: f64) {
    let problem = ainsoft_script::parse(&st.scene.script)
        .err()
        .map(|e| e.to_string());
    ui.horizontal(|ui| {
        let dot = if problem.is_some() || st.script_error {
            RED
        } else {
            theme::GREEN
        };
        let (rect, _) = ui.allocate_exact_size(vec2(10.0, 10.0), egui::Sense::hover());
        ui.painter().circle_filled(rect.center(), 4.0, dot);
        ui.selectable_value(&mut c.tab, 0, "Console");
        let warnings = ainsoft_script::warnings(&st.scene.script);
        let label = format!(
            "Problems ({})",
            usize::from(problem.is_some()) + warnings.len()
        );
        ui.selectable_value(&mut c.tab, 1, label);
        ui.selectable_value(&mut c.tab, 2, "Variables");
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui.button("Clear").clicked() {
                c.log.clear();
            }
            if ui.button("Copy").clicked() {
                let all: Vec<&str> = c.log.iter().map(|l| l.2.as_str()).collect();
                ui.ctx().copy_text(all.join("\n"));
            }
            ui.toggle_value(&mut c.errors_only, "Errors only");
            ui.add(
                TextEdit::singleline(&mut c.search)
                    .hint_text("Filter")
                    .desired_width(140.0),
            );
        });
    });
    ui.separator();
    ScrollArea::vertical()
        .id_salt("log")
        .max_height(64.0)
        .min_scrolled_height(64.0)
        .auto_shrink(false)
        .stick_to_bottom(true)
        .show(ui, |ui| {
            let mono = |s: String, color: Color32| {
                RichText::new(s).font(FontId::monospace(13.0)).color(color)
            };
            if c.tab == 2 {
                if st.debug_paused() {
                    egui::Frame::new()
                        .fill(theme::PANEL_2)
                        .stroke(egui::Stroke::new(1.0, theme::ACCENT))
                        .corner_radius(10.0)
                        .inner_margin(10.0)
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                let line = st
                                    .debug_line()
                                    .map(|line| format!("Paused · line {line}"))
                                    .unwrap_or_else(|| "Paused".into());
                                ui.label(RichText::new(line).strong().color(theme::ACCENT));
                                if ui.button("Step").clicked() {
                                    st.debug_step();
                                }
                                if ui.button("Resume").clicked() {
                                    st.debug_resume();
                                }
                            });
                        });
                    ui.add_space(6.0);
                }
                let vars = st.debug_variables();
                if vars.is_empty() {
                    ui.label(mono("No variables yet, press Play".into(), theme::MUTED));
                }
                for (name, value) in vars {
                    ui.label(mono(format!("{name} = {value}"), theme::TEXT_SOFT));
                }
                return;
            }
            if c.tab == 1 {
                if let Some(p) = &problem {
                    ui.label(mono(p.clone(), RED));
                }
                for warning in ainsoft_script::warnings(&st.scene.script) {
                    ui.label(mono(warning, theme::ACCENT));
                }
                if problem.is_none() && ainsoft_script::warnings(&st.scene.script).is_empty() {
                    ui.label(mono("No problems found".into(), theme::MUTED));
                }
                return;
            }
            let needle = c.search.to_lowercase();
            for (time, error, text) in &c.log {
                if (c.errors_only && !error) || !text.to_lowercase().contains(&needle) {
                    continue;
                }
                let color = if *error { RED } else { theme::TEXT_SOFT };
                ui.label(mono(format!("{time:>7.1}s  > {text}"), color));
            }
        });
    let input = ui.add(
        TextEdit::singleline(&mut c.command)
            .hint_text("Type a command: run, stats, help, clear")
            .desired_width(f32::INFINITY),
    );
    if input.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
        let command = std::mem::take(&mut c.command);
        match command.trim() {
            "" => {}
            "run" => run_check(st, c, now),
            "clear" => c.log.clear(),
            "help" => c.push(now, false, "commands: run, stats, help, clear"),
            "stats" => {
                let text = format!(
                    "{} script lines, {} UI elements",
                    st.scene.script.lines().count(),
                    st.scene.ui_elements.len()
                );
                c.push(now, false, text);
            }
            other => c.push(now, true, format!("unknown command: {other}")),
        }
        c.tab = 0;
    }
}

fn run_check(st: &mut EditorState, c: &mut Console, now: f64) {
    let result = ainsoft_script::parse(&st.scene.script)
        .map_err(|e| e.to_string())
        .and_then(|program| {
            let mut preview = st.scene.clone();
            let waited = ainsoft_script::run(&program, &mut preview).map_err(|e| e.to_string())?;
            let blocks = program
                .blocks
                .iter()
                .filter(|b| b.event == ainsoft_script::Event::Play)
                .count();
            Ok(format!("ok, {blocks} play block(s), wait {waited:.1}s"))
        });
    st.script_error = result.is_err();
    st.script_console = result.unwrap_or_else(|e| e);
    c.seen = st.script_console.clone();
    c.push(now, st.script_error, c.seen.clone());
}

const GUTTER: f32 = 52.0;
const CODE_SIZE: f32 = 16.0;

/// The code view: gutter, current and error line bars, indent guides and a
/// status line. Everything is painted from the text's own rows, so it all
/// stays aligned.
fn editor(ui: &mut egui::Ui, st: &mut EditorState, height: f32) {
    let id = egui::Id::unique("ae_code");
    let editing = st.is_editing();
    let problem = ainsoft_script::parse(&st.scene.script).err();
    let bad_line = problem.as_ref().map(|e| e.line);
    let font = FontId::monospace(CODE_SIZE);
    let mut position = (1, 1);
    let mut cursor_at = None;
    ScrollArea::vertical()
        .id_salt("code")
        .max_height(height)
        .min_scrolled_height(height)
        .auto_shrink(false)
        .show(ui, |ui| {
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 0.0;
                // Painted first, so the bars sit behind the text.
                let behind = ui.painter().add(egui::Shape::Noop);
                let (gutter, _) =
                    ui.allocate_exact_size(vec2(GUTTER, height), egui::Sense::hover());
                ui.add_space(10.0);
                let before = st.scene.script.len();
                // No wrapping: one row is one line.
                let output = TextEdit::multiline(&mut st.scene.script)
                    .id(id)
                    .font(font.clone())
                    .frame(egui::Frame::NONE)
                    .layouter(&mut |ui, text, width| {
                        let mut job = highlight(text.as_str());
                        job.wrap.max_width = width;
                        ui.fonts_mut(|f| f.layout_job(job))
                    })
                    .desired_width((ui.available_width() - GUTTER - 10.0).max(200.0))
                    .interactive(editing)
                    .show(ui);
                // Long-press / right-click menu, like Android text fields.
                let range = output.cursor_range.map(|r| {
                    let a = r.primary.index.0.min(r.secondary.index.0);
                    let b = r.primary.index.0.max(r.secondary.index.0);
                    (a, b)
                });
                output.response.context_menu(|ui| {
                    let clip_id = egui::Id::unique("ae_clip");
                    let mut clip: String = ui.data_mut(|d| d.get_temp(clip_id)).unwrap_or_default();
                    let selected = |text: &str| -> String {
                        match range {
                            Some((a, b)) if b > a => text.chars().skip(a).take(b - a).collect(),
                            _ => text.to_string(),
                        }
                    };
                    if ui.button("Cut").clicked() {
                        clip = selected(&st.scene.script);
                        ui.ctx().copy_text(clip.clone());
                        if let Some((a, b)) = range {
                            if b > a {
                                let head: String = st.scene.script.chars().take(a).collect();
                                let tail: String = st.scene.script.chars().skip(b).collect();
                                st.scene.script = format!("{head}{tail}");
                            }
                        }
                        ui.close();
                    }
                    if ui.button("Copy").clicked() {
                        clip = selected(&st.scene.script);
                        ui.ctx().copy_text(clip.clone());
                        ui.close();
                    }
                    if ui
                        .add_enabled(!clip.is_empty(), egui::Button::new("Paste"))
                        .clicked()
                    {
                        let at = range.map(|(_, b)| b).unwrap_or(usize::MAX);
                        let head: String = st.scene.script.chars().take(at).collect();
                        let tail: String = st.scene.script.chars().skip(at).collect();
                        st.scene.script = format!("{head}{clip}{tail}");
                        ui.close();
                    }
                    if ui.button("Select all").clicked() {
                        if let Some(mut state) = egui::TextEdit::load_state(ui.ctx(), id) {
                            let end = egui::text::CCursor::new(st.scene.script.chars().count());
                            state
                                .cursor
                                .set_char_range(Some(egui::text::CCursorRange::two(
                                    egui::text::CCursor::new(0),
                                    end,
                                )));
                            state.store(ui.ctx(), id);
                        }
                        ui.close();
                    }
                    ui.data_mut(|d| d.insert_temp(clip_id, clip));
                });
                let focused = output.response.has_focus();
                let cursor = output.cursor_range.map(|r| r.primary.index.0);
                cursor_at = cursor;
                if let Some(at) = cursor {
                    let head: String = st.scene.script.chars().take(at).collect();
                    let line = head.matches('\n').count() + 1;
                    let column = head.chars().rev().take_while(|c| *c != '\n').count() + 1;
                    position = (line, column);
                }

                let clip = ui.clip_rect();
                let painter = ui.painter();
                let top = output.galley_pos.y;
                let left = output.galley_pos.x;
                let char_width = painter
                    .layout_no_wrap(" ".into(), font.clone(), theme::TEXT)
                    .size()
                    .x;
                let mut shapes = vec![egui::Shape::rect_filled(
                    egui::Rect::from_x_y_ranges(gutter.x_range(), clip.y_range()),
                    6.0,
                    theme::BG,
                )];
                for (index, (row, text)) in output
                    .galley
                    .rows
                    .iter()
                    .zip(st.scene.script.split('\n'))
                    .enumerate()
                {
                    let number = index + 1;
                    let y = row.rect().translate(vec2(0.0, top)).y_range();
                    let band = egui::Rect::from_x_y_ranges(gutter.left()..=clip.right(), y);
                    let current = focused && number == position.0;
                    let color = if Some(number) == bad_line {
                        shapes.push(egui::Shape::rect_filled(band, 4.0, RED.gamma_multiply(0.2)));
                        let mark =
                            egui::Rect::from_x_y_ranges(gutter.left()..=gutter.left() + 3.0, y);
                        shapes.push(egui::Shape::rect_filled(mark, 1.0, RED));
                        if let Some(problem) = &problem {
                            let (column, length) = problem.span(&st.scene.script);
                            let x = left + (column - 1) as f32 * char_width;
                            shapes.push(egui::Shape::line_segment(
                                [
                                    egui::pos2(x, y.max - 2.0),
                                    egui::pos2(x + length as f32 * char_width, y.max - 2.0),
                                ],
                                egui::Stroke::new(2.0, RED),
                            ));
                        }
                        RED
                    } else if current {
                        let tint = theme::ACCENT.gamma_multiply(0.14);
                        shapes.push(egui::Shape::rect_filled(band, 4.0, tint));
                        theme::TEXT
                    } else {
                        theme::MUTED
                    };
                    painter.text(
                        egui::pos2(gutter.right() - 10.0, y.center()),
                        egui::Align2::RIGHT_CENTER,
                        number,
                        FontId::monospace(13.0),
                        color,
                    );
                    // One guide for each indent step.
                    let indent = text.chars().take_while(|c| *c == ' ').count();
                    for step in 0..indent / 4 {
                        let x = left + (step * 4) as f32 * char_width + 2.0;
                        shapes.push(egui::Shape::vline(
                            x,
                            y,
                            egui::Stroke::new(1.0, theme::LINE),
                        ));
                    }
                }
                painter.set(behind, egui::Shape::Vec(shapes));

                if st.scene.script.len() == before + 1 {
                    if let Some(at) = cursor {
                        let next = auto_indent(&mut st.scene.script, at);
                        if next != at {
                            let mut state = output.state;
                            let end = egui::text::CCursor::new(next);
                            state
                                .cursor
                                .set_char_range(Some(egui::text::CCursorRange::one(end)));
                            state.store(ui.ctx(), id);
                        }
                    }
                }
            });
        });
    if editing {
        if let Some(at) = cursor_at {
            let typed = script_tools::prefix(&st.scene.script, at).to_string();
            let objects: Vec<String> = st.scene.nodes().iter().map(|n| n.name.clone()).collect();
            let found = script_tools::completions(&typed, &objects);
            if !found.is_empty() {
                ui.horizontal(|ui| {
                    for word in found {
                        if ui.button(&word).clicked() {
                            let next = script_tools::insert(
                                &mut st.scene.script,
                                at,
                                typed.chars().count(),
                                &word,
                            );
                            if let Some(mut state) = egui::TextEdit::load_state(ui.ctx(), id) {
                                let end = egui::text::CCursor::new(next);
                                state
                                    .cursor
                                    .set_char_range(Some(egui::text::CCursorRange::one(end)));
                                state.store(ui.ctx(), id);
                            }
                        }
                    }
                });
            }
        }
    }
    ui.separator();
    ui.horizontal(|ui| {
        if ui.button("Format").clicked() {
            st.scene.script = script_tools::format_script(&st.scene.script);
        }
        match &problem {
            Some(error) => ui.label(RichText::new(error.to_string()).size(13.0).color(RED)),
            None => ui.label(RichText::new("No problems").size(13.0).color(theme::GREEN)),
        };
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let text = format!("Ln {}, Col {}", position.0, position.1);
            ui.label(RichText::new(text).size(12.0).color(theme::MUTED));
        });
    });
}

/// Called after Enter: keeps the previous line's indent, one step deeper
/// after a `:`. Positions count characters.
fn auto_indent(text: &mut String, cursor: usize) -> usize {
    let at = text
        .char_indices()
        .nth(cursor)
        .map_or(text.len(), |(i, _)| i);
    let Some(head) = text[..at].strip_suffix('\n') else {
        return cursor;
    };
    let previous = head.rsplit('\n').next().unwrap_or("");
    let mut indent: String = previous
        .chars()
        .take_while(|c| *c == ' ' || *c == '\t')
        .collect();
    if previous.trim_end().ends_with(':') {
        indent.push_str("    ");
    }
    text.insert_str(at, &indent);
    cursor + indent.chars().count()
}

fn word_color(word: &str, rest: &str) -> Color32 {
    match word {
        "node" | "on" | "every" | "if" | "elif" | "else" | "repeat" | "forever" | "while"
        | "for" | "in" | "break" | "continue" | "return" | "let" | "function" | "and" | "or"
        | "not" | "after" | "match" | "case" | "stop" => Color32::from_rgb(192, 132, 252),
        "start" | "tap" | "collide" | "key" | "button" | "message" => theme::ACCENT,
        "self" | "ui" | "say" | "jump" | "push" | "move" | "spin" | "wait" | "glide" | "over" => {
            Color32::from_rgb(96, 165, 250)
        }
        "up" | "down" | "left" | "right" | "forward" | "back" => Color32::from_rgb(94, 234, 212),
        "breakpoint" | "bp" => RED,
        "true" | "false" => Color32::from_rgb(251, 146, 60),
        w if w.starts_with(|c: char| c.is_ascii_digit()) => Color32::from_rgb(251, 146, 60),
        _ if rest.starts_with('(') => Color32::from_rgb(250, 204, 21),
        _ => theme::TEXT,
    }
}

/// AE syntax colors.
fn highlight(text: &str) -> egui::text::LayoutJob {
    let mut job = egui::text::LayoutJob::default();
    let format = |color| {
        let mut format = egui::TextFormat::simple(FontId::monospace(CODE_SIZE), color);
        format.line_height = Some(CODE_SIZE * 1.5);
        format
    };
    for line in text.split_inclusive('\n') {
        // On a `say` line, `#1` is text, as in the interpreter.
        let say = line.trim_start().starts_with("say ");
        let mut rest = line;
        while let Some(first) = rest.chars().next() {
            let comment =
                first == '#' && (!say || rest[1..].chars().next().is_none_or(char::is_whitespace));
            let (end, color) = if comment {
                (rest.len(), theme::MUTED)
            } else if first == '"' {
                let end = rest[1..].find('"').map_or(rest.len(), |i| i + 2);
                (end, Color32::from_rgb(134, 239, 172))
            } else if first.is_alphanumeric() || first == '_' {
                let end = rest
                    .find(|c: char| !(c.is_alphanumeric() || c == '_'))
                    .unwrap_or(rest.len());
                (end, word_color(&rest[..end], &rest[end..]))
            } else {
                (first.len_utf8(), theme::TEXT_SOFT)
            };
            job.append(&rest[..end], 0.0, format(color));
            rest = &rest[end..];
        }
    }
    job
}

fn blocks_view(ui: &mut egui::Ui, st: &mut EditorState, height: f32) {
    use ainsoft_script::blocks::{
        from_script, insert_action, move_block, remove, to_script, Block, PALETTE,
    };
    ScrollArea::vertical()
        .id_salt("blocks")
        .max_height(height)
        .min_scrolled_height(height)
        .auto_shrink(false)
        .show(ui, |ui| {
            let mut blocks = from_script(&st.scene.script);
            let mut changed = false;
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new("Add:").color(theme::MUTED));
                for (label, text) in PALETTE {
                    if ui.button(label).clicked() {
                        let at = blocks.len().saturating_sub(1);
                        insert_action(&mut blocks, at, text);
                        changed = true;
                    }
                }
            });
            ui.add_space(8.0);
            for index in 0..blocks.len() {
                let placed = blocks[index].clone();
                let (kind, color) = match placed.block {
                    Block::Event(_) => ("EVENT", theme::ACCENT),
                    Block::Logic(_) => ("LOGIC", Color32::from_rgb(192, 132, 252)),
                    Block::Action(_) => ("ACTION", Color32::from_rgb(80, 170, 255)),
                    Block::Code(_) => ("CODE", theme::MUTED),
                };
                let paused = st.debug_line() == Some(placed.line);
                ui.horizontal(|ui| {
                    let indent = placed.depth as f32 * 28.0;
                    ui.add_space(indent);
                    let card_width = (ui.available_width() - 150.0).max(220.0);
                    egui::Frame::new()
                        .fill(theme::PANEL_2)
                        .stroke(egui::Stroke::new(
                            if paused { 2.0 } else { 1.0 },
                            if paused { theme::ACCENT } else { theme::LINE },
                        ))
                        .corner_radius(10.0)
                        .inner_margin(10.0)
                        .show(ui, |ui| {
                            ui.set_width(card_width);
                            ui.label(RichText::new(kind).size(11.0).strong().color(color));
                            ui.label(
                                RichText::new(placed.block.label()).font(FontId::monospace(14.0)),
                            );
                        });
                    if ui.button("+").clicked() {
                        insert_action(&mut blocks, index, "say hi");
                        changed = true;
                    }
                    if ui.button("↑").clicked() {
                        move_block(&mut blocks, index, false);
                        changed = true;
                    }
                    if ui.button("↓").clicked() {
                        move_block(&mut blocks, index, true);
                        changed = true;
                    }
                    if ui.button("✕").clicked() {
                        remove(&mut blocks, index);
                        changed = true;
                    }
                });
                ui.add_space(8.0);
                if changed {
                    break;
                }
            }
            if changed {
                st.scene.script = to_script(&blocks);
            }
        });
}

#[cfg(test)]
mod tests {
    #[test]
    fn enter_after_a_colon_indents() {
        let mut text = "on start:\n".to_string();
        assert_eq!(super::auto_indent(&mut text, 10), 14);
        assert_eq!(text, "on start:\n    ");
    }
}
