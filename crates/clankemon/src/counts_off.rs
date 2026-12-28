//! Takes the place of `counts.rs` in a program that was built without counting: nobody is asked, and nothing is sent.

use std::{panic::PanicHookInfo, path::PathBuf};

use clankemon_mind::Settings;
use gpui::App;

pub fn set_up(_: bool, _: &mut App) {}

pub fn crashed(_: &PanicHookInfo, _: &[String]) {}

pub fn is_there(_: &App) -> bool {
    false
}

pub fn is_on(_: &App) -> bool {
    false
}

pub fn is_forbidden(_: &App) -> bool {
    false
}

pub fn should_ask(_: &App) -> bool {
    false
}

pub fn asks(_: &mut App) {}

pub fn choose(_: bool, _: bool, _: &Settings, _: &mut App) {}

pub fn worked(_: &str, _: &Settings, _: &mut App) {}

pub fn hatched(_: &mut App) {}

pub fn do_not_track(_: &mut App) {}

pub fn examples(_: bool, _: &Settings) -> Vec<(&'static str, String)> {
    Vec::new()
}

pub fn sent(_: &App) -> Option<PathBuf> {
    None
}
