//! Script workspace: AE code editor, plus a console with problems and commands.

use egui::{vec2, Color32, FontId, RichText, ScrollArea, TextEdit};

use crate::clipboard;

use super::icons::Icon;
use super::widgets::{icon_button, Pill, PillStyle, Tone};
use super::{script_tools, theme, EditorState};

#[derive(Clone, Default)]
struct Console {
    log: Vec<(f64, bool, String)>,
    seen: String,
    tab: u8,
    errors_only: bool,
    search: String,
    command: String,
    blocks: bool,
    /// Height of the log, set by dragging the console's top edge.
    height: Option<f32>,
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
        .inner_margin(8.0)
}

const GAP: f32 = 8.0;
const LOG_DEFAULT: f32 = 56.0;
/// Card margins, drag handle and tab row.
const CONSOLE_CLOSED: f32 = 76.0;
/// The above plus the command line.
const CONSOLE_CHROME: f32 = 122.0;
/// Space the code card always keeps.
const CODE_MIN: f32 = 200.0;

/// Log height and total console height that fit in `available`.
/// A log height of zero means only the tabs show.
fn console_size(wanted: f32, available: f32, typing: bool) -> (f32, f32) {
    let room = (available - CODE_MIN - CONSOLE_CHROME - GAP).max(0.0);
    let log = if typing { 0.0 } else { wanted.min(room) };
    if log < 20.0 {
        (0.0, CONSOLE_CLOSED)
    } else {
        (log, CONSOLE_CHROME + log)
    }
}

pub(crate) fn show(ui: &mut egui::Ui, st: &mut EditorState) {
    egui::CentralPanel::default()
        .frame(egui::Frame::new().fill(theme::BG).inner_margin(GAP))
        .show(ui, |ui| {
            let id = egui::Id::unique("ae_console");
            let assist_id = egui::Id::unique("ae_assist");
            let mut c: Console = ui.data_mut(|d| d.get_temp(id)).unwrap_or_default();
            let mut assist: Assist = ui.data_mut(|d| d.get_temp(assist_id)).unwrap_or_default();
            let now = ui.input(|i| i.time);
            // Pick up messages written by other parts of the editor.
            if c.seen != st.script_console {
                c.seen = st.script_console.clone();
                c.push(now, st.script_error, c.seen.clone());
            }

            let full = ui.available_rect_before_wrap();
            // The console folds away while typing, to leave room for the
            // code above the on-screen keyboard.
            let typing =
                ui.memory(|m| m.has_focus(egui::Id::unique("ae_code"))) || assist.pending.is_some();
            let wanted = c.height.unwrap_or(LOG_DEFAULT);
            let (log, console_height) = if st.show_console {
                console_size(wanted, full.height(), typing)
            } else {
                (0.0, -GAP)
            };
            let split = full.bottom() - console_height;
            let code_rect =
                egui::Rect::from_min_max(full.min, egui::pos2(full.right(), split - GAP));

            ui.scope_builder(egui::UiBuilder::new().max_rect(code_rect), |ui| {
                card().show(ui, |ui| {
                    header(ui, st, &mut c, &mut assist, now);
                    ui.separator();
                    let height = ui.available_height();
                    if c.blocks {
                        blocks_view(ui, st, height);
                    } else {
                        editor(ui, st, &mut assist, height);
                    }
                });
            });
            if st.show_console {
                let rect = egui::Rect::from_min_max(egui::pos2(full.left(), split), full.max);
                ui.scope_builder(egui::UiBuilder::new().max_rect(rect), |ui| {
                    card().show(ui, |ui| console(ui, st, &mut c, log, now));
                });
            }
            ui.data_mut(|d| {
                d.insert_temp(id, c);
                d.insert_temp(assist_id, assist);
            });
        });
}

