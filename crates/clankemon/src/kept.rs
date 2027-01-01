//! What we remember about our windows after a restart, in `~/.clankemon/window.json`. Your clankemon are in
//! another file.

use std::{
    path::PathBuf,
    time::{Duration, Instant},
};

use gpui::{App, Global};
use serde::{Deserialize, Serialize};

use crate::{
    corner::Anchor, diary::Diary, home::Step, motion::LessMotion, saving::TookCopy, updates::Updates,
};

/// While you drag a window, it changes all the time.
const SAVE: Duration = Duration::from_secs(1);

/// What's behind it. Without anything, you only see the creature.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Behind {
    #[default]
    Nothing,
    Light,
    Dark,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Kept {
    /// The middle of its feet. So another one with another size stands in the same place.
    pub feet: Option<(f32, f32)>,
    /// The name of the screen that it stands on. When screens have different zoom levels, two can have the same
    /// place.
    pub screen: Option<String>,
    /// The corner that it stays in, if you chose one. Otherwise, it stays where you put it.
    pub anchor: Option<Anchor>,
    /// How high a grown-up is, if you chose another size.
    pub height: Option<f32>,
    /// Your clankemon stays there while an egg matures. Otherwise, you see the egg.
    pub always_clankemon: bool,
    /// It hides while no agent runs.
    pub only_with_agents: bool,
    /// The icon in the tray is the head of your clankemon. Otherwise, it's our logo, which is easier to find.
    pub head_in_tray: bool,
    pub behind: Behind,
    pub on_top: bool,
    /// In screenshots, recordings and when you share your screen.
    pub hides_from_captures: bool,
    /// Without this, nothing makes a sound, whatever the next four say. Before there was music, this was the only
    /// switch, so whoever had turned it off still has silence.
    pub sounds: bool,
    pub music: bool,
    /// From 0 to 1, like the next one.
    pub music_volume: f32,
    /// Whether they call by themselves.
    pub chirps: bool,
    pub chirp_volume: f32,
    /// Nothing disturbs you until then, in milliseconds since 1970. Ask [`crate::quiet`] about it.
    pub quiet_until: Option<u64>,
    pub less_motion: LessMotion,
    /// What's written down about your work.
    pub diary: Diary,
    /// Where the big window was: left, top, width and height.
    pub window: Option<[f32; 4]>,
    /// The window says so until you've seen it, also after a restart.
    pub took_copy: Option<TookCopy>,
    /// A switch in the settings. Ask [`crate::updates`] about it.
    pub looks_for_updates: bool,
    pub updates: Updates,
    /// The step of the first start where you are. Nothing once you're through, and for everybody who was before it
    /// was remembered.
    pub setup: Option<Step>,
}

impl Kept {
    /// It fills the screen, and is behind all windows.
    pub fn is_huge(&self) -> bool {
        self.height.is_some_and(|height| height >= crate::menu::HUGE as f32)
    }
}

impl Default for Kept {
    fn default() -> Self {
        Self {
            feet: None,
            screen: None,
            anchor: None,
            height: None,
            always_clankemon: false,
            only_with_agents: true,
            head_in_tray: false,
            behind: Behind::Nothing,
            on_top: true,
            hides_from_captures: false,
            sounds: true,
            music: true,
            music_volume: 0.4,
            chirps: true,
            chirp_volume: 0.4,
            quiet_until: None,
            less_motion: LessMotion::LikeWindows,
            diary: Diary::Off,
            window: None,
            took_copy: None,
            looks_for_updates: true,
            updates: Updates::default(),
            setup: None,
        }
    }
}

/// Our own folder. Tests use another one.
pub fn home() -> anyhow::Result<PathBuf> {
    clankemon_events::home().ok_or_else(|| anyhow::anyhow!("this user has no home folder"))
}

/// Both windows use it, so there's only one.
struct Shared(Kept);

impl Global for Shared {}

struct Saved {
    kept: Kept,
    at: Instant,
    /// In the demo, nothing is saved.
    is_pretend: bool,
}

impl Global for Saved {}

