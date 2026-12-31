//! The corner of a screen that your clankemon stays in, and how far it is from the edges.

use clankemon_desktop::Monitor;
use gpui::{Point, point};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Corner {
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
}

pub const CORNERS: [(Corner, &str); 4] = [
    (Corner::TopLeft, "Top left"),
    (Corner::TopRight, "Top right"),
    (Corner::BottomLeft, "Bottom left"),
    (Corner::BottomRight, "Bottom right"),
];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Margin {
    Small,
    #[default]
    Medium,
    Large,
}

pub const MARGINS: [(Margin, &str); 3] =
    [(Margin::Small, "Small"), (Margin::Medium, "Medium"), (Margin::Large, "Large")];

impl Margin {
    /// A part of the shorter side of the screen. So it looks the same on a small and on a large one.
    fn part(self) -> f32 {
        match self {
            Self::Small => 0.02,
            Self::Medium => 0.05,
            Self::Large => 0.1,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Anchor {
    pub corner: Corner,
    #[serde(default)]
    pub margin: Margin,
    /// The name of the screen. Without one, or when it's gone, it's the main one.
    #[serde(default)]
    pub screen: Option<String>,
}

impl Default for Anchor {
    fn default() -> Self {
        Self { corner: Corner::BottomRight, margin: Margin::default(), screen: None }
    }
}

/// How much room it needs, in logical pixels.
#[derive(Clone, Copy, Debug)]
pub struct Needs {
    /// From its middle to each side.
    pub half: f32,
    /// From its feet to the top of its head.
    pub head: f32,
    /// Above its head, for a sign.
    pub sign: f32,
    /// Below its feet, if there's a card behind it.
    pub foot: f32,
}

impl Anchor {
    pub fn is_top(&self) -> bool {
        matches!(self.corner, Corner::TopLeft | Corner::TopRight)
    }

    /// Which one of these screens.
    pub fn screen(&self, all: &[Monitor]) -> Option<usize> {
        let yours = all.iter().position(|screen| Some(&screen.name) == self.screen.as_ref());
        yours.or_else(|| all.iter().position(|screen| screen.is_main)).or((!all.is_empty()).then_some(0))
    }

    /// Where the middle of its feet goes, in the pixels of the screen.
    pub fn feet(&self, on: &Monitor, needs: Needs) -> Point<i32> {
        let free = on.free;
        let margin = self.margin.part() * on.area.size.width.min(on.area.size.height) as f32;
        let side = (margin + needs.half * on.scale).round() as i32;
        let x = match self.corner {
            Corner::TopLeft | Corner::BottomLeft => free.left() + side,
            Corner::TopRight | Corner::BottomRight => free.right() - side,
        };
        let y = match self.is_top() {
            true => {
                let above = margin.max(needs.sign * on.scale);
                free.top() + (above + needs.head * on.scale).round() as i32
            }
            false => free.bottom() - (margin + needs.foot * on.scale).round() as i32,
        };
        point(x, y)
    }
}

#[cfg(test)]
mod tests {
    use gpui::{Bounds, size};

    use super::*;

    fn screen(name: &str, left: i32, (wide, high): (i32, i32), scale: f32, is_main: bool) -> Monitor {
        let area = Bounds { origin: point(left, 0), size: size(wide, high) };
        let free = Bounds { origin: area.origin, size: size(wide, high - 40) };
        Monitor { name: name.into(), area, free, scale, is_main }
    }

    #[test]
    fn it_is_as_far_from_both_edges() {
        let screen = screen("a", 0, (1920, 1080), 1.0, true);
        let needs = Needs { half: 100.0, head: 200.0, sign: 10.0, foot: 0.0 };
        let at = |corner, margin| Anchor { corner, margin, screen: None }.feet(&screen, needs);
        assert_eq!(at(Corner::TopLeft, Margin::Medium), point(154, 254));
        assert_eq!(at(Corner::BottomRight, Margin::Medium), point(1920 - 154, 1040 - 54));
        assert_eq!(at(Corner::BottomLeft, Margin::Small), point(122, 1040 - 22));
        assert_eq!(at(Corner::TopRight, Margin::Large), point(1920 - 208, 308));
    }

    #[test]
    fn a_sharp_screen_counts_in_its_own_pixels() {
        let screen = screen("b", 1920, (3840, 2160), 2.0, false);
        let needs = Needs { half: 100.0, head: 200.0, sign: 80.0, foot: 0.0 };
        let anchor = Anchor { corner: Corner::TopLeft, margin: Margin::Small, screen: None };
        assert_eq!(anchor.feet(&screen, needs), point(1920 + 43 + 200, 160 + 400), "the sign needs more");
    }

    #[test]
    fn without_its_screen_it_goes_to_the_main_one() {
        let all = [screen("a", 0, (800, 600), 1.0, false), screen("b", 800, (800, 600), 1.0, true)];
        let on =
            |name: Option<&str>| Anchor { screen: name.map(str::to_owned), ..Anchor::default() }.screen(&all);
        assert_eq!((on(Some("a")), on(Some("gone")), on(None)), (Some(0), Some(1), Some(1)));
        assert_eq!(Anchor::default().screen(&[]), None);
    }
}