/// File name, view switch and the script-wide actions.
fn header(ui: &mut egui::Ui, st: &mut EditorState, c: &mut Console, assist: &mut Assist, now: f64) {
    ui.horizontal(|ui| {
        let tab = Pill::new("main.ae")
            .icon(Icon::File)
            .style(PillStyle::Outlined)
            .show(ui);
        ui.painter().hline(
            tab.rect.shrink(8.0).x_range(),
            tab.rect.bottom() - 1.5,
            egui::Stroke::new(2.0, theme::ACCENT),
        );
        ui.add_space(6.0);
        for (label, icon, blocks) in [("Code", Icon::Code, false), ("Blocks", Icon::Layers, true)] {
            let pill = Pill::new(label)
                .icon(icon)
                .style(PillStyle::Tab)
                .selected(c.blocks == blocks);
            if pill.show(ui).clicked() {
                c.blocks = blocks;
            }
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let ok = ainsoft_script::parse(&st.scene.script).is_ok();
            if compile_button(ui, ok).clicked() {
                run_check(st, c, now);
            }
            if c.blocks || !st.is_editing() {
                return;
            }
            let find = Pill::new("Find").icon(Icon::Search).selected(assist.find);
            if find.show(ui).clicked() {
                assist.find = !assist.find;
            }
            if Pill::new("Snippets").icon(Icon::Plus).show(ui).clicked() {
                assist.snippets = true;
            }
            if Pill::new("Format").icon(Icon::Sliders).show(ui).clicked() {
                st.scene.script = script_tools::format_script(&st.scene.script);
            }
        });
    });
}

fn compile_button(ui: &mut egui::Ui, ok: bool) -> egui::Response {
    let (fill, edge, icon) = if ok {
        (theme::GREEN_BG, theme::GREEN_EDGE, Icon::Check)
    } else {
        (theme::RED_BG, theme::RED_EDGE, Icon::Close)
    };
    let (rect, response) = ui.allocate_exact_size(vec2(112.0, 34.0), egui::Sense::click());
    let painter = ui.painter();
    painter.rect_filled(rect, 9.0, fill);
    painter.rect_stroke(
        rect,
        9.0,
        egui::Stroke::new(1.0, edge),
        egui::StrokeKind::Inside,
    );
    icon.paint(
        painter,
        egui::pos2(rect.left() + 21.0, rect.center().y),
        17.0,
        Color32::WHITE,
    );
    painter.text(
        egui::pos2(rect.left() + 38.0, rect.center().y),
        egui::Align2::LEFT_CENTER,
        "Compile",
        FontId::proportional(15.0),
        Color32::WHITE,
    );
    response
}

