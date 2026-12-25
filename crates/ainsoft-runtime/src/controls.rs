//! Makes the Joystick and Button elements of the UI canvas work.
//!
//! Touches are handled here, not by egui, so one thumb can hold the
//! joystick while the other presses a button. All positions are in
//! pixels from the top left of the game view.

use ainsoft_core::Scene;

/// Seconds between `on key` events while the joystick is held.
const REPEAT: f32 = 0.1;
/// The canvas the elements and joystick zone are laid out on.
const DESIGN_W: f32 = 1604.0;
const DESIGN_H: f32 = 720.0;

#[derive(Debug, PartialEq)]
pub enum Press {
    /// Nothing here: the touch is for the 3D view.
    None,
    /// Runs `on button <id>:`.
    Button(String),
    /// The touch now drives the joystick.
    Stick,
}

struct Stick {
    touch: u64,
    origin: (f32, f32),
    at: (f32, f32),
    wait: f32,
}

#[derive(Default)]
pub struct Controls {
    stick: Option<Stick>,
}

/// The script id of a button: `jump`, `pause`, `attack` and `interact`
/// for those kinds, and the label for a plain `Button`.
fn button_id(kind: &str, text: &str) -> String {
    kind.strip_suffix(" Button")
        .unwrap_or(text)
        .trim()
        .to_lowercase()
}

impl Controls {
    /// A finger (or the mouse) went down at `pos` in a view of `size`.
    pub fn press(&mut self, scene: &Scene, touch: u64, pos: (f32, f32), size: (f32, f32)) -> Press {
        let (width, height) = size;
        let k = (width / DESIGN_W).min(height / DESIGN_H);
        // Later elements are drawn on top, so they are tried first.
        for (kind, text, x, y, scale, _, visible) in scene.ui_elements.iter().rev() {
            if !*visible || !kind.contains("Button") {
                continue;
            }
            let center = (width * x / 100.0, height * y / 100.0);
            if (pos.0 - center.0).abs() <= 60.0 * k * scale
                && (pos.1 - center.1).abs() <= 26.0 * k * scale
            {
                return Press::Button(button_id(kind, text));
            }
        }
        if self.stick.is_some() {
            return Press::None;
        }
        let joystick = scene.ui_elements.iter().find(|e| e.6 && e.0 == "Joystick");
        let Some((_, _, x, y, ..)) = joystick else {
            return Press::None;
        };
        let [left, top, w, h] = scene.joystick_zone.unwrap_or([
            x * DESIGN_W / 100.0 - 153.0,
            y * DESIGN_H / 100.0 - 123.0,
            306.0,
            246.0,
        ]);
        let (sx, sy) = (width / DESIGN_W, height / DESIGN_H);
        let inside = pos.0 >= left * sx
            && pos.0 <= (left + w) * sx
            && pos.1 >= top * sy
            && pos.1 <= (top + h) * sy;
        if !inside {
            return Press::None;
        }
        self.stick = Some(Stick {
            touch,
            origin: pos,
            at: pos,
            wait: 0.0,
        });
        Press::Stick
    }

    /// True if this touch belongs to the joystick.
    pub fn moved(&mut self, touch: u64, pos: (f32, f32)) -> bool {
        match self.stick.as_mut().filter(|s| s.touch == touch) {
            Some(stick) => {
                stick.at = pos;
                true
            }
            None => false,
        }
    }

    pub fn release(&mut self, touch: u64) {
        if self.stick.as_ref().is_some_and(|s| s.touch == touch) {
            self.stick = None;
        }
    }

    pub fn clear(&mut self) {
        self.stick = None;
    }

    /// Call once per frame. Returns the keys (`up`, `down`, `left`,
    /// `right`) to send to the script now.
    pub fn tick(&mut self, dt: f32, view_height: f32) -> Vec<&'static str> {
        let Some(stick) = self.stick.as_mut() else {
            return Vec::new();
        };
        stick.wait = (stick.wait - dt).max(0.0);
        let dead = view_height * 0.03;
        let (dx, dy) = (stick.at.0 - stick.origin.0, stick.at.1 - stick.origin.1);
        if stick.wait > 0.0 || dx.hypot(dy) <= dead {
            return Vec::new();
        }
        stick.wait = REPEAT;
        let mut keys = Vec::new();
        // A push close to a diagonal sends both directions.
        if dx.abs() > dy.abs() * 0.4 {
            keys.push(if dx > 0.0 { "right" } else { "left" });
        }
        if dy.abs() > dx.abs() * 0.4 {
            keys.push(if dy > 0.0 { "down" } else { "up" });
        }
        keys
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scene(kind: &str) -> Scene {
        let mut scene = Scene::starter();
        scene.ui_elements = vec![(kind.into(), "Fire".into(), 50.0, 50.0, 1.0, 1.0, true)];
        scene
    }

    const SIZE: (f32, f32) = (1604.0, 720.0);

    #[test]
    fn buttons_report_their_script_id() {
        let mut controls = Controls::default();
        for (kind, id) in [("Jump Button", "jump"), ("Button", "fire")] {
            let press = controls.press(&scene(kind), 1, (802.0, 360.0), SIZE);
            assert_eq!(press, Press::Button(id.into()));
        }
        let miss = controls.press(&scene("Button"), 1, (10.0, 10.0), SIZE);
        assert_eq!(miss, Press::None);
    }

    #[test]
    fn joystick_sends_keys_while_held() {
        let mut controls = Controls::default();
        let press = controls.press(&scene("Joystick"), 1, (802.0, 360.0), SIZE);
        assert_eq!(press, Press::Stick);
        assert!(controls.tick(0.016, 720.0).is_empty());
        controls.moved(1, (902.0, 360.0));
        assert_eq!(controls.tick(0.016, 720.0), ["right"]);
        assert!(controls.tick(0.016, 720.0).is_empty());
        assert_eq!(controls.tick(0.1, 720.0), ["right"]);
        controls.release(1);
        assert!(controls.tick(0.1, 720.0).is_empty());
    }
}
