//! Takes the place of `counts.rs` in a program that was built without counting: nobody is asked, and nothing is sent. To
//! report something, there's our page at GitHub.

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

pub const LONGEST_TEXT: usize = 0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Bug,
    Wish,
}

#[expect(dead_code, reason = "nobody answers here")]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReportAnswer {
    Arrived,
    Later,
    Refused,
}

#[derive(Clone)]
pub struct Report;

impl Report {
    pub fn new(_: &str, _: Option<&str>) -> Self {
        Self
    }

    pub fn send(&self, _: Kind) -> ReportAnswer {
        ReportAnswer::Refused
    }
}

pub fn about_report() -> String {
    String::new()
}

pub fn length_of_report(_: &str) -> usize {
    0
}

pub fn takes_reports() -> bool {
    false
}
