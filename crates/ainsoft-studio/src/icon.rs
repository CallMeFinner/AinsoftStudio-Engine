//! Launcher icons for exported games, drawn in code: a colored
//! rounded square with a white symbol. No image files or permissions.

pub(crate) const SIZE: usize = 192;

pub(crate) const COLORS: [[u8; 3]; 6] = [
    [37, 99, 235],
    [220, 38, 38],
    [22, 163, 74],
    [234, 88, 12],
    [147, 51, 234],
    [30, 41, 59],
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Symbol {
    Star,
    Heart,
    Bolt,
    Play,
    Gem,
}

impl Symbol {
    pub(crate) const ALL: [Symbol; 5] = [
        Symbol::Star,
        Symbol::Heart,
        Symbol::Bolt,
        Symbol::Play,
        Symbol::Gem,
    ];

    /// Is the point inside the symbol? Coordinates are -1..1, y down.
    fn contains(self, x: f32, y: f32) -> bool {
        match self {
            Symbol::Star => {
                let points: [(f32, f32); 10] = std::array::from_fn(|i| {
                    let angle = i as f32 * std::f32::consts::PI / 5.0;
                    let radius = if i % 2 == 0 { 0.66 } else { 0.28 };
                    (radius * angle.sin(), -radius * angle.cos())
                });
                inside(&points, x, y)
            }
            Symbol::Heart => {
                let (x, y) = (x / 0.5, -y / 0.5 + 0.1);
                (x * x + y * y - 1.0).powi(3) - x * x * y * y * y <= 0.0
            }
            Symbol::Bolt => inside(
                &[
                    (0.12, -0.68),
                    (-0.36, 0.08),
                    (-0.04, 0.08),
                    (-0.14, 0.68),
                    (0.36, -0.12),
                    (0.04, -0.12),
                ],
                x,
                y,
            ),
            Symbol::Play => inside(&[(-0.32, -0.52), (0.55, 0.0), (-0.32, 0.52)], x, y),
            Symbol::Gem => inside(
                &[
                    (-0.34, -0.46),
                    (0.34, -0.46),
                    (0.62, -0.12),
                    (0.0, 0.58),
                    (-0.62, -0.12),
                ],
                x,
                y,
            ),
        }
    }
}

/// Even-odd point-in-polygon test.
fn inside(points: &[(f32, f32)], x: f32, y: f32) -> bool {
    let mut hit = false;
    let mut last = points[points.len() - 1];
    for &p in points {
        if (p.1 > y) != (last.1 > y) && x < p.0 + (y - p.1) / (last.1 - p.1) * (last.0 - p.0) {
            hit = !hit;
        }
        last = p;
    }
    hit
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Icon {
    pub symbol: Symbol,
    /// Index into the palette.
    pub color: usize,
}

impl Icon {
    /// Straight-alpha RGBA, `SIZE` x `SIZE`, with smooth edges.
    pub(crate) fn rgba(self) -> Vec<u8> {
        let base = COLORS[self.color % COLORS.len()];
        let mut out = Vec::with_capacity(SIZE * SIZE * 4);
        for py in 0..SIZE {
            for px in 0..SIZE {
                // 4 x 4 samples per pixel.
                let (mut back, mut front) = (0u32, 0u32);
                for s in 0..16 {
                    let at = |p: usize, i: usize| {
                        (p as f32 + (i as f32 + 0.5) / 4.0) / SIZE as f32 * 2.0 - 1.0
                    };
                    let (x, y) = (at(px, s % 4), at(py, s / 4));
                    // Rounded square: distance from the inner square.
                    let (dx, dy) = ((x.abs() - 0.6).max(0.0), (y.abs() - 0.6).max(0.0));
                    if dx * dx + dy * dy <= 0.4 * 0.4 {
                        back += 1;
                        front += u32::from(self.symbol.contains(x, y));
                    }
                }
                for channel in base {
                    let channel = u32::from(channel);
                    let mixed = (channel * (back - front) + 255 * front) / back.max(1);
                    out.push(mixed as u8);
                }
                out.push((back * 255 / 16) as u8);
            }
        }
        out
    }

    pub(crate) fn png(self) -> Result<Vec<u8>, String> {
        use std::io::Write;
        let mut rows = Vec::new();
        for row in self.rgba().chunks(SIZE * 4) {
            rows.push(0); // filter: none
            rows.extend_from_slice(row);
        }
        let mut zlib = flate2::write::ZlibEncoder::new(Vec::new(), Default::default());
        zlib.write_all(&rows).map_err(|e| e.to_string())?;
        let data = zlib.finish().map_err(|e| e.to_string())?;

        let mut header = Vec::new();
        header.extend((SIZE as u32).to_be_bytes());
        header.extend((SIZE as u32).to_be_bytes());
        header.extend([8, 6, 0, 0, 0]); // 8-bit RGBA
        let mut png = b"\x89PNG\r\n\x1a\n".to_vec();
        for (kind, body) in [(b"IHDR", header), (b"IDAT", data), (b"IEND", Vec::new())] {
            png.extend((body.len() as u32).to_be_bytes());
            let mut chunk = kind.to_vec();
            chunk.extend(body);
            png.extend_from_slice(&chunk);
            png.extend(crate::export::crc32(&chunk).to_be_bytes());
        }
        Ok(png)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_symbol_draws_on_a_rounded_square() {
        for symbol in Symbol::ALL {
            let pixels = Icon { symbol, color: 1 }.rgba();
            let at = |x: usize, y: usize| &pixels[(y * SIZE + x) * 4..][..4];
            assert_eq!(at(0, 0)[3], 0, "corner is clear");
            assert_eq!(at(SIZE / 2, 4), [220, 38, 38, 255]);
            assert!(
                pixels.chunks(4).any(|p| p == [255, 255, 255, 255]),
                "{symbol:?}"
            );
        }
    }
}
