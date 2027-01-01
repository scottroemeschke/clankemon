//! What's in the icon next to the clock: our logo, or the head of the one on your desktop if you'd rather have that.

use anyhow::Result;
use clankemon_art::{
    Form, Move,
    looks::{Look, head, holo},
};
use clankemon_svg::{Drawing, Pixmap};

use crate::actor;

/// What the icon shows, for as many pixels as it has on each side.
#[derive(Clone, Debug, PartialEq)]
pub enum Icon {
    Ours(u32),
    Head(Head),
}

impl Icon {
    pub fn draw(&self) -> Option<Vec<u8>> {
        match self {
            Self::Ours(side) => ours(*side).ok(),
            Self::Head(head) => head.draw(),
        }
    }
}

/// Whose head it is, and how many pixels the icon has on each side.
#[derive(Clone, Debug, PartialEq)]
pub struct Head {
    pub kind: String,
    pub form: Form,
    pub look: Look,
    pub side: u32,
}

impl Head {
    /// As red, green, blue and opacity for each pixel. If it can't be drawn, it's the icon of the program.
    fn draw(&self) -> Option<Vec<u8>> {
        self.paint()
            .map(|picture| plain(&picture))
            .or_else(|error| {
                crate::log::failed("draw", format_args!("can't draw the head of {}", self.kind), &error);
                ours(self.side)
            })
            .ok()
    }

    fn paint(&self) -> Result<Pixmap> {
        let it = actor::dressed(&self.kind, self.form, Move::Idle, &self.look)?;
        let mut picture = head::icon(&it, &self.kind, self.form, self.side)?;
        if self.look.is_holo {
            // With more, you can't recognize a face that's this small.
            holo::shine(&mut picture, 0.15, 0.4, 1.0);
        }
        Ok(picture)
    }
}

/// The icon of the program itself.
pub fn ours(side: u32) -> Result<Vec<u8>> {
    // The small sizes have drawings of their own, with their edges on whole pixels.
    let svg = match side {
        0..=18 => include_str!("../icon/icon-tiny.svg"),
        19..=27 => include_str!("../icon/icon-smaller.svg"),
        28..=40 => include_str!("../icon/icon-small.svg"),
        _ => include_str!("../icon/icon.svg"),
    };
    let drawing = Drawing::parse(svg)?;
    Ok(plain(drawing.player(side).draw(0.0)))
}

/// Our colors already contain their opacity, and Windows wants them without it.
fn plain(picture: &Pixmap) -> Vec<u8> {
    let colors = picture.pixels().iter().map(|p| p.demultiply());
    colors.flat_map(|c| [c.red(), c.green(), c.blue(), c.alpha()]).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Some are see-through, but you still have to see them.
    fn solid(picture: &[u8]) -> usize {
        picture.as_chunks::<4>().0.iter().filter(|p| p[3] > 60).count()
    }

    #[test]
    fn everything_that_you_can_wear_fits_into_the_icon() {
        let all = Look::known().map(|t| Look { traits: vec![t.into()], ..Look::default() });
        let special = Look { has_rare_colors: true, is_holo: true, traits: vec![] };
        for look in all.chain([special, Look::default()]) {
            for side in [16, 20, 32] {
                let head = Head { kind: "tugg".into(), form: Form::Grown, look: look.clone(), side };
                let picture = plain(&head.paint().unwrap_or_else(|error| panic!("{look:?}: {error:#}")));
                assert_eq!(picture.len(), (side * side * 4) as usize);
                assert!(solid(&picture) > (side * side) as usize / 8, "{look:?} is nearly empty");
            }
        }
    }

    #[test]
    fn without_a_head_its_our_own_icon() {
        for side in [16, 32] {
            let head = Head { kind: "nobody".into(), form: Form::Baby, look: Look::default(), side };
            let picture = Icon::Head(head).draw().unwrap();
            assert_eq!(picture, ours(side).unwrap());
            assert_eq!(Icon::Ours(side).draw().unwrap(), picture);
            assert_eq!(picture.len(), (side * side * 4) as usize);
            assert!(solid(&picture) > (side * side) as usize / 2);
        }
    }
}