pub fn set_up(is_pretend: bool, cx: &mut App) {
    let mut kept = load();
    if is_pretend {
        // Otherwise, nothing would happen in the demo.
        kept.quiet_until = None;
    }
    cx.set_global(Saved { kept: kept.clone(), at: Instant::now(), is_pretend });
    cx.set_global(Shared(kept));
}

pub fn get(cx: &App) -> &Kept {
    &cx.global::<Shared>().0
}

pub fn change(cx: &mut App, change: impl FnOnce(&mut Kept)) {
    let mut new = get(cx).clone();
    change(&mut new);
    // Whoever shows it only has to know when something is different.
    if new != *get(cx) {
        cx.global_mut::<Shared>().0 = new;
    }
}

/// Tells you when something has changed.
pub fn on_change<T: 'static>(
    cx: &mut gpui::Context<T>,
    then: impl FnMut(&mut T, &mut gpui::Context<T>) + 'static,
) -> gpui::Subscription {
    cx.observe_global::<Shared>(then)
}

/// The same for the whole program, as long as it runs.
pub fn on_any_change(cx: &mut App, then: impl FnMut(&mut App) + 'static) {
    cx.observe_global::<Shared>(then).detach();
}

/// Saves it if it has changed. Call this often.
pub fn save_changes(is_last: bool, cx: &mut App) {
    let (kept, saved) = (get(cx), cx.global::<Saved>());
    if saved.is_pretend || *kept == saved.kept || (!is_last && saved.at.elapsed() < SAVE) {
        return;
    }
    let kept = kept.clone();
    if let Err(error) = save(&kept) {
        crate::log::failed("save", "can't save where it stands", &error);
    }
    cx.set_global(Saved { kept, at: Instant::now(), is_pretend: false });
}

fn load() -> Kept {
    let Some(text) = home().ok().and_then(|f| std::fs::read(f.join("window.json")).ok()) else {
        return Kept::default();
    };
    read(&text).unwrap_or_else(|| {
        crate::log::warn("save", "window.json is broken, so it stands where it did at the beginning");
        Kept::default()
    })
}

fn read(text: &[u8]) -> Option<Kept> {
    let mut saved: serde_json::Value = serde_json::from_slice(text).ok()?;
    let all = saved.as_object_mut()?;
    // There was one volume for everything. Even older is a `volume` that nobody chose.
    if let Some(volume) = all.remove("cry_volume") {
        all.entry("music_volume").or_insert(volume.clone());
        all.entry("chirp_volume").or_insert(volume);
    }
    serde_json::from_value(saved).ok()
}

fn save(kept: &Kept) -> anyhow::Result<()> {
    let folder = home()?;
    std::fs::create_dir_all(&folder)?;
    // First a new file, so that a crash never leaves half of one.
    let new = folder.join("window.json.new");
    std::fs::write(&new, serde_json::to_vec_pretty(kept)?)?;
    std::fs::rename(new, folder.join("window.json"))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everything_is_saved() {
        let new = Kept {
            sounds: false,
            music: false,
            music_volume: 0.05,
            chirp_volume: 0.7,
            quiet_until: Some(1_798_300_800_000),
            less_motion: LessMotion::Always,
            took_copy: Some(TookCopy { day: 20_812, broken: Some("clankemon-broken.json".into()) }),
            ..Kept::default()
        };
        assert_eq!(read(&serde_json::to_vec(&new).unwrap()).unwrap(), new);
    }

    #[test]
    fn the_old_switch_and_the_old_volume_are_for_everything() {
        let off = read(br#"{"sounds": false, "cry_volume": 0.25, "on_top": false}"#).unwrap();
        let expected =
            Kept { sounds: false, music_volume: 0.25, chirp_volume: 0.25, on_top: false, ..Kept::default() };
        assert_eq!(off, expected);
        // From before there were cries.
        assert_eq!(read(br#"{"sounds": true, "volume": 0.6}"#).unwrap(), Kept::default());
        assert_eq!(read(b"{}").unwrap(), Kept::default());
        assert!(read(b"[]").is_none() && read(b"half of").is_none());
    }
}
