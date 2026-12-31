//! The two typefaces in the windows. They come along, so it looks the same on every system. What they don't have, such
//! as Japanese in a name of your own, comes from the system.

use std::borrow::Cow;

use gpui::App;

/// For names and titles. It has only one weight, and looks bad when the system makes it bolder.
pub const HEADING: &str = "Lilita One";
/// For everything else.
pub const TEXT: &str = "Figtree";

macro_rules! font {
    ($name:literal) => {
        include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/fonts/", $name))
    };
}

pub static LILITA: &[u8] = font!("LilitaOne-Regular.ttf");
pub static FIGTREE: &[u8] = font!("Figtree-SemiBold.ttf");
static OTHERS: [&[u8]; 3] =
    [font!("Figtree-Regular.ttf"), font!("Figtree-Medium.ttf"), font!("Figtree-Bold.ttf")];

pub fn set_up(cx: &App) {
    let all = [LILITA, FIGTREE].into_iter().chain(OTHERS).map(Cow::Borrowed).collect();
    if let Err(error) = cx.text_system().add_fonts(all) {
        // The system's own is still there.
        clankemon_events::log::failed("start", "can't use our fonts", &error);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn they_have_the_names_and_letters_that_we_need() {
        for (name, file) in [(HEADING, LILITA), (TEXT, FIGTREE)] {
            let face = ttf_parser::Face::parse(file, 0).unwrap();
            let names: Vec<_> = face.names().into_iter().filter_map(|it| it.to_string()).collect();
            assert!(names.iter().any(|it| it == name), "{names:?}");
            let missing: String =
                "AZaz09\u{2019}?!&-.,\u{e9}".chars().filter(|c| face.glyph_index(*c).is_none()).collect();
            assert_eq!(missing, "", "{name}");
        }
    }
}