fn console(ui: &mut egui::Ui, st: &mut EditorState, c: &mut Console, log: f32, now: f64) {
    let (bar, handle) = ui.allocate_exact_size(
        vec2(ui.available_width(), 14.0),
        egui::Sense::click_and_drag(),
    );
    let handle = handle.on_hover_cursor(egui::CursorIcon::ResizeVertical);
    let grip = if handle.dragged() || handle.hovered() {
        theme::ACCENT
    } else {
        theme::LINE_2
    };
    ui.painter().rect_filled(
        egui::Rect::from_center_size(bar.center(), vec2(64.0, 5.0)),
        3.0,
        grip,
    );
    if handle.drag_started() {
        c.height = Some(log);
    }
    if handle.dragged() {
        let height = c.height.unwrap_or(log) - handle.drag_delta().y;
        c.height = Some(height.clamp(0.0, 600.0));
    }
    let problem = ainsoft_script::parse(&st.scene.script)
        .err()
        .map(|e| e.to_string());
    ui.horizontal(|ui| {
        let dot = if problem.is_some() || st.script_error {
            theme::RED
        } else {
            theme::GREEN
        };
        let (rect, _) = ui.allocate_exact_size(vec2(10.0, 10.0), egui::Sense::hover());
        ui.painter().circle_filled(rect.center(), 4.0, dot);
        ui.selectable_value(&mut c.tab, 0, "Output");
        let warnings = ainsoft_script::warnings(&st.scene.script);
        let label = format!(
            "Problems ({})",
            usize::from(problem.is_some()) + warnings.len()
        );
        ui.selectable_value(&mut c.tab, 1, label);
        ui.selectable_value(&mut c.tab, 2, "Variables");
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let size = vec2(34.0, 34.0);
            let fold = if log > 0.0 {
                Icon::ChevDown
            } else {
                Icon::ArrowUp
            };
            if icon_button(ui, fold, size, Tone::Plain, false, true).clicked() {
                c.height = Some(if log > 0.0 { 0.0 } else { 120.0 });
            }
            if icon_button(ui, Icon::Trash, size, Tone::Plain, false, true).clicked() {
                c.log.clear();
            }
            if icon_button(ui, Icon::Duplicate, size, Tone::Plain, false, true).clicked() {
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
    if log <= 0.0 {
        return;
    }
    ScrollArea::vertical()
        .id_salt("log")
        .max_height(log)
        .min_scrolled_height(log)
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
                    ui.label(mono(p.clone(), theme::RED));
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
                let color = if *error { theme::RED } else { theme::TEXT_SOFT };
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

/// A key bar or popup tap. It runs on the next frame, after the tap has
/// finished, so the code field can take focus back.
#[derive(Clone)]
enum Act {
    Undo,
    Redo,
    Indent,
    Outdent,
    Comment,
    Pair(&'static str, &'static str),
    Insert(&'static str),
    Snippet(&'static str),
    Accept(String),
    All,
    Copy,
    Cut,
    Paste,
    CopyAll,
    Line,
}

/// Editor helpers kept between frames.
#[derive(Clone, Default)]
struct Assist {
    pending: Option<Act>,
    words: Vec<String>,
    pick: usize,
    /// Cursor position the completion popup was opened at.
    open_at: Option<usize>,
    find: bool,
    query: String,
    hit: usize,
    jump: bool,
    /// Word picked by a long press, while the finger is still down.
    anchor: Option<(usize, usize)>,
    /// The floating selection bar is showing.
    bar: bool,
    /// The selection as of the last frame the code field had focus. egui
    /// drops it as soon as a button takes focus, so actions restore it.
    range: (usize, usize),
    snippets: bool,
    chosen: usize,
    goto: Option<usize>,
}

fn selection(ctx: &egui::Context, id: egui::Id, length: usize) -> (usize, usize) {
    TextEdit::load_state(ctx, id)
        .and_then(|s| s.cursor.char_range())
        .map_or((length, length), |r| {
            let (a, b) = (r.primary.index.0, r.secondary.index.0);
            (a.min(b).min(length), a.max(b).min(length))
        })
}

fn select(ctx: &egui::Context, id: egui::Id, from: usize, to: usize) {
    let mut state = TextEdit::load_state(ctx, id).unwrap_or_default();
    state
        .cursor
        .set_char_range(Some(egui::text::CCursorRange::two(
            egui::text::CCursor::new(from),
            egui::text::CCursor::new(to),
        )));
    state.store(ctx, id);
}

/// Replaces the characters `from..to`.
fn splice(text: &mut String, from: usize, to: usize, add: &str) {
    let head: String = text.chars().take(from).collect();
    let tail: String = text.chars().skip(to).collect();
    *text = format!("{head}{add}{tail}");
}

/// The cursor's whole line, with its newline.
fn line_range(text: &str, at: usize) -> (usize, usize) {
    let mut from = 0;
    for line in text.split_inclusive('\n') {
        let end = from + line.chars().count();
        if at < end || !line.ends_with('\n') {
            return (from, end);
        }
        from = end;
    }
    (at, at)
}

/// Where `query` starts in `text`, in characters, ignoring ASCII case.
fn find_all(text: &str, query: &str) -> Vec<usize> {
    let fold = |s: &str| -> Vec<char> { s.chars().map(|c| c.to_ascii_lowercase()).collect() };
    let (text, query) = (fold(text), fold(query));
    if query.is_empty() {
        return Vec::new();
    }
    text.windows(query.len())
        .enumerate()
        .filter(|(_, w)| *w == query.as_slice())
        .map(|(i, _)| i)
        .collect()
}

fn apply(ctx: &egui::Context, st: &mut EditorState, id: egui::Id, act: Act, range: (usize, usize)) {
    ctx.memory_mut(|m| m.request_focus(id));
    let script = &mut st.scene.script;
    let length = script.chars().count();
    let (a, b) = (range.0.min(length), range.1.min(length));
    select(ctx, id, a, b);
    match act {
        // The text field keeps its own history; send it the shortcut.
        Act::Undo | Act::Redo => {
            let key = if matches!(act, Act::Undo) {
                egui::Key::Z
            } else {
                egui::Key::Y
            };
            ctx.input_mut(|i| {
                i.events.push(egui::Event::Key {
                    key,
                    physical_key: None,
                    pressed: true,
                    repeat: false,
                    modifiers: egui::Modifiers::COMMAND,
                })
            });
        }
        Act::Indent | Act::Outdent => {
            let at = script_tools::indent_line(script, b, matches!(act, Act::Outdent));
            select(ctx, id, at, at);
        }
        Act::Comment => {
            let at = script_tools::toggle_comment(script, b);
            select(ctx, id, at, at);
        }
        Act::Pair(open, close) => {
            let inner: String = script.chars().skip(a).take(b - a).collect();
            splice(script, a, b, &format!("{open}{inner}{close}"));
            let start = a + open.chars().count();
            select(ctx, id, start, start + inner.chars().count());
        }
        Act::Insert(add) => {
            splice(script, a, b, add);
            let at = a + add.chars().count();
            select(ctx, id, at, at);
        }
        Act::Snippet(code) => {
            let at = script_tools::insert_block(script, b, code);
            select(ctx, id, at, at);
        }
        Act::Accept(word) => {
            let typed = script_tools::prefix(script, b).chars().count();
            let at = script_tools::insert(script, b, typed, &word);
            select(ctx, id, at, at);
        }
        Act::CopyAll => clipboard::set(ctx, script),
        Act::Line => {
            let (from, to) = line_range(script, a);
            select(ctx, id, from, to);
        }
        Act::All => select(ctx, id, 0, length),
        Act::Copy | Act::Cut => {
            let (from, to) = if a == b {
                line_range(script, a)
            } else {
                (a, b)
            };
            let taken: String = script.chars().skip(from).take(to - from).collect();
            clipboard::set(ctx, &taken);
            if matches!(act, Act::Cut) {
                splice(script, from, to, "");
                select(ctx, id, from, from);
            }
        }
        Act::Paste => {
            let clip = clipboard::get(ctx).replace("\r\n", "\n");
            if clip.is_empty() {
                return;
            }
            splice(script, a, b, &clip);
            let at = a + clip.chars().count();
            select(ctx, id, at, at);
        }
    }
}

/// The row of keys a phone keyboard lacks. It sits above the code, where
/// the on-screen keyboard cannot cover it.
fn key_bar(ui: &mut egui::Ui, assist: &mut Assist, id: egui::Id) {
    ScrollArea::horizontal().id_salt("keys").show(ui, |ui| {
        ui.horizontal(|ui| {
            let mut run = |ui: &mut egui::Ui, act: Act| {
                assist.pending = Some(act);
                ui.memory_mut(|m| m.request_focus(id));
            };
            group(ui, |ui| {
                for (icon, act) in [(Icon::Undo, Act::Undo), (Icon::Redo, Act::Redo)] {
                    let size = vec2(34.0, 34.0);
                    if icon_button(ui, icon, size, Tone::Plain, false, true).clicked() {
                        run(ui, act);
                    }
                }
            });
            group(ui, |ui| {
                for (label, icon, act) in [
                    ("Select all", Icon::Cursor, Act::All),
                    ("Copy", Icon::Duplicate, Act::Copy),
                    ("Cut", Icon::Cut, Act::Cut),
                    ("Paste", Icon::Paste, Act::Paste),
                    ("Copy all", Icon::File, Act::CopyAll),
                ] {
                    if Pill::new(label).icon(icon).show(ui).clicked() {
                        run(ui, act);
                    }
                }
            });
            group(ui, |ui| {
                for (label, act) in [
                    ("Tab", Act::Indent),
                    ("Untab", Act::Outdent),
                    ("( )", Act::Pair("(", ")")),
                    ("{ }", Act::Pair("{", "}")),
                    ("\" \"", Act::Pair("\"", "\"")),
                    ("=", Act::Insert("=")),
                    (":", Act::Insert(":")),
                    ("#", Act::Comment),
                    ("on", Act::Insert("on ")),
                    ("if", Act::Insert("if ")),
                    ("say", Act::Insert("say ")),
                ] {
                    if Pill::new(label).show(ui).clicked() {
                        run(ui, act);
                    }
                }
            });
            if Pill::new("Hide keyboard")
                .icon(Icon::ChevDown)
                .style(PillStyle::Outlined)
                .show(ui)
                .clicked()
            {
                assist.bar = false;
                ui.memory_mut(|m| m.surrender_focus(id));
            }
        });
    });
}

/// A rounded tray that keeps related keys together.
fn group(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui)) {
    egui::Frame::new()
        .fill(theme::BAR_BG)
        .stroke(egui::Stroke::new(1.0, theme::LINE))
        .corner_radius(10.0)
        .inner_margin(3.0)
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 2.0;
                add(ui);
            });
        });
}

fn find_bar(ui: &mut egui::Ui, assist: &mut Assist, script: &str) {
    ui.horizontal(|ui| {
        let field = TextEdit::singleline(&mut assist.query)
            .hint_text("Find in script")
            .desired_width(220.0);
        if ui.add(field).changed() {
            assist.hit = 0;
            assist.jump = true;
        }
        let count = find_all(script, &assist.query).len();
        assist.hit = assist.hit.min(count.saturating_sub(1));
        if ui.button("Prev").clicked() && count > 0 {
            assist.hit = (assist.hit + count - 1) % count;
            assist.jump = true;
        }
        if ui.button("Next").clicked() && count > 0 {
            assist.hit = (assist.hit + 1) % count;
            assist.jump = true;
        }
        let shown = if count == 0 { 0 } else { assist.hit + 1 };
        ui.label(RichText::new(format!("{shown}/{count}")).color(theme::MUTED));
        if icon_button(ui, Icon::Close, vec2(30.0, 30.0), Tone::Plain, false, true).clicked() {
            assist.find = false;
        }
    });
}

/// Hardware keys for the popup and Tab, taken before the text field sees them.
fn popup_keys(ui: &mut egui::Ui, assist: &mut Assist) {
    use egui::{Key, Modifiers};
    let count = assist.words.len();
    if assist.open_at.is_some() && count > 0 {
        ui.input_mut(|i| {
            if i.consume_key(Modifiers::NONE, Key::ArrowDown) {
                assist.pick = (assist.pick + 1) % count;
            }
            if i.consume_key(Modifiers::NONE, Key::ArrowUp) {
                assist.pick = (assist.pick + count - 1) % count;
            }
            if i.consume_key(Modifiers::NONE, Key::Tab)
                || i.consume_key(Modifiers::NONE, Key::Enter)
            {
                let word = assist.words[assist.pick.min(count - 1)].clone();
                assist.pending = Some(Act::Accept(word));
                assist.open_at = None;
            }
            if i.consume_key(Modifiers::NONE, Key::Escape) {
                assist.open_at = None;
            }
        });
    } else if ui.input_mut(|i| i.consume_key(Modifiers::SHIFT, Key::Tab)) {
        assist.pending = Some(Act::Outdent);
    } else if ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Tab)) {
        assist.pending = Some(Act::Indent);
    }
}

