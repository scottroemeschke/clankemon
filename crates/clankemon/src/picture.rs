//! From our drawings to GPUI's pictures.

use std::{sync::Arc, time::Instant};

use clankemon_svg::{Pixmap, fade};
use gpui::RenderImage;

pub fn to_image(canvas: &Pixmap) -> Arc<RenderImage> {
    let (width, height) = (canvas.width(), canvas.height());
    let mut data = canvas.data().to_vec();
    // GPUI wants blue first, and colors that don't contain their opacity yet.
    for p in data.as_chunks_mut::<4>().0 {
        let alpha = p[3] as u32;
        if alpha != 0 && alpha != 255 {
            for c in &mut p[..3] {
                *c = (*c as u32 * 255 / alpha).min(255) as u8;
            }
        }
        p.swap(0, 2);
    }
    let buffer = image::RgbaImage::from_raw(width, height, data).expect("four bytes for each pixel");
    Arc::new(RenderImage::new([image::Frame::new(buffer)]))
}

/// Turns it around, so that it looks in the other direction.
pub fn mirror(canvas: &mut Pixmap) {
    let width = canvas.width() as usize;
    for row in canvas.pixels_mut().chunks_mut(width) {
        row.reverse();
    }
}

/// For less motion: still pictures, and a soft change from one to the next.
pub struct Fading {
    now: Pixmap,
    before: Option<Pixmap>,
    since: Instant,
    /// In seconds.
    takes: f32,
    /// Nothing changes anymore.
    is_done: bool,
}

impl Fading {
    pub fn new(picture: Pixmap) -> Self {
        Self { now: picture, before: None, since: Instant::now(), takes: 0.0, is_done: false }
    }

    /// Shows another one, which has to be as big. If the last change isn't over, it goes on from there.
    pub fn change(&mut self, to: Pixmap, takes: f32) {
        let before = Some(self.mixed(self.since.elapsed().as_secs_f32()));
        *self = Self { before, takes, ..Self::new(to) };
    }

    pub fn width(&self) -> u32 {
        self.now.width()
    }

    pub fn is_changing(&self) -> bool {
        !self.is_done
    }

    /// What you see now. `None` if that's still the same.
    pub fn draw(&mut self) -> Option<Arc<RenderImage>> {
        if self.is_done {
            return None;
        }
        let seconds = self.since.elapsed().as_secs_f32();
        self.is_done = self.before.is_none() || seconds >= self.takes;
        Some(to_image(&self.mixed(seconds)))
    }

    fn mixed(&self, seconds: f32) -> Pixmap {
        let mut picture = self.now.clone();
        if let Some(before) = &self.before {
            let t = (seconds / self.takes).clamp(0.0, 1.0);
            fade(before, &mut picture, 1.0 - t * t * (3.0 - 2.0 * t));
        }
        picture
    }
}

/// A dark spot with a soft edge. Like the glow, it can be drawn at any size.
pub fn dark() -> Arc<RenderImage> {
    const SIZE: u32 = 192;
    let picture = image::RgbaImage::from_fn(SIZE, SIZE, |x, y| {
        let from_middle = |v: u32| (v as f32 + 0.5) / SIZE as f32 * 2.0 - 1.0;
        let inside = ((1.0 - from_middle(x).hypot(from_middle(y))) / 0.4).clamp(0.0, 1.0);
        let solid = inside * inside * (3.0 - 2.0 * inside);
        image::Rgba([0x14, 0x0b, 0x0b, (solid * 252.0) as u8])
    });
    Arc::new(RenderImage::new([image::Frame::new(picture)]))
}

/// A quiet light behind everybody in the windows. It's always the same, so that they shine and not their light.
pub fn soft_light(color: u32) -> Arc<RenderImage> {
    const SIZE: u32 = 96;
    let [_, r, g, b] = color.to_be_bytes();
    let picture = image::RgbaImage::from_fn(SIZE, SIZE, |x, y| {
        let from_middle = |v: u32| (v as f32 + 0.5) / SIZE as f32 * 2.0 - 1.0;
        // It ends before the edge. Otherwise, you'd see where the picture ends.
        let light = 1.0 - (from_middle(x).hypot(from_middle(y)) / 0.95).min(1.0);
        image::Rgba([b, g, r, (light * 255.0) as u8])
    });
    Arc::new(RenderImage::new([image::Frame::new(picture)]))
}

/// From one corner to the other, for the edge of a card.
pub fn rainbow(colors: &[u32]) -> Arc<RenderImage> {
    const SIZE: u32 = 64;
    let picture = image::RgbaImage::from_fn(SIZE, SIZE, |x, y| {
        let at = (x + y) as f32 / (2 * SIZE - 2) as f32 * (colors.len() - 1) as f32;
        let i = (at as usize).min(colors.len() - 2);
        let [a, b] = [colors[i], colors[i + 1]].map(u32::to_be_bytes);
        let mix = |c: usize| (a[c] as f32 + (b[c] as f32 - a[c] as f32) * (at - i as f32)) as u8;
        image::Rgba([mix(3), mix(2), mix(1), 255])
    });
    Arc::new(RenderImage::new([image::Frame::new(picture)]))
}

/// A round, soft light. It's small, because it's only a gradient: it can be drawn at any size.
pub fn glow([r, g, b]: [u8; 3]) -> Arc<RenderImage> {
    const SIZE: u32 = 128;
    let picture = image::RgbaImage::from_fn(SIZE, SIZE, |x, y| {
        let from_middle = |v: u32| (v as f32 + 0.5) / SIZE as f32 * 2.0 - 1.0;
        let away = from_middle(x).hypot(from_middle(y)).min(1.0);
        let light = (1.0 - away).powi(2);
        // White in the middle.
        let c = |c: u8| (c as f32 + (255.0 - c as f32) * light) as u8;
        // GPUI wants blue first.
        image::Rgba([c(b), c(g), c(r), (light * 255.0) as u8])
    });
    Arc::new(RenderImage::new([image::Frame::new(picture)]))
}

#[cfg(test)]
mod tests {
    use clankemon_svg::skia::Color;

    use super::*;

    #[test]
    fn it_fades_from_one_to_the_next_and_then_stands_still() {
        let filled = |red: u8| {
            let mut picture = Pixmap::new(4, 4).unwrap();
            picture.fill(Color::from_rgba8(red, 0, 0, 255));
            picture
        };
        let mut fading = Fading::new(filled(0));
        assert!(fading.draw().is_some() && !fading.is_changing());
        assert!(fading.draw().is_none(), "nothing has to be drawn again");
        fading.change(filled(200), 1.0);
        let red = |seconds: f32| fading.mixed(seconds).pixels()[0].red();
        assert_eq!((red(0.0), red(1.0), red(9.0)), (0, 200, 200));
        assert!((90..110).contains(&red(0.5)));
        assert!(fading.is_changing());
    }
}
