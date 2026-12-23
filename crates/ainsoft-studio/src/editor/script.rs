//! Script workspace: AE code editor, plus a console with problems and commands.

use egui::{vec2, Color32, FontId, RichText, ScrollArea, TextEdit};

use super::{script_tools as tools, theme, EditorState};

const RED: Color32 = Color32::from_rgb(240, 82, 107);
const SYMBOLS: [&str; 10] = [":", "\"", "(", ")", "=", "+", "-", "<", ">", "#"];

/// A toolbar press, applied to the text at the cursor.
enum Edit {
    Insert(usize, String),
    Block(&'static str),
    Indent(bool),
    Comment,
}

fn key(ui: &mut egui::Ui, label: &str) -> bool {
    ui.add(egui::Button::new(label).min_size(vec2(36.0, 32.0)))
        .clicked()
}

/// The code editor with its toolbar, key row and live error line.
fn editor(ui: &mut egui::Ui, st: &mut EditorState, height: f32) {
    let id = egui::Id::unique("ae_code");
    let size_id = egui::Id::unique("ae_font_size");
    let mut size: f32 = ui.data_mut(|d| d.get_temp(size_id)).unwrap_or(15.0);
    let editing = st.is_editing();
    let state = egui::text_edit::TextEditState::load(ui.ctx(), id);
    let cursor = state
        .and_then(|s| s.cursor.char_range())
        .map_or(st.scene.script.chars().count(), |r| r.primary.index.0)
        .min(st.scene.script.chars().count());
    let objects: Vec<String> = st.scene.nodes().iter().map(|n| n.name.clone()).collect();
    let word = tools::prefix(&st.scene.script, cursor).to_string();
    let mut edit = None;

    ui.add_enabled_ui(editing, |ui| {
        ui.horizontal(|ui| {
            ui.menu_button("+ Snippet", |ui| {
                for (name, code) in tools::SNIPPETS {
                    if ui.button(name).clicked() {
                        edit = Some(Edit::Block(code));
                        ui.close();
                    }
                }
            });
            if key(ui, "Comment") {
                edit = Some(Edit::Comment);
            }
            if key(ui, "A-") {
                size = (size - 1.0).max(12.0);
            }
            if key(ui, "A+") {
                size = (size + 1.0).min(24.0);
            }
        });
        ScrollArea::horizontal().id_salt("keys").show(ui, |ui| {
            ui.horizontal(|ui| {
                // Suggestions come first so they are always in reach.
                for found in tools::completions(&word, &objects) {
                    let button = egui::Button::new(RichText::new(&found).color(theme::ACCENT));
                    if ui.add(button.min_size(vec2(36.0, 32.0))).clicked() {
                        edit = Some(Edit::Insert(word.chars().count(), found));
                    }
                }
                if key(ui, "Tab") {
                    edit = Some(Edit::Indent(false));
                }
                if key(ui, "Untab") {
                    edit = Some(Edit::Indent(true));
                }
                for symbol in SYMBOLS {
                    if key(ui, symbol) {
                        edit = Some(Edit::Insert(0, symbol.to_string()));
                    }
                }
            });
        });
    });
    ui.data_mut(|d| d.insert_temp(size_id, size));

    if let Some(edit) = edit {
        let text = &mut st.scene.script;
        let at = match edit {
            Edit::Insert(back, add) => tools::insert(text, cursor, back, &add),
            Edit::Block(code) => tools::insert_block(text, cursor, code),
            Edit::Indent(out) => tools::indent_line(text, cursor, out),
            Edit::Comment => tools::toggle_comment(text, cursor),
        };
        set_cursor(ui.ctx(), id, at);
    }
    ui.separator();

    let problem = ainsoft_script::parse(&st.scene.script).err();
    let bad_line = problem.as_ref().map(|e| e.line);
    let font = FontId::monospace(size);
    ScrollArea::both()
        .id_salt("code")
        .max_height(height)
        .min_scrolled_height(height)
        .auto_shrink(false)
        .show(ui, |ui| {
            ui.horizontal_top(|ui| {
                let lines = st.scene.script.split('\n').count();
                let mut numbers = egui::text::LayoutJob::default();
                for n in 1..=lines {
                    let color = if Some(n) == bad_line {
                        RED
                    } else {
                        theme::MUTED
                    };
                    let end = if n < lines { "\n" } else { "" };
                    numbers.append(
                        &format!("{n:>3}{end}"),
                        0.0,
                        egui::TextFormat::simple(font.clone(), color),
                    );
                }
                ui.label(numbers);
                let before = st.scene.script.len();
                // No wrapping, so line numbers stay beside their lines.
                let output = TextEdit::multiline(&mut st.scene.script)
                    .id(id)
                    .font(font.clone())
                    .frame(egui::Frame::NONE)
                    .layouter(&mut |ui, text, _| {
                        let job = highlight(text.as_str(), size, bad_line);
                        ui.fonts_mut(|f| f.layout_job(job))
                    })
                    .desired_width(f32::INFINITY)
                    .interactive(editing)
                    .show(ui);
                if st.scene.script.len() == before + 1 {
                    if let Some(range) = output.cursor_range {
                        let at = range.primary.index.0;
                        let next = tools::auto_indent(&mut st.scene.script, at);
                        if next != at {
                            set_cursor(ui.ctx(), id, next);
                        }
                    }
                }
            });
        });
    if let Some(error) = problem {
        ui.label(RichText::new(error.to_string()).color(RED).size(13.0));
    }
}

fn set_cursor(ctx: &egui::Context, id: egui::Id, at: usize) {
    let mut state = egui::text_edit::TextEditState::load(ctx, id).unwrap_or_default();
    let cursor = egui::text::CCursor::new(at);
    state
        .cursor
        .set_char_range(Some(egui::text::CCursorRange::one(cursor)));
    state.store(ctx, id);
    ctx.memory_mut(|m| m.request_focus(id));
}

#[derive(Clone, Default)]
struct Console {
    log: Vec<(f64, bool, String)>,
    seen: String,
    tab: u8,
    errors_only: bool,
    search: String,
    command: String,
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