fn popup(ctx: &egui::Context, assist: &mut Assist, at: egui::Pos2, objects: &[String]) {
    egui::Area::new(egui::Id::unique("ae_popup"))
        .order(egui::Order::Foreground)
        .fixed_pos(at)
        .constrain(true)
        .show(ctx, |ui| {
            egui::Frame::popup(ui.style()).show(ui, |ui| {
                for (index, word) in assist.words.iter().enumerate() {
                    let kind = if objects.iter().any(|o| o == word.trim_matches('"')) {
                        "object"
                    } else if word.ends_with('(') {
                        "function"
                    } else {
                        "keyword"
                    };
                    ui.horizontal(|ui| {
                        let name = RichText::new(word).font(FontId::monospace(14.0));
                        let row = egui::Button::selectable(index == assist.pick, name)
                            .min_size(vec2(150.0, 28.0));
                        if ui.add(row).clicked() {
                            assist.pending = Some(Act::Accept(word.clone()));
                        }
                        ui.label(RichText::new(kind).size(11.0).color(theme::MUTED));
                    });
                }
            });
        });
}

/// Long press picks a word, dragging on extends it, and a bar with the
/// clipboard actions floats above the selection.
fn touch_select(
    ui: &mut egui::Ui,
    output: &egui::text_edit::TextEditOutput,
    text: &str,
    id: egui::Id,
    assist: &mut Assist,
) {
    let under_finger = ui
        .input(|i| i.pointer.latest_pos())
        .map(|p| output.galley.cursor_from_pos(p - output.galley_pos).index.0);
    if output.response.long_touched() {
        if let Some(at) = under_finger {
            let (from, to) = word_at(text, at);
            assist.anchor = Some((from, to));
            ui.memory_mut(|m| m.request_focus(id));
        }
    }
    if let Some((from, to)) = assist.anchor {
        if let Some(at) = under_finger {
            select(ui.ctx(), id, from.min(at), to.max(at));
        }
        assist.bar = true;
        // Lifting a finger also removes the pointer position, so this
        // cannot depend on knowing where the finger was.
        if !ui.input(|i| i.pointer.any_down()) {
            assist.anchor = None;
        }
        ui.ctx().request_repaint();
    }
    let length = text.chars().count();
    let focused = ui.memory(|m| m.has_focus(id));
    if focused {
        assist.range = selection(ui.ctx(), id, length);
    }
    let (a, b) = (assist.range.0.min(length), assist.range.1.min(length));
    if a == b {
        assist.bar = false;
    } else if focused {
        assist.bar = true;
    }
    if !assist.bar || assist.anchor.is_some() {
        return;
    }
    let start = output.galley.pos_from_cursor(egui::text::CCursor::new(a));
    let mut at = output.galley_pos + start.min.to_vec2() - vec2(0.0, 52.0);
    // Near the first line it would cover the key bar, so go below instead.
    if at.y < ui.clip_rect().top() {
        let end = output.galley.pos_from_cursor(egui::text::CCursor::new(b));
        at.y = output.galley_pos.y + end.max.y + 8.0;
    }
    egui::Area::new(egui::Id::unique("ae_selbar"))
        .order(egui::Order::Foreground)
        .fixed_pos(at)
        .constrain(true)
        .show(ui.ctx(), |ui| {
            egui::Frame::popup(ui.style()).show(ui, |ui| {
                ui.horizontal(|ui| {
                    for (label, act) in [
                        ("Cut", Act::Cut),
                        ("Copy", Act::Copy),
                        ("Paste", Act::Paste),
                        ("Line", Act::Line),
                        ("All", Act::All),
                    ] {
                        let button = egui::Button::new(label).min_size(vec2(52.0, 36.0));
                        if ui.add(button).clicked() {
                            assist.pending = Some(act);
                            ui.ctx().request_repaint();
                        }
                    }
                });
            });
        });
    if !focused && assist.pending.is_none() && ui.input(|i| i.pointer.any_click()) {
        assist.bar = false;
        assist.range = (a, a);
    }
}

