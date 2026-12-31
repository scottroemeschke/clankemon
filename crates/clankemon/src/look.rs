//! The colors of the windows. They're dark and calm, so that the creatures shine.

use gpui::{App, Hsla, rgb};
use gpui_kit::component::{Theme, ThemeMode};

use crate::fonts;

/// Only for what's complete, new or ready.
pub const GOLD: u32 = 0xe0b354;
pub const ON_GOLD: u32 = 0x1b1608;
pub const GOLDEN_CARD: u32 = 0x1d1c22;
pub const WARN: u32 = 0xe8a23d;
pub const WARN_CARD: u32 = 0x211c14;
pub const BAD: u32 = 0xf0616d;
/// The hearts of two that are together.
pub const LOVE: u32 = 0xff7eb0;
pub const GOOD: u32 = 0x5fcf8f;
/// While something is being connected.
pub const BUSY: u32 = 0xf2d04b;
/// Quieter than quiet text.
pub const DIM: u32 = 0x5d6280;
pub const EDGE: u32 = 0x343950;
/// What you can click, and who's on your desktop.
pub const VIOLET: u32 = 0x8b7dfa;
/// The part of a bar that's still missing.
pub const TRACK: u32 = 0x2a2f45;
/// A place for somebody that you don't know.
pub const HOLE: u32 = 0x0a0b11;
/// The edge of a holo.
pub const RAINBOW: [u32; 4] = [0xff8fb1, 0xffd76a, 0x7de3c3, 0x8fa8ff];

pub fn set_up(cx: &mut App) {
    if !cx.has_global::<Theme>() {
        gpui_kit::init(cx);
    }
    fonts::set_up(cx);
    Theme::change(ThemeMode::Dark, None, cx);
    Theme::update(cx, |theme| {
        theme.font_family = fonts::TEXT.into();
        let c = |hex: u32| -> Hsla { rgb(hex).into() };
        theme.background = c(0x11131b);
        theme.foreground = c(0xeceef8);
        theme.sidebar = c(0x0c0d14);
        theme.border = c(0x262a3a);
        theme.muted = c(0x191c28);
        theme.muted_foreground = c(0x9197b3);
        theme.list_hover = c(0x1e2230);
        theme.secondary = c(0x222636);
        theme.secondary_hover = c(0x2a2f43);
        theme.secondary_active = c(0x30364c);
        theme.secondary_foreground = c(0xeceef8);
        theme.primary = c(0x7c6cf5);
        theme.primary_hover = c(0x8b7dfa);
        theme.primary_active = c(0x6c5ce6);
        theme.primary_foreground = c(0xffffff);
        // Buttons have their own colors.
        theme.button_primary = theme.primary;
        theme.button_primary_hover = theme.primary_hover;
        theme.button_primary_active = theme.primary_active;
        theme.button_primary_foreground = theme.primary_foreground;
        theme.button_secondary = theme.secondary;
        theme.button_secondary_hover = theme.secondary_hover;
        theme.button_secondary_active = theme.secondary_active;
        theme.button_secondary_foreground = theme.secondary_foreground;
        // The golden one, for the best moments.
        theme.button_warning = c(GOLD);
        theme.button_warning_hover = c(0xecc26a);
        theme.button_warning_active = c(0xc99d43);
        theme.button_warning_foreground = c(ON_GOLD);
        theme.switch = c(0x343950);
        theme.switch_thumb = c(0xeceef8);
        theme.progress_bar = c(VIOLET);
        theme.slider_bar = c(VIOLET);
        theme.slider_thumb = c(0xeceef8);
        theme.tab_foreground = c(0x9197b3);
        theme.tab_active_foreground = c(0xeceef8);
        theme.tab_bar_segmented = c(0x0c0d14);
        theme.popover = c(0x1b1d28);
        theme.popover_foreground = c(0xeceef8);
        theme.accent = c(0x262b3d);
        theme.link = c(VIOLET);
        theme.link_hover = c(0xa79cfc);
        theme.scrollbar_thumb = c(EDGE);
        theme.radius_lg = gpui::px(10.);
        theme.ring = c(0x8b7dfa);
        theme.input = c(EDGE);
    });
    // The chosen one of several is lighter than the rest. The page has its own color.
    Theme::global_mut(cx).tokens.background = Hsla::from(rgb(0x222636)).into();
}
