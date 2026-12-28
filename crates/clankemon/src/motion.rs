//! Less motion, for whoever gets dizzy or distracted by it: everybody holds still, and only fades from one pose to the
//! next.

use std::time::Duration;

use clankemon_desktop::has_animations;
use gpui::{App, Global};
use serde::{Deserialize, Serialize};

use crate::kept;

/// How often it looks if you've changed it in Windows.
const LOOKS: Duration = Duration::from_secs(1);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LessMotion {
    #[default]
    LikeWindows,
    Always,
    Never,
}

impl LessMotion {
    fn is_on(self, windows_has_animations: bool) -> bool {
        match self {
            Self::LikeWindows => !windows_has_animations,
            Self::Always => true,
            Self::Never => false,
        }
    }
}

/// Whether Windows shows animations.
struct OfWindows(bool);

impl Global for OfWindows {}

pub fn set_up(cx: &mut App) {
    cx.set_global(OfWindows(has_animations()));
    cx.spawn(async move |cx| {
        loop {
            cx.background_executor().timer(LOOKS).await;
            cx.update(|cx| {
                let new = has_animations();
                if cx.global::<OfWindows>().0 != new {
                    cx.set_global(OfWindows(new));
                }
            });
        }
    })
    .detach();
}

pub fn is_less(cx: &App) -> bool {
    kept::get(cx).less_motion.is_on(cx.try_global::<OfWindows>().is_none_or(|windows| windows.0))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn your_choice_here_wins_over_the_one_in_windows() {
        for has_animations in [true, false] {
            assert_eq!(LessMotion::LikeWindows.is_on(has_animations), !has_animations);
            assert!(LessMotion::Always.is_on(has_animations));
            assert!(!LessMotion::Never.is_on(has_animations));
        }
        assert_eq!(LessMotion::default(), LessMotion::LikeWindows);
    }
}
