//! Other colors for a whole drawing. They're changed in the drawing itself, so it costs nothing while it plays.

use serde::Deserialize;

/// How a color changes. In OKLCH, so that everything stays as bright as it looks.
#[derive(Clone, Copy, Debug, Default, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Colors {
    /// By how many degrees each color turns.
    pub turn: f32,
    /// All colors become this one, in degrees. It's still lighter and darker in the same places.
    pub hue: Option<f32>,
    /// How colorful it is afterwards: 0 is gray, 1 is as before.
    pub strong: Option<f32>,
    /// At least this colorful, for gray ones.
    pub least: f32,
    /// How much lighter, or darker below 0.
    pub light: f32,
    /// More than 1 is more contrast.
    pub contrast: Option<f32>,
    /// Like a photo negative.
    pub reversed: bool,
}

impl Colors {
    /// Changes all colors in an SVG, but not white and black.
    pub fn paint(&self, svg: &str) -> String {
        let mut out = String::with_capacity(svg.len());
        let mut rest = svg;
        while let Some(at) = rest.find("=\"#") {
            let (before, color) = rest.split_at(at + 2);
            out += before;
            let end = color.find('"').unwrap_or(color.len());
            let is_link = before.ends_with("href=\"");
            match if is_link { None } else { parse(&color[..end]) } {
                Some((rgb, alpha)) => {
                    let [r, g, b] = self.change(rgb);
                    out += &format!("#{r:02x}{g:02x}{b:02x}{alpha}");
                }
                None => out += &color[..end],
            }
            rest = &color[end..];
        }
        out + rest
    }

    pub fn change(&self, rgb: [u8; 3]) -> [u8; 3] {
        let [mut l, mut c, mut h] = to_oklch(rgb);
        if self.reversed {
            (l, h) = (1.0 - l * 0.85, h + 180.0);
        } else if l > 0.985 || l < 0.12 {
            return rgb;
        }
        if let Some(contrast) = self.contrast {
            l = (l - 0.6) * contrast + 0.6;
        }
        // Lines and lights keep their distance, so the drawing stays clear.
        l += self.light * (1.0 - (2.0 * l - 1.0).abs()).max(0.25);
        c = (c * self.strong.unwrap_or(1.0)).max(self.least * (1.0 - (2.0 * l - 1.0).abs()).max(0.0).sqrt());
        h = self.hue.unwrap_or(h + self.turn);
        from_oklch([l.clamp(0.0, 1.0), c, h])
    }
}

/// `#abc`, `#aabbcc` or `#aabbccdd`, with what's written for how solid it is.
pub fn parse(text: &str) -> Option<([u8; 3], &str)> {
    let digits = text.strip_prefix('#')?;
    let two = |i: usize| u8::from_str_radix(digits.get(i..i + 2)?, 16).ok();
    let one = |i: usize| Some(u8::from_str_radix(digits.get(i..=i)?, 16).ok()? * 17);
    match digits.len() {
        3 => Some(([one(0)?, one(1)?, one(2)?], "")),
        6 | 8 => Some(([two(0)?, two(2)?, two(4)?], &digits[6..])),
        _ => None,
    }
}

pub fn to_oklch(rgb: [u8; 3]) -> [f32; 3] {
    let [r, g, b] = rgb.map(|x| {
        let x = x as f32 / 255.0;
        if x <= 0.04045 { x / 12.92 } else { ((x + 0.055) / 1.055).powf(2.4) }
    });
    let l = (0.412_221_46 * r + 0.536_332_55 * g + 0.051_445_995 * b).cbrt();
    let m = (0.211_903_5 * r + 0.680_699_5 * g + 0.107_396_96 * b).cbrt();
    let s = (0.088_302_46 * r + 0.281_718_85 * g + 0.629_978_7 * b).cbrt();
    let light = 0.210_454_26 * l + 0.793_617_8 * m - 0.004_072_047 * s;
    let a = 1.977_998_5 * l - 2.428_592_2 * m + 0.450_593_7 * s;
    let b = 0.025_904_037 * l + 0.782_771_77 * m - 0.808_675_77 * s;
    [light, a.hypot(b), b.atan2(a).to_degrees()]
}

/// If there's no such color, it becomes a bit grayer until there is one.
pub fn from_oklch([light, mut colorful, hue]: [f32; 3]) -> [u8; 3] {
    let (sin, cos) = hue.to_radians().sin_cos();
    loop {
        let (a, b) = (colorful * cos, colorful * sin);
        let l = (light + 0.396_337_78 * a + 0.215_803_76 * b).powi(3);
        let m = (light - 0.105_561_346 * a - 0.063_854_17 * b).powi(3);
        let s = (light - 0.089_484_18 * a - 1.291_485_5 * b).powi(3);
        let linear = [
            4.076_741_7 * l - 3.307_711_6 * m + 0.230_969_94 * s,
            -1.268_438 * l + 2.609_757_4 * m - 0.341_319_38 * s,
            -0.004_196_086_3 * l - 0.703_418_6 * m + 1.707_614_7 * s,
        ];
        if colorful < 0.004 || linear.iter().all(|x| (-0.002..=1.002).contains(x)) {
            return linear.map(|x| {
                let x = x.clamp(0.0, 1.0);
                let x = if x <= 0.003_130_8 { x * 12.92 } else { 1.055 * x.powf(1.0 / 2.4) - 0.055 };
                (x * 255.0).round() as u8
            });
        }
        colorful *= 0.94;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_color_survives_the_way_there_and_back() {
        for rgb in [[255, 0, 0], [12, 200, 99], [90, 90, 90], [250, 240, 10], [0, 0, 255]] {
            let back = from_oklch(to_oklch(rgb));
            assert!(rgb.iter().zip(back).all(|(a, b)| a.abs_diff(b) <= 2), "{rgb:?} became {back:?}");
        }
    }

    #[test]
    fn only_colors_change() {
        let svg =
            r##"<a href="#abc"/><b fill="#f00" stroke="url(#abc)" stop-color="#00ff0080"/><c fill="#fff"/>"##;
        let gray = Colors { strong: Some(0.0), ..Default::default() }.paint(svg);
        assert!(gray.starts_with(r##"<a href="#abc"/><b fill="#"##) && gray.contains("url(#abc)"), "{gray}");
        assert!(gray.contains("80\"/><c fill=\"#fff") && !gray.contains("#f00"), "{gray}");
        assert_eq!(Colors::default().change([200, 40, 90]), [200, 40, 90]);
    }
}
