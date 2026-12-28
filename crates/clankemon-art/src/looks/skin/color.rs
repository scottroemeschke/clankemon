//! Colors for each pixel. The same as in `colors.rs`, but a hundred times quicker, because there are a million of them.

use std::sync::LazyLock;

/// OKLab: how light it is, and two directions of color.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Lab {
    pub l: f32,
    pub a: f32,
    pub b: f32,
}

static TO_LINEAR: LazyLock<[f32; 256]> = LazyLock::new(|| {
    std::array::from_fn(|i| {
        let x = i as f32 / 255.0;
        if x <= 0.04045 { x / 12.92 } else { ((x + 0.055) / 1.055).powf(2.4) }
    })
});
const STEPS: usize = 4096;
/// The root in between, because dark colors need more steps than light ones.
static FROM_LINEAR: LazyLock<Vec<u8>> = LazyLock::new(|| {
    let of = |i: usize| {
        let x = (i as f32 / STEPS as f32).powi(2);
        let x = if x <= 0.003_130_8 { x * 12.92 } else { 1.055 * x.powf(1.0 / 2.4) - 0.055 };
        (x * 255.0).round() as u8
    };
    (0..=STEPS).map(of).collect()
});

/// Close enough to the third root for a color.
fn root(x: f32) -> f32 {
    if x <= 0.0 {
        return 0.0;
    }
    let y = f32::from_bits(x.to_bits() / 3 + 709_921_077);
    let y = (2.0 * y + x / (y * y)) / 3.0;
    (2.0 * y + x / (y * y)) / 3.0
}

impl From<[u8; 3]> for Lab {
    fn from(rgb: [u8; 3]) -> Self {
        let [r, g, b] = rgb.map(|c| TO_LINEAR[c as usize]);
        let l = root(0.412_221_46 * r + 0.536_332_55 * g + 0.051_445_995 * b);
        let m = root(0.211_903_5 * r + 0.680_699_5 * g + 0.107_396_96 * b);
        let s = root(0.088_302_46 * r + 0.281_718_85 * g + 0.629_978_7 * b);
        Self {
            l: 0.210_454_26 * l + 0.793_617_8 * m - 0.004_072_047 * s,
            a: 1.977_998_5 * l - 2.428_592_2 * m + 0.450_593_7 * s,
            b: 0.025_904_037 * l + 0.782_771_77 * m - 0.808_675_77 * s,
        }
    }
}

impl Lab {
    pub fn hue(l: f32, colorful: f32, degrees: f32) -> Self {
        let (sin, cos) = degrees.to_radians().sin_cos();
        Self { l, a: colorful * cos, b: colorful * sin }
    }

    /// The color of a pixel, which contains its opacity.
    pub fn of(p: [u8; 4]) -> Self {
        let a = p[3].max(1) as u32;
        let plain = |c: u8| ((c as u32 * 255 + a / 2) / a).min(255) as u8;
        if a == 255 { [p[0], p[1], p[2]].into() } else { [plain(p[0]), plain(p[1]), plain(p[2])].into() }
    }

    pub fn differs(self, other: Self) -> f32 {
        ((self.l - other.l).powi(2) + (self.a - other.a).powi(2) + (self.b - other.b).powi(2)).sqrt()
    }

    pub fn mix(self, other: Self, much: f32) -> Self {
        let to = |a: f32, b: f32| a + (b - a) * much;
        Self { l: to(self.l, other.l), a: to(self.a, other.a), b: to(self.b, other.b) }
    }

    pub fn rgb(self) -> [u8; 3] {
        let try_it = |a: f32, b: f32| {
            let l = (self.l + 0.396_337_78 * a + 0.215_803_76 * b).powi(3);
            let m = (self.l - 0.105_561_346 * a - 0.063_854_17 * b).powi(3);
            let s = (self.l - 0.089_484_18 * a - 1.291_485_5 * b).powi(3);
            [
                4.076_741_7 * l - 3.307_711_6 * m + 0.230_969_94 * s,
                -1.268_438 * l + 2.609_757_4 * m - 0.341_319_38 * s,
                -0.004_196_086_3 * l - 0.703_418_6 * m + 1.707_614_7 * s,
            ]
        };
        let mut rgb = try_it(self.a, self.b);
        // There's no such color, so it becomes a bit grayer.
        let mut much = 0.82;
        while much > 0.2 && rgb.iter().any(|c| !(-0.02..=1.02).contains(c)) {
            rgb = try_it(self.a * much, self.b * much);
            much -= 0.18;
        }
        rgb.map(|c| FROM_LINEAR[(c.clamp(0.0, 1.0).sqrt() * STEPS as f32) as usize])
    }

    /// As a pixel that's as solid as `p`.
    pub fn over(self, p: [u8; 4]) -> [u8; 4] {
        let [r, g, b] = self.rgb();
        let a = p[3] as u32;
        let with = |c: u8| ((c as u32 * a + 127) / 255) as u8;
        if a == 255 { [r, g, b, 255] } else { [with(r), with(g), with(b), p[3]] }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_finds_the_same_colors_as_the_slow_way() {
        for rgb in
            [[255, 0, 0], [12, 200, 99], [90, 90, 90], [250, 240, 10], [0, 0, 255], [3, 2, 9], [255; 3]]
        {
            let (quick, slow) = (Lab::from(rgb), super::super::super::colors::to_oklch(rgb));
            assert!(
                (quick.l - slow[0]).abs() < 0.01 && (quick.a.hypot(quick.b) - slow[1]).abs() < 0.01,
                "{rgb:?}"
            );
            let back = quick.rgb();
            assert!(rgb.iter().zip(back).all(|(a, b)| a.abs_diff(b) <= 4), "{rgb:?} became {back:?}");
        }
    }
}
