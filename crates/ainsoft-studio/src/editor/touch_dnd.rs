//! Desktop-style drag and drop for touch: hold a row, then move.
//!
//! egui finds drop targets by hover, which a lifted finger no longer has,
//! so the last known position is remembered here.

use std::any::Any;

use egui::{DragAndDrop, Id, Pos2, Rect, Ui};

/// Seconds a finger rests on a row before it picks the row up.
const HOLD: f64 = 0.3;
/// Movement before that, in points, means the person is scrolling.
const SLOP: f32 = 10.0;

fn last_id() -> Id {
    Id::unique("dnd_last_pos")
}

/// Call once per frame before any target.
pub(crate) fn track(ctx: &egui::Context) {
    if let Some(pos) = ctx.input(|i| i.pointer.latest_pos()) {
        ctx.data_mut(|d| d.insert_temp(last_id(), pos));
    }
}

/// How long a drag rests on a shut folder before it opens.
const OPEN_AFTER: f64 = 0.6;
/// Distance from a list's edge, in points, that scrolls it during a drag.
const EDGE: f32 = 36.0;

/// Call every frame a drag rests on `id`. True once it has rested long enough.
pub(crate) fn dwell(ctx: &egui::Context, id: Id) -> bool {
    let now = ctx.input(|i| i.time);
    let key = id.with("dwell");
    let (start, last) = ctx
        .data(|d| d.get_temp::<(f64, f64)>(key))
        .unwrap_or((now, now));
    // A gap means the finger left and came back.
    let start = if now - last > 0.2 { now } else { start };
    ctx.data_mut(|d| d.insert_temp(key, (start, now)));
    ctx.request_repaint();
    now - start >= OPEN_AFTER
}

/// Call inside a scroll area: dragging near its top or bottom scrolls it.
pub(crate) fn autoscroll(ui: &Ui) {
    let Some(pos) = ui.data(|d| d.get_temp::<Pos2>(last_id())) else {
        return;
    };
    let view = ui.clip_rect();
    if !DragAndDrop::has_any_payload(ui.ctx()) || !view.contains(pos) {
        return;
    }
    let step = 420.0 * ui.input(|i| i.stable_dt).min(0.05);
    let delta = if pos.y < view.top() + EDGE {
        step
    } else if pos.y > view.bottom() - EDGE {
        -step
    } else {
        return;
    };
    ui.scroll_with_delta(egui::vec2(0.0, delta));
    ui.ctx().request_repaint();
}

/// Makes `rect` something that can be held and dragged.
pub(crate) fn source<T: Any + Send + Sync>(ui: &Ui, rect: Rect, payload: T) {
    let (down, origin, latest, start, now) = ui.input(|i| {
        (
            i.pointer.primary_down(),
            i.pointer.press_origin(),
            i.pointer.latest_pos(),
            i.pointer.press_start_time(),
            i.time,
        )
    });
    let (true, Some(origin), Some(latest), Some(start)) = (down, origin, latest, start) else {
        return;
    };
    let ctx = ui.ctx();
    if !rect.contains(origin)
        || !ui.clip_rect().contains(origin)
        || ctx.layer_id_at(origin).is_some_and(|l| l != ui.layer_id())
    {
        return;
    }
    let moved = latest.distance(origin) > SLOP;
    if DragAndDrop::has_any_payload(ctx) {
        if moved {
            // The long-press menu gives way to the drag.
            egui::Popup::close_all(ctx);
        }
        return;
    }
    let scrolled = Id::unique("dnd_scrolled");
    if moved {
        ctx.data_mut(|d| d.insert_temp(scrolled, start));
    } else if ctx.data(|d| d.get_temp::<f64>(scrolled)) != Some(start) && now - start >= HOLD {
        DragAndDrop::set_payload(ctx, payload);
    }
    ctx.request_repaint();
}

/// Where the finger is, or was when it lifted.
pub(crate) fn last_pos(ctx: &egui::Context) -> Option<Pos2> {
    ctx.data(|d| d.get_temp::<Pos2>(last_id()))
}

pub(crate) fn target_hover<T: Any + Send + Sync>(ui: &Ui, rect: Rect) -> bool {
    let last = ui.data(|d| d.get_temp::<Pos2>(last_id()));
    DragAndDrop::has_payload_of_type::<T>(ui.ctx())
        && last.is_some_and(|p| rect.contains(p) && ui.clip_rect().contains(p))
}

/// Highlight state and drop result for a target row.
pub(crate) fn target<T: Any + Send + Sync + Clone>(ui: &Ui, rect: Rect) -> (bool, Option<T>) {
    if !target_hover::<T>(ui, rect) {
        return (false, None);
    }
    let dropped = ui
        .input(|i| i.pointer.any_released())
        .then(|| DragAndDrop::take_payload::<T>(ui.ctx()))
        .flatten();
    (true, dropped.map(|p| (*p).clone()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{pos2, vec2, Event, Modifiers, PointerButton, RawInput, Sense};

    fn button(pos: Pos2, pressed: bool) -> Event {
        Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        }
    }

    /// One frame with a source row above a target row.
    fn frame(ctx: &egui::Context, time: f64, events: Vec<Event>) -> Option<u32> {
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(400.0, 400.0))),
            time: Some(time),
            events,
            ..Default::default()
        };
        let mut dropped = None;
        let mut out = ctx.run_ui(input, |ui| {
            track(ui.ctx());
            let (a, _) = ui.allocate_exact_size(vec2(300.0, 40.0), Sense::click());
            source(ui, a, 7_u32);
            let (b, _) = ui.allocate_exact_size(vec2(300.0, 40.0), Sense::click());
            let target_rect = b.translate(vec2(0.0, 100.0));
            dropped = target::<u32>(ui, target_rect).1;
        });
        out.textures_delta.clear();
        dropped
    }

    fn drag(hold: f64) -> Option<u32> {
        let ctx = egui::Context::default();
        let from = pos2(50.0, 20.0);
        let to = pos2(50.0, 165.0);
        frame(&ctx, 0.0, vec![]);
        frame(
            &ctx,
            0.1,
            vec![Event::PointerMoved(from), button(from, true)],
        );
        frame(&ctx, 0.1 + hold, vec![]);
        frame(&ctx, 0.2 + hold, vec![Event::PointerMoved(to)]);
        // A lifted finger sends the release and "gone" together.
        frame(
            &ctx,
            0.3 + hold,
            vec![button(to, false), Event::PointerGone],
        )
    }

    #[test]
    fn hold_then_move_drops_on_the_target() {
        assert_eq!(drag(0.4), Some(7));
    }

    #[test]
    fn a_quick_swipe_is_left_for_scrolling() {
        assert_eq!(drag(0.05), None);
    }
}