/// The word around `at`, or the single character there.
fn word_at(text: &str, at: usize) -> (usize, usize) {
    let chars: Vec<char> = text.chars().collect();
    let word = |c: &char| c.is_alphanumeric() || *c == '_';
    let (mut from, mut to) = (at.min(chars.len()), at.min(chars.len()));
    while from > 0 && word(&chars[from - 1]) {
        from -= 1;
    }
    while to < chars.len() && word(&chars[to]) {
        to += 1;
    }
    if from == to && to < chars.len() {
        to += 1;
    }
    (from, to)
}

/// Every event and function, to jump around a long script.
fn outline(ui: &mut egui::Ui, script: &str, height: f32, id: egui::Id, assist: &mut Assist) {
    ui.allocate_ui(vec2(170.0, height), |ui| {
        ui.vertical(|ui| {
            ui.set_width(170.0);
            ui.label(
                RichText::new("Outline")
                    .size(13.0)
                    .strong()
                    .color(theme::MUTED),
            );
            ScrollArea::vertical()
                .id_salt("outline")
                .max_height(height - 22.0)
                .auto_shrink(false)
                .show(ui, |ui| {
                    let mut from = 0;
                    for (n, line) in script.split('\n').enumerate() {
                        let head = ["on ", "every ", "after ", "function ", "node "];
                        if head.iter().any(|h| line.starts_with(h)) {
                            let name = line.trim_end_matches(':');
                            let button = egui::Button::new(name)
                                .truncate()
                                .min_size(vec2(160.0, 32.0));
                            if ui.add(button).clicked() {
                                select(ui.ctx(), id, from, from);
                                assist.goto = Some(n + 1);
                            }
                        }
                        from += line.chars().count() + 1;
                    }
                });
        });
    });
}

