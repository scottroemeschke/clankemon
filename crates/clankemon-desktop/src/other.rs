//! Windows and macOS have their own. On other systems, this only makes the code compile, for quick checks.

use gpui::{Bounds, Point, Window};

use crate::{Entry, Layer, Near, Spot};

pub struct Desktop;

pub struct Menu;

impl Menu {
    pub fn open(&self) {}
}

impl Desktop {
    pub fn new(_: &Window, _: &'static str, _: &[Entry], _: bool) -> Self {
        Self
    }
    pub fn hide_from_captures(&self, _: bool) {}
    pub fn stack(&mut self, _: Layer) {}
    pub fn choice(&self) -> Option<String> {
        None
    }
    /// You chose *Show or hide*, and not something else that hides it for a while.
    pub fn is_hidden_by_you(&self) -> bool {
        false
    }
    pub fn rest(&mut self, _: bool) {}
    pub fn rests(&self) -> bool {
        false
    }
    pub fn area(&self) -> Option<Bounds<i32>> {
        None
    }
    pub fn move_to(&self, _: Bounds<i32>) -> impl FnOnce() + 'static {
        || {}
    }

    pub fn toggle_hidden(&mut self) {}
    pub fn is_visible(&mut self) -> bool {
        true
    }
    pub fn do_not_disturb(&self) -> bool {
        false
    }
    pub fn is_dragging(&self) -> bool {
        false
    }
    pub fn start_drag(&self) {}
    pub fn let_clicks_through(&mut self, _: impl Fn(i32, i32) -> bool) {}
    pub fn show_in_tray(&mut self, _: usize) {}
    pub fn set_tray_menu(&self, _: &[Entry]) {}
    pub fn set_tray_picture(&mut self, _: Option<Vec<u8>>) {}
    pub fn resize(&self, _: f32, _: f32, _: f32) -> impl FnOnce() + 'static {
        || {}
    }
    pub fn place(&self, _: Bounds<i32>) -> impl FnOnce() + 'static {
        || {}
    }
    pub fn menu(&self, _: &[Entry]) -> Option<Menu> {
        Some(Menu)
    }
    pub fn usage(&self, _: f32) -> String {
        String::new()
    }
}

pub fn bring_to_front(_: &[u32]) -> bool {
    false
}

pub fn let_others_come_to_front() {}

pub fn tell(_: &str, _: &str) {}

pub fn spot(_: Option<Point<i32>>) -> Option<Spot> {
    None
}

pub fn screens() -> Vec<crate::Monitor> {
    Vec::new()
}

pub fn has_animations() -> bool {
    true
}

pub fn darken_title_bar(_: &Window) {}

pub fn tray_size() -> u32 {
    crate::TRAY_ICON
}

pub struct Popup;

impl Popup {
    pub fn new(_: &Window, _: bool) -> Self {
        Self
    }
    pub fn show(&self, _: Bounds<i32>, _: bool) -> impl FnOnce() + use<> {
        || {}
    }
    pub fn near(&mut self) -> Option<Near> {
        None
    }
    pub fn let_clicks_through(&mut self, _: bool) {}
}
