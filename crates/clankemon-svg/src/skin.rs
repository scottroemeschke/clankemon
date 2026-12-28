//! Another surface for a drawing, such as stripes. It's painted onto each piece while the drawing gets ready, so it
//! moves along with every part and costs nothing afterwards.

use std::cell::Cell;

use resvg::tiny_skia::{Pixmap, Transform};

pub trait Skin: Send + Sync {
    /// The group that gets it. What's next to that group stays as it is.
    fn root(&self) -> &str;

    /// A part inside of it that isn't its body, such as a hat. It stays as it is, and is in front of a [finished](
    /// Self::finishes) picture.
    fn is_extra(&self, id: &str) -> bool;

    /// Whether a part needs pieces of its own, because `paint` treats it in another way than what's around it.
    fn is_apart(&self, _id: &str) -> bool {
        false
    }

    /// Paints one piece. `names` are all groups around it, from the outside, and `to_sheet` goes from its pixels to
    /// where they are in the drawing, in the units inside of the [root](Self::root).
    fn paint(&self, _piece: &mut Pixmap, _names: &[String], _to_sheet: Transform) {}

    /// How many units each pixel is wide, if you should see its pixels.
    fn squares(&self) -> Option<f32> {
        None
    }

    /// Whether each picture needs [`Self::finish`]. That costs a bit each time.
    fn finishes(&self) -> bool {
        false
    }

    /// Where this part is right now is told to [`Self::finish`].
    fn watches(&self) -> Option<&str> {
        None
    }

    /// Changes the whole body, after it's drawn. `scale` is how many pixels a unit has, and `part` goes from the units
    /// of the part that it watches to the picture.
    fn finish(&self, _body: &mut Pixmap, _scale: f32, _part: Option<Transform>) {}
}

/// What a group is for the skin.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) enum Role {
    #[default]
    Plain,
    Root,
    Extra,
}

/// Which pieces are drawn.
#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Pass {
    All,
    WithoutExtras,
    OnlyExtras,
}

/// The skin of the drawing, while one picture is made.
#[derive(Clone, Copy)]
pub(crate) struct Wearing<'a> {
    pub skin: &'a dyn Skin,
    pub part: &'a Cell<Option<Transform>>,
}

/// Fills `large` with `small`, so that each of its pixels becomes a square.
pub(crate) fn enlarge(small: &Pixmap, large: &mut Pixmap) {
    let (from, to) = (small.width() as usize, large.width() as usize);
    let (rows, height) = (small.height() as usize, large.height() as usize);
    let columns: Vec<usize> = (0..to).map(|x| x * from / to * 4).collect();
    let source = small.data();
    let mut last = usize::MAX;
    for y in 0..height {
        let row = y * rows / height;
        let start = y * to * 4;
        if row == last {
            large.data_mut().copy_within(start - to * 4..start, start);
            continue;
        }
        last = row;
        let line = &source[row * from * 4..(row + 1) * from * 4];
        let out = large.data_mut()[start..start + to * 4].as_chunks_mut::<4>().0;
        for (out, x) in out.iter_mut().zip(&columns) {
            // An edge is there or it isn't. Half of one would look like a blurry picture.
            let p = [line[*x], line[x + 1], line[x + 2], line[x + 3]];
            *out = match p[3] {
                0..110 => [0; 4],
                a => p.map(|c| (c as u32 * 255 / a as u32).min(255) as u8),
            };
        }
    }
}