            let console_height = if st.show_console { 230.0 } else { 0.0 };
            let height = (ui.available_height() - console_height - 190.0).max(120.0);
            card().show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new("</>").color(theme::ACCENT).strong());
                    ui.label(RichText::new("main.ae").size(15.0).strong());
                    let count = format!("{} lines", st.scene.script.split('\n').count());
                    ui.label(RichText::new(count).size(12.0).color(theme::MUTED));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let run = egui::Button::new(RichText::new("Run").color(Color32::WHITE))
                            .fill(theme::ACCENT)
                            .min_size(vec2(88.0, 32.0));
                        if ui.add(run).clicked() {
                            run_check(st, &mut c, now);
                        }
                    });
                });
                editor(ui, st, height);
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
        let label = format!("Problems ({})", usize::from(problem.is_some()));
        ui.selectable_value(&mut c.tab, 1, label);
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
        .max_height(120.0)
        .min_scrolled_height(120.0)
        .auto_shrink(false)
        .stick_to_bottom(true)
        .show(ui, |ui| {
            let mono = |s: String, color: Color32| {
                RichText::new(s).font(FontId::monospace(13.0)).color(color)
            };
            if c.tab == 1 {
                match &problem {
                    Some(p) => ui.label(mono(p.clone(), RED)),
                    None => ui.label(mono("No problems found".into(), theme::MUTED)),
                };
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

/// Simple AE syntax colors.
fn highlight(text: &str, size: f32, bad_line: Option<usize>) -> egui::text::LayoutJob {
    let mut job = egui::text::LayoutJob::default();
    let font = FontId::monospace(size);
    for (index, line) in text.split_inclusive('\n').enumerate() {
        let first = job.sections.len();
        if line.trim_start().starts_with('#') {
            job.append(
                line,
                0.0,
                egui::TextFormat::simple(font.clone(), theme::MUTED),
            );
        }
        let mut rest = if line.trim_start().starts_with('#') {
            ""
        } else {
            line
        };
        while !rest.is_empty() {
            let (word, tail) = match rest.find(|c: char| !(c.is_alphanumeric() || c == '_')) {
                Some(0) => rest.split_at(rest.chars().next().map_or(1, |c| c.len_utf8())),
                Some(i) => rest.split_at(i),
                None => (rest, ""),
            };
            let color = match word {
                "node" | "on" | "every" | "if" | "else" | "repeat" | "when" | "start" | "tap"
                | "collide" | "key" | "elif" | "while" | "for" | "in" | "break" | "continue"
                | "return" | "let" | "function" | "and" | "or" | "not" | "true" | "false" => {
                    theme::ACCENT
                }
                "self" | "ui" | "say" | "jump" | "push" | "move" | "spin" | "wait" => {
                    Color32::from_rgb(96, 165, 250)
                }
                w if w.chars().all(|c| c.is_ascii_digit() || c == '.') => {
                    Color32::from_rgb(74, 222, 128)
                }
                _ => theme::TEXT,
            };
            job.append(word, 0.0, egui::TextFormat::simple(font.clone(), color));
            rest = tail;
        }
        if Some(index + 1) == bad_line {
            for section in &mut job.sections[first..] {
                section.format.background = RED.gamma_multiply(0.25);
            }
        }
    }
    job
}
