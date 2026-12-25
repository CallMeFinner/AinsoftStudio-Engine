//! Particles and script UI that live only while Play runs.

use ainsoft_core::glam::Vec3;
use ainsoft_script::Effect;

const MAX_PARTICLES: usize = 600;
const MAX_WIDGETS: usize = 32;
const LIFE: f32 = 1.0;

pub(crate) struct Particle {
    pub position: Vec3,
    velocity: Vec3,
    pub color: [u8; 3],
    pub life: f32,
}

#[derive(Default)]
pub(crate) struct Hud {
    pub particles: Vec<Particle>,
    /// `Text`, `Button` and `Bar` effects, one per id.
    pub widgets: Vec<Effect>,
}

fn id_of(effect: &Effect) -> &str {
    match effect {
        Effect::Text { id, .. } | Effect::Button { id, .. } | Effect::Bar { id, .. } => id,
        Effect::Hide(id) => id,
        Effect::Burst { .. } | Effect::Sound { .. } => "",
    }
}

impl Hud {
    pub fn apply(&mut self, effect: Effect) {
        match effect {
            Effect::Burst { at, color, count } => {
                let color = match color.as_str() {
                    "red" => [230, 70, 70],
                    "green" => [90, 210, 110],
                    "blue" => [80, 150, 240],
                    "white" => [240, 240, 240],
                    "gold" => [250, 200, 60],
                    _ => [255, 130, 40],
                };
                let room = MAX_PARTICLES - self.particles.len();
                for i in 0..(count as usize).min(room) {
                    // Golden angle spiral: even spread without randomness.
                    let angle = i as f32 * 2.4;
                    let up = 2.0 + (i % 5) as f32 * 0.6;
                    let out = 1.0 + (i % 3) as f32 * 0.7;
                    self.particles.push(Particle {
                        position: at,
                        velocity: Vec3::new(angle.cos() * out, up, angle.sin() * out),
                        color,
                        life: LIFE,
                    });
                }
            }
            Effect::Sound { from, to, seconds } => crate::audio::play(from, to, seconds),
            Effect::Hide(id) => self.widgets.retain(|w| id_of(w) != id),
            widget => {
                let id = id_of(&widget);
                if let Some(old) = self.widgets.iter_mut().find(|w| id_of(w) == id) {
                    *old = widget;
                } else if self.widgets.len() < MAX_WIDGETS {
                    self.widgets.push(widget);
                }
            }
        }
    }

    pub fn advance(&mut self, dt: f32) {
        for p in &mut self.particles {
            p.velocity.y -= 9.8 * dt;
            p.position += p.velocity * dt;
            p.life -= dt / LIFE;
        }
        self.particles.retain(|p| p.life > 0.0);
    }
}