fn category(name: &str) -> &'static str {
    match name {
        "Sound" | "Button" | "UI" => "UI and sound",
        "On tap" | "On key" | "Every" | "After" | "Message" => "Events",
        "Glide" => "Motion",
        _ => "Logic and data",
    }
}

/// A two-pane snippet picker: list on the left, code preview on the right.
fn snippet_browser(ctx: &egui::Context, assist: &mut Assist) {
    if !assist.snippets {
        return;
    }
    let screen = ctx.content_rect().size();
    let size = vec2((screen.x - 48.0).min(620.0), (screen.y - 120.0).min(360.0));
    let modal = egui::Modal::new(egui::Id::unique("ae_snippets")).show(ctx, |ui| {
        ui.set_width(size.x);
        ui.label(RichText::new("Add Snippet").size(16.0).strong());
        ui.separator();
        ui.horizontal_top(|ui| {
            ScrollArea::vertical()
                .id_salt("snippet_list")
                .max_height(size.y)
                .show(ui, |ui| {
                    ui.vertical(|ui| {
                        ui.set_width(180.0);
                        for group in ["Events", "Logic and data", "Motion", "UI and sound"] {
                            ui.label(
                                RichText::new(group)
                                    .size(11.0)
                                    .strong()
                                    .color(theme::ACCENT),
                            );
                            for (index, (name, _)) in script_tools::SNIPPETS.iter().enumerate() {
                                if category(name) != group {
                                    continue;
                                }
                                let row = egui::Button::selectable(index == assist.chosen, *name)
                                    .min_size(vec2(170.0, 34.0));
                                if ui.add(row).clicked() {
                                    assist.chosen = index;
                                }
                            }
                        }
                    });
                });
            ui.separator();
            ui.vertical(|ui| {
                let code = script_tools::SNIPPETS[assist.chosen].1;
                ScrollArea::both()
                    .id_salt("preview")
                    .max_height(size.y - 48.0)
                    .auto_shrink(false)
                    .show(ui, |ui| {
                        ui.label(highlight(code));
                    });
                let insert = egui::Button::new(RichText::new("Insert").color(Color32::WHITE))
                    .fill(theme::TAB_BLUE)
                    .min_size(vec2(120.0, 36.0));
                if ui.add(insert).clicked() {
                    assist.pending = Some(Act::Snippet(code));
                    assist.snippets = false;
                    ui.ctx().request_repaint();
                }
            });
        });
    });
    if modal.should_close() {
        assist.snippets = false;
    }
}

