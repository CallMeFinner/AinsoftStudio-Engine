//! Launcher icons for exported games: the creator's own image, as is
//! or on a colored rounded square.

use std::path::Path;

pub(crate) const SIZE: usize = 192;
const BYTES: usize = SIZE * SIZE * 4;

pub(crate) const COLORS: [[u8; 3]; 6] = [
    [37, 99, 235],
    [220, 38, 38],
    [22, 163, 74],
    [234, 88, 12],
    [255, 255, 255],
    [30, 41, 59],
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Icon {
    /// Straight-alpha RGBA, `SIZE` x `SIZE`.
    pub pixels: &'static [u8],
    /// Index into the palette; `None` keeps the image as is.
    pub background: Option<usize>,
}

/// Reads the picked image. It is kept for the rest of the run so that
/// `Icon` stays cheap to copy; this happens only once per upload.
pub(crate) fn load(path: &Path) -> Option<&'static [u8]> {
    let bytes = std::fs::read(path).ok()?;
    (bytes.len() == BYTES).then(|| &*Box::leak(bytes.into_boxed_slice()))
}

impl Icon {
    /// The finished icon, straight-alpha RGBA.
    pub(crate) fn rgba(self) -> Vec<u8> {
        let Some(color) = self.background else {
            return self.pixels.to_vec();
        };
        let base = COLORS[color % COLORS.len()];
        // The image sits inside the background with a margin.
        let inner = SIZE as f32 * 0.75;
        let margin = (SIZE as f32 - inner) / 2.0;
        let mut out = Vec::with_capacity(BYTES);
        for py in 0..SIZE {
            for px in 0..SIZE {
                // 4 x 4 samples per pixel.
                let mut back = 0u32;
                let mut sum = [0u32; 3];
                for s in 0..16 {
                    let fx = px as f32 + ((s % 4) as f32 + 0.5) / 4.0;
                    let fy = py as f32 + ((s / 4) as f32 + 0.5) / 4.0;
                    let (x, y) = (fx / SIZE as f32 * 2.0 - 1.0, fy / SIZE as f32 * 2.0 - 1.0);
                    // Rounded square: distance from the inner square.
                    let (dx, dy) = ((x.abs() - 0.6).max(0.0), (y.abs() - 0.6).max(0.0));
                    if dx * dx + dy * dy > 0.4 * 0.4 {
                        continue;
                    }
                    back += 1;
                    let u = (fx - margin) / inner * SIZE as f32;
                    let v = (fy - margin) / inner * SIZE as f32;
                    let range = 0.0..SIZE as f32;
                    let pixel = if range.contains(&u) && range.contains(&v) {
                        let at = (v as usize * SIZE + u as usize) * 4;
                        &self.pixels[at..at + 4]
                    } else {
                        &[0, 0, 0, 0]
                    };
                    let alpha = u32::from(pixel[3]);
                    for (i, total) in sum.iter_mut().enumerate() {
                        *total += (u32::from(pixel[i]) * alpha
                            + u32::from(base[i]) * (255 - alpha))
                            / 255;
                    }
                }
                for total in sum {
                    out.push((total / back.max(1)) as u8);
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

    static CLEAR: [u8; BYTES] = [0; BYTES];

    #[test]
    fn background_is_optional() {
        let plain = Icon {
            pixels: &CLEAR,
            background: None,
        };
        assert_eq!(plain.rgba(), CLEAR);
        let pixels = Icon {
            background: Some(1),
            ..plain
        }
        .rgba();
        let at = |x: usize, y: usize| &pixels[(y * SIZE + x) * 4..][..4];
        assert_eq!(at(0, 0)[3], 0, "corner is clear");
        assert_eq!(at(SIZE / 2, SIZE / 2), [220, 38, 38, 255]);
    }
}