/// The code view: key bar, gutter, current and error line bars, indent
/// guides, completion popup and a status line. Everything is painted from
/// the text's own rows, so it all stays aligned.
fn editor(ui: &mut egui::Ui, st: &mut EditorState, assist: &mut Assist, height: f32) {
    let id = egui::Id::unique("ae_code");
    let editing = st.is_editing();
    // The status line below the code.
    let mut used = 46.0;
    if editing {
        if ui.memory(|m| m.has_focus(id)) {
            popup_keys(ui, assist);
        }
        if let Some(act) = assist.pending.take() {
            assist.open_at = None;
            apply(ui.ctx(), st, id, act, assist.range);
        }
        key_bar(ui, assist, id);
        used += 50.0;
        if assist.find {
            find_bar(ui, assist, &st.scene.script);
            used += 40.0;
        }
    }
    let height = (height - used).max(80.0);
    let hits = if assist.find {
        find_all(&st.scene.script, &assist.query)
    } else {
        Vec::new()
    };
    let query_length = assist.query.chars().count();
    let problem = ainsoft_script::parse(&st.scene.script).err();
    let bad_line = problem.as_ref().map(|e| e.line);
    let font = FontId::monospace(CODE_SIZE);
    let mut position = (1, 1);
    let mut cursor_at = None;
    let mut typed_now = false;
    let mut popup_at = None;
    ui.horizontal_top(|ui| {
        if ui.available_width() > 640.0 {
            outline(ui, &st.scene.script, height, id, assist);
        }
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
                    typed_now = output.response.changed();
                    if editing {
                        touch_select(ui, &output, &st.scene.script, id, assist);
                    }
                    let focused = output.response.has_focus();
                    // The stored cursor keeps the popup in place while it is tapped.
                    let cursor = output
                        .cursor_range
                        .or_else(|| output.state.cursor.char_range())
                        .map(|r| r.primary.index.0);
                    cursor_at = cursor;
                    if let Some(at) = cursor {
                        let head: String = st.scene.script.chars().take(at).collect();
                        let line = head.matches('\n').count() + 1;
                        let column = head.chars().rev().take_while(|c| *c != '\n').count() + 1;
                        position = (line, column);
                    }

                    let clip = ui.clip_rect();
                    let painter = ui.painter().clone();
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
                    let mut line_from = 0;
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
                            shapes.push(egui::Shape::rect_filled(
                                band,
                                4.0,
                                theme::RED.gamma_multiply(0.2),
                            ));
                            let mark =
                                egui::Rect::from_x_y_ranges(gutter.left()..=gutter.left() + 3.0, y);
                            shapes.push(egui::Shape::rect_filled(mark, 1.0, theme::RED));
                            if let Some(problem) = &problem {
                                let (column, length) = problem.span(&st.scene.script);
                                let x = left + (column - 1) as f32 * char_width;
                                shapes.push(egui::Shape::line_segment(
                                    [
                                        egui::pos2(x, y.max - 2.0),
                                        egui::pos2(x + length as f32 * char_width, y.max - 2.0),
                                    ],
                                    egui::Stroke::new(2.0, theme::RED),
                                ));
                                // The message, after the end of the bad line.
                                let end = text.chars().count().max(column + length);
                                painter.text(
                                    egui::pos2(left + (end + 3) as f32 * char_width, y.center()),
                                    egui::Align2::LEFT_CENTER,
                                    &problem.message,
                                    FontId::monospace(12.0),
                                    theme::RED,
                                );
                            }
                            theme::RED
                        } else if current {
                            let tint = theme::ACCENT.gamma_multiply(0.14);
                            shapes.push(egui::Shape::rect_filled(band, 4.0, tint));
                            theme::TEXT
                        } else {
                            theme::MUTED
                        };
                        let line_length = text.chars().count();
                        for (n, &start) in hits.iter().enumerate() {
                            if start < line_from || start > line_from + line_length {
                                continue;
                            }
                            let x = left + (start - line_from) as f32 * char_width;
                            let mark = egui::Rect::from_x_y_ranges(
                                x..=x + query_length as f32 * char_width,
                                y,
                            );
                            let strength = if n == assist.hit { 0.55 } else { 0.22 };
                            let tint = theme::ACCENT.gamma_multiply(strength);
                            shapes.push(egui::Shape::rect_filled(mark, 2.0, tint));
                            if n == assist.hit && assist.jump {
                                ui.scroll_to_rect(mark, Some(egui::Align::Center));
                                select(ui.ctx(), id, start, start + query_length);
                                assist.jump = false;
                            }
                        }
                        line_from += line_length + 1;
                        if assist.goto == Some(number) {
                            ui.scroll_to_rect(band, Some(egui::Align::TOP));
                            assist.goto = None;
                        }
                        if number == position.0 {
                            let x = left + (position.1 - 1) as f32 * char_width;
                            popup_at = Some(egui::pos2(x, y.max + 2.0));
                        }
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
    });
    if editing {
        snippet_browser(ui.ctx(), assist);
        if typed_now {
            assist.open_at = cursor_at;
            assist.pick = 0;
        } else if assist.open_at != cursor_at {
            assist.open_at = None;
        }
        if let Some(at) = assist.open_at {
            let typed = script_tools::prefix(&st.scene.script, at).to_string();
            let objects: Vec<String> = st.scene.nodes().iter().map(|n| n.name.clone()).collect();
            assist.words = script_tools::completions(&typed, &objects);
            if let Some(pos) = popup_at.filter(|_| !assist.words.is_empty()) {
                popup(ui.ctx(), assist, pos, &objects);
            }
        }
    }
    ui.separator();
    ui.horizontal(|ui| {
        let (text, color) = match &problem {
            Some(error) => (error.to_string(), theme::RED),
            None => ("No problems".to_string(), theme::GREEN),
        };
        let (dot, _) = ui.allocate_exact_size(vec2(10.0, 10.0), egui::Sense::hover());
        ui.painter().circle_filled(dot.center(), 4.0, color);
        ui.label(RichText::new(text).size(13.0).color(color));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let text = format!(
                "Line {}, column {}    {} lines    4 spaces",
                position.0,
                position.1,
                st.scene.script.split('\n').count()
            );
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
        "breakpoint" | "bp" => theme::RED,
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
                    // Four buttons, their gaps and the card's own margins.
                    let card_width = (ui.available_width() - 198.0).max(160.0);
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
                    for (icon, tone) in [
                        (Icon::Plus, Tone::Plain),
                        (Icon::ArrowUp, Tone::Plain),
                        (Icon::ArrowDown, Tone::Plain),
                        (Icon::Trash, Tone::Red),
                    ] {
                        let size = vec2(34.0, 34.0);
                        if !icon_button(ui, icon, size, tone, false, true).clicked() {
                            continue;
                        }
                        match icon {
                            Icon::Plus => insert_action(&mut blocks, index, "say hi"),
                            Icon::ArrowUp => move_block(&mut blocks, index, false),
                            Icon::ArrowDown => move_block(&mut blocks, index, true),
                            _ => remove(&mut blocks, index),
                        }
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
    fn console_folds_while_typing_and_leaves_room_for_code() {
        assert_eq!(super::console_size(56.0, 600.0, false), (56.0, 178.0));
        assert_eq!(super::console_size(56.0, 600.0, true), (0.0, 76.0));
        assert_eq!(super::console_size(900.0, 600.0, false).0, 270.0);
        assert_eq!(super::console_size(200.0, 300.0, false), (0.0, 76.0));
    }

    #[test]
    fn long_press_picks_the_whole_word() {
        assert_eq!(super::word_at("say héllo_1 !", 6), (4, 11));
        assert_eq!(super::word_at("a = 1", 2), (2, 3));
        assert_eq!(super::word_at("", 0), (0, 0));
    }

    #[test]
    fn enter_after_a_colon_indents() {
        let mut text = "on start:\n".to_string();
        assert_eq!(super::auto_indent(&mut text, 10), 14);
        assert_eq!(text, "on start:\n    ");
    }

    #[test]
    fn find_and_line_ranges_count_characters() {
        assert_eq!(super::find_all("é Coin coin", "coin"), [2, 7]);
        assert!(super::find_all("say", "").is_empty());
        assert_eq!(super::line_range("é\nsay\n", 3), (2, 6));
    }
}
