//! The settings, in four tabs. The tabs for the agents and the AI model have their own files.

use std::time::Duration;

use clankemon_art::Form;
use clankemon_desktop::{Monitor, autostart, screens};
use clankemon_mind::{Per, Problem, Uses};
use gpui::{
    App, AppContext as _, ClipboardItem, Context, Div, Entity, FontWeight, Hsla, InteractiveElement as _,
    IntoElement, ParentElement as _, SharedString, StatefulInteractiveElement as _, Styled as _,
    Subscription, Task, Window, div, prelude::FluentBuilder as _, px, rgb,
};
use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, WindowExt as _,
    button::{Button, ButtonVariant},
    dialog::DialogButtonProps,
    h_flex,
    slider::{Slider, SliderEvent, SliderState},
    switch::Switch,
    v_flex,
};

use super::{
    Home, Page,
    agents::hook_program,
    parts::{self, Sign, button, button_with, card, heading, note, text_of, title},
};
use crate::{
    companion,
    corner::{CORNERS, MARGINS},
    counts::{self, Kind},
    kept::{self, Kept},
    log, look,
    menu::{self, BEHINDS, PROGRAM, SIZES, STARTS, start_with_windows},
    motion::LessMotion,
    music::{self, Music},
    options::Scene,
    outline,
    saving::{TookCopy, Why},
    sound, updates,
};

/// Here, there's more room than in the menu.
const HIDES: &str =
    if cfg!(target_os = "macos") { menu::HIDES } else { "Hide in screenshots and screen sharing" };
/// A Mac has no tray.
const TRAY_ICON: &str = if cfg!(target_os = "macos") { "Menu bar icon" } else { "Tray icon" };
pub(super) const ONLY_WITH_AGENTS: &str = "Only show while an agent is running";
/// The first choice of less motion.
const LIKE: &str = "System setting";

const LESS_MOTION: [(LessMotion, &str); 3] =
    [(LessMotion::LikeWindows, LIKE), (LessMotion::Always, "Always"), (LessMotion::Never, "Never")];

/// Also in the small window that says why it can't start.
pub(super) const COPY_DETAILS: &str = "Copy diagnostic info";
const MORE: &str = "Detailed logging";

/// How much you see of what's greyed out.
const OFF: f32 = 0.5;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tab {
    Agents,
    Ai,
    Desktop,
    Program,
}

const TABS: [Tab; 4] = [Tab::Agents, Tab::Ai, Tab::Desktop, Tab::Program];

impl Tab {
    fn name(self) -> &'static str {
        match self {
            Self::Agents => "Agents",
            Self::Ai => "AI model",
            Self::Desktop => "Desktop and sound",
            Self::Program => "Program",
        }
    }
}

/// Why your clankemon aren't safe, why nothing counts, or why the eggs are guessed.
#[derive(Clone, Debug, PartialEq)]
pub enum Trouble {
    CantSave(Why),
    TookCopy(TookCopy),
    NoAgent,
    WrongKey,
    NoMoney,
    NoAnswer,
    NoAi,
    OverLimit(Per),
}

impl Trouble {
    /// Where you can fix it, if that's in the settings.
    pub fn tab(&self) -> Option<Tab> {
        match self {
            Self::CantSave(_) | Self::TookCopy(_) => None,
            Self::NoAgent => Some(Tab::Agents),
            _ => Some(Tab::Ai),
        }
    }

    pub fn text(&self) -> String {
        match self {
            Self::CantSave(why) => {
                format!(
                    "Your Clankemon can\u{2019}t be saved {} Don\u{2019}t quit until this is fixed.",
                    why.text()
                )
            }
            Self::TookCopy(copy) => copy.text(),
            Self::NoAgent => "No agent connected. Connect one to start finding eggs.".into(),
            Self::WrongKey => {
                "The API key for the AI model doesn\u{2019}t work. Until this is fixed, eggs are chosen by keywords.".into()
            }
            Self::NoMoney => {
                "Your AI model account is out of credit. Until this is fixed, eggs are chosen by keywords.".into()
            }
            Self::NoAnswer => {
                "The AI model isn\u{2019}t responding. Until this is fixed, eggs are chosen by keywords.".into()
            }
            Self::NoAi => "No AI model set up. Eggs are chosen by keywords, which is less accurate.".into(),
            Self::OverLimit(per) => {
                format!(
                    "AI limit reached. Eggs are chosen by keywords until the next {}.",
                    per.name()
                )
            }
        }
    }

    pub fn action(&self) -> &'static str {
        match self {
            Self::TookCopy(TookCopy { broken: Some(_), .. }) => "Show file",
            Self::CantSave(_) | Self::TookCopy(_) => "Open folder",
            Self::NoAgent => "Connect",
            Self::NoAi => "Set up",
            Self::OverLimit(_) => "Change limit",
            _ => "Fix",
        }
    }
}

/// Long enough to hear how loud the music is.
const SAMPLE: Duration = Duration::from_secs(4);

pub struct Settings {
    music: Entity<SliderState>,
    chirps: Entity<SliderState>,
    /// It plays so that you hear how loud it is, until the task ends it.
    sample: Option<(Music, Task<()>)>,
    /// Asking Windows takes a moment, so we remember the answer.
    pub(super) starts_with_windows: bool,
    /// The details for a report are on the clipboard, since a moment.
    has_copied: bool,
    /// The same for the command that shows it in a terminal: which of the buttons.
    copied_command: Option<usize>,
}

impl Settings {
    pub fn new(cx: &mut Context<Home>, subscriptions: &mut Vec<Subscription>) -> Self {
        let (music, chirps) = (kept::get(cx).music_volume, kept::get(cx).chirp_volume);
        // The lowest one can still be heard. To turn them off, there's the switch.
        let slider = |now: f32, cx: &mut Context<Home>| {
            cx.new(|_| SliderState::new().min(0.05).max(1.).step(0.01).default_value(now))
        };
        let (music, chirps) = (slider(music, cx), slider(chirps, cx));
        // You hear it while you move the slider, and nothing starts again in the middle.
        subscriptions.push(cx.subscribe(&music, |this, _, event: &SliderEvent, cx| {
            if let SliderEvent::Change(value) = event {
                let value = value.start();
                kept::change(cx, |kept| kept.music_volume = value);
            }
            if this.settings.sample.is_none() {
                this.play_sample(cx);
            }
        }));
        subscriptions.push(cx.subscribe(&chirps, |this, _, event: &SliderEvent, cx| {
            if let SliderEvent::Change(value) = event {
                let value = value.start();
                kept::change(cx, |kept| kept.chirp_volume = value);
            }
            let (kind, form, is_holo) = this.example(cx);
            sound::play_for_slider(&kind, form, is_holo, matches!(event, SliderEvent::Change(_)), cx);
        }));
        Self {
            music,
            chirps,
            sample: None,
            starts_with_windows: false,
            has_copied: false,
            copied_command: None,
        }
    }
}

impl Home {
    /// Only one at a time, the worst first.
    pub(super) fn trouble(&self, cx: &App) -> Option<Trouble> {
        let game = self.game.read(cx);
        if game.is_demo() {
            // Nobody wants to look at a demo that complains.
            return match game.scene {
                Some(Scene::FirstDay) => Some(Trouble::NoAgent),
                Some(Scene::Ready) => Some(Trouble::NoAnswer),
                _ => None,
            };
        }
        if let Some(why) = game.cant_save() {
            return Some(Trouble::CantSave(why.clone()));
        }
        if let Some(copy) = &kept::get(cx).took_copy {
            return Some(Trouble::TookCopy(copy.clone()));
        }
        // One in a Linux that doesn't run yet can't be seen. But then somebody has learned from it already.
        let has_agent = self.has_agent() != Some(false) || game.world.creatures().iter().any(|c| c.xp > 0.0);
        if !has_agent {
            return Some(Trouble::NoAgent);
        }
        match &game.ai_problem {
            Some(Problem::WrongKey) => return Some(Trouble::WrongKey),
            Some(Problem::NoMoney) => return Some(Trouble::NoMoney),
            Some(_) => return Some(Trouble::NoAnswer),
            None => {}
        }
        // Whoever turned it off doesn't want to hear about it.
        if game.ai().uses == Uses::Nothing {
            return None;
        }
        if game.ai().service().is_none() {
            return Some(Trouble::NoAi);
        }
        game.is_over_limit().then(|| Trouble::OverLimit(game.ai().limit.per))
    }

    /// You clicked on the button in the orange line.
    pub(super) fn fix(&mut self, trouble: &Trouble, window: &mut Window, cx: &mut Context<Self>) {
        match trouble {
            Trouble::CantSave(_) => self.open_folder(cx),
            Trouble::TookCopy(copy) => {
                match &copy.broken {
                    Some(file) if file.is_file() => cx.reveal_path(file),
                    _ => self.open_folder(cx),
                }
                // Now you know.
                kept::change(cx, |kept| kept.took_copy = None);
            }
            _ => {
                if let Some(tab) = trouble.tab() {
                    self.visit(Page::Settings(tab), window, cx);
                }
            }
        }
    }

    fn open_folder(&mut self, cx: &mut Context<Self>) {
        match kept::home() {
            Ok(folder) if folder.is_dir() => cx.open_with_system(&folder),
            _ => self.problem = Some("Nothing has been saved yet.".into()),
        }
        cx.notify();
    }

    pub(super) fn settings(&mut self, tab: Tab, cx: &mut Context<Self>) -> Div {
        let trouble = self.trouble(cx).and_then(|trouble| trouble.tab());
        let labels = TABS.map(|t| (SharedString::from(t.name()), None, trouble == Some(t))).to_vec();
        let chosen = TABS.iter().position(|t| *t == tab).unwrap_or_default();
        let choose = cx.listener(|this: &mut Self, i: &usize, window, cx| {
            this.show(Page::Settings(TABS[*i]), window, cx);
        });
        v_flex()
            .child(title("Settings"))
            .child(parts::tabs("settings", labels, chosen, choose, cx).pt(px(12.)).pb(px(22.)))
            .child(match tab {
                Tab::Agents => v_flex().child(self.agents(false, cx)).child(self.folders(cx).pt(px(36.))),
                Tab::Ai => self.ai(false, cx),
                Tab::Desktop => self.desktop(cx),
                Tab::Program => self.program(cx),
            })
    }

    /// What's in the right click on your desktop, with the same words.
    fn desktop(&mut self, cx: &mut Context<Self>) -> Div {
        let kept = kept::get(cx).clone();
        let height = kept.height.unwrap_or(companion::NORMAL).round() as u32;
        let size = SIZES.iter().position(|(h, _)| *h == height);
        let sizes = parts::segments(
            "size",
            &SIZES.iter().map(|(_, name)| *name).collect::<Vec<_>>(),
            size,
            |i, _, cx| kept::change(cx, |kept| kept.height = Some(SIZES[*i].0 as f32)),
            cx,
        );
        let who = parts::segments(
            "who",
            &["Show the egg", "Show your Clankemon"],
            Some(usize::from(kept.always_clankemon)),
            |i, _, cx| kept::change(cx, |kept| kept.always_clankemon = *i == 1),
            cx,
        );
        let icon = parts::segments(
            "tray-icon",
            &["Clankemon logo", "Your Clankemon"],
            Some(usize::from(kept.head_in_tray)),
            |i, _, cx| kept::change(cx, |kept| kept.head_in_tray = *i == 1),
            cx,
        );
        let behind = parts::segments(
            "behind",
            &BEHINDS.map(|(_, name)| name),
            BEHINDS.iter().position(|(b, _)| *b == kept.behind),
            |i, _, cx| kept::change(cx, |kept| kept.behind = BEHINDS[*i].0),
            cx,
        );
        let less_motion = parts::segments(
            "less-motion",
            &LESS_MOTION.map(|(_, name)| name),
            LESS_MOTION.iter().position(|(m, _)| *m == kept.less_motion),
            |i, _, cx| kept::change(cx, |kept| kept.less_motion = LESS_MOTION[*i].0),
            cx,
        );
        let on_top = Switch::new("on-top")
            .accessibility_label("Always on top")
            .checked(kept.on_top)
            .on_change(|on, _, cx| kept::change(cx, |kept| kept.on_top = *on));
        let hides = Switch::new("hides")
            .accessibility_label(HIDES)
            .checked(kept.hides_from_captures)
            .on_change(|on, _, cx| kept::change(cx, |kept| kept.hides_from_captures = *on));
        let only = Switch::new("only-with-agents")
            .accessibility_label(ONLY_WITH_AGENTS)
            .checked(kept.only_with_agents)
            .on_change(|on, _, cx| kept::change(cx, |kept| kept.only_with_agents = *on));
        let mut desktop = self.position(&kept, cx);
        desktop.extend([
            row("Size", sizes),
            row("While an egg matures", who),
            row("Background", behind),
            row("Reduce motion", less_motion),
            row(TRAY_ICON, icon),
            row(ONLY_WITH_AGENTS, only),
        ]);
        if !menu::ON_LINUX {
            desktop.push(match kept.is_huge() {
                true => row("Always on top", note("Huge stays behind your windows", cx)),
                false => row("Always on top", on_top),
            });
            desktop.push(row(HIDES, hides));
        }
        let desktop = rows(desktop, cx);
        v_flex()
            .gap(px(14.))
            .child(heading("On your desktop"))
            .child(desktop)
            .child(heading("In your terminal").pt(px(12.)))
            .child(self.in_terminal(cx))
            .child(heading("Sound").pt(px(12.)))
            .child(self.sounds(&kept, cx))
    }

    /// Which screen, which corner, and how far from the edges. Nothing where we can't move a window.
    fn position(&self, kept: &Kept, cx: &mut Context<Self>) -> Vec<Div> {
        let screens = screens();
        if screens.is_empty() {
            return vec![];
        }
        let anchor = kept.anchor.clone();
        let mut corners = vec!["Custom"];
        corners.extend(CORNERS.map(|(_, name)| name));
        let corner = anchor.as_ref().and_then(|a| CORNERS.iter().position(|(c, _)| *c == a.corner));
        let corners = parts::segments(
            "corner",
            &corners,
            Some(corner.map_or(0, |i| i + 1)),
            |i, _, cx| {
                kept::change(cx, |kept| match i.checked_sub(1) {
                    Some(i) => kept.anchor.get_or_insert_default().corner = CORNERS[i].0,
                    None => kept.anchor = None,
                });
            },
            cx,
        );
        let mut rows = Vec::new();
        if screens.len() > 1 {
            let chosen = anchor.as_ref().and_then(|a| a.screen(&screens));
            rows.push(row("Display", displays(&screens, chosen, cx)));
        }
        rows.push(row("Position", corners));
        if let Some(anchor) = anchor {
            let margins = parts::segments(
                "margin",
                &MARGINS.map(|(_, name)| name),
                MARGINS.iter().position(|(m, _)| *m == anchor.margin),
                |i, _, cx| {
                    kept::change(cx, |kept| kept.anchor.get_or_insert_default().margin = MARGINS[*i].0);
                },
                cx,
            );
            rows.push(row("Corner margin", margins));
        }
        rows
    }

    /// How to see it next to your agent. A Linux inside of Windows has another path to the same program.
    fn in_terminal(&self, cx: &mut Context<Self>) -> Div {
        let mut places = vec![None];
        places.extend(self.linuxes().into_iter().map(Some));
        let buttons = places.into_iter().enumerate().map(|(i, linux)| {
            let is_copied = self.settings.copied_command == Some(i);
            let label = linux.as_ref().map_or("Copy".into(), |linux| format!("Copy for {}", linux.name));
            let (sign, text) = if is_copied { (Sign::Check, "Copied".into()) } else { (Sign::Copy, label) };
            button_with(sign, ("command", i), text).outline().on_click(cx.listener(move |this, _, _, cx| {
                let program = match &linux {
                    Some(linux) => Ok(linux.program().to_string_lossy().into_owned()),
                    None => hook_program().map(|program| program.to_string_lossy().into_owned()),
                };
                this.problem = program.as_ref().err().map(|error| format!("{error:#}"));
                if let Ok(program) = program {
                    let text = command(&program, cfg!(windows) && linux.is_none());
                    // Otherwise, Windows doesn't hear that you're in tmux there.
                    let tells = if linux.is_some() { TELLS } else { "" };
                    let text = format!("{tells}{text}");
                    this.copy_command(i, text, cx);
                }
                cx.notify();
            }))
        });
        let buttons = h_flex().flex_wrap().gap(px(8.)).children(buttons.collect::<Vec<_>>());
        let line = "Run this command to show your Clankemon in a small pane";
        rows(vec![explained("Terminal pane", line, buttons, cx)], cx)
    }

    fn copy_command(&mut self, i: usize, text: String, cx: &mut Context<Self>) {
        cx.write_to_clipboard(ClipboardItem::new_string(text));
        self.settings.copied_command = Some(i);
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(Duration::from_secs(2)).await;
            this.update(cx, |this, cx| {
                this.settings.copied_command.take_if(|copied| *copied == i);
                cx.notify();
            })
        })
        .detach();
    }

    fn sounds(&self, kept: &Kept, cx: &mut Context<Self>) -> Div {
        let is_on = kept.sounds;
        let all = Switch::new("sounds")
            .accessibility_label("All sounds")
            .checked(is_on)
            .on_change(|on, _, cx| kept::change(cx, |kept| kept.sounds = *on));
        let music = Switch::new("music")
            .accessibility_label("Music")
            .checked(kept.music)
            .disabled(!is_on)
            .on_change(|on, _, cx| kept::change(cx, |kept| kept.music = *on));
        let chirps = Switch::new("chirps")
            .accessibility_label("Chirps")
            .checked(kept.chirps)
            .disabled(!is_on)
            .on_change(|on, _, cx| kept::change(cx, |kept| kept.chirps = *on));
        let plays = self.settings.sample.is_some();
        let hear_music =
            parts::small_button(Sign::Sound, "hear-music", if plays { "Stop" } else { "Play music" })
                .on_click(cx.listener(|this, _, _, cx| match this.settings.sample.take() {
                    Some(_) => cx.notify(),
                    None => this.play_sample(cx),
                }));
        let (kind, form, is_holo) = self.example(cx);
        let hear_chirp = parts::small_button(Sign::Sound, "hear-chirp", "Play chirp")
            .on_click(move |_, _, cx| sound::play(&kind, form, is_holo, cx));
        let volume = |slider, label, value: f32, hear: Button, has_volume: bool, switch, cx: &App| {
            let percent = note(format!("{:.0}%", value * 100.), cx).w(px(36.)).text_right();
            h_flex()
                .gap(px(12.))
                .child(
                    div()
                        .w(px(150.))
                        .when(!has_volume, |it| it.opacity(OFF))
                        .child(Slider::new(slider).accessibility_label(label).disabled(!has_volume)),
                )
                .child(percent.when(!has_volume, |it| it.opacity(OFF)))
                .child(hear.outline().disabled(!has_volume))
                .child(div().pl(px(8.)).child(switch))
        };
        let (has_music, has_chirps) = (is_on && kept.music, is_on && kept.chirps);
        let of_music =
            volume(&self.settings.music, "Music volume", kept.music_volume, hear_music, has_music, music, cx);
        let of_chirps = volume(
            &self.settings.chirps,
            "Chirp volume",
            kept.chirp_volume,
            hear_chirp,
            has_chirps,
            chirps,
            cx,
        );
        let explained = |label, line, control, cx: &App| {
            wide_row(words(label, line, cx).when(!is_on, |it| it.opacity(OFF)), control)
        };
        rows(
            vec![
                row("All sounds", all),
                explained(
                    "Music",
                    "Plays when an egg hatches, a Clankemon evolves, or breeding makes an egg",
                    of_music,
                    cx,
                ),
                explained(
                    "Chirps",
                    "Plays when a Clankemon hatches, evolves or comes to your desktop, and while breeding",
                    of_chirps,
                    cx,
                ),
            ],
            cx,
        )
    }

    /// Who calls so that you hear how loud it is.
    fn example(&self, cx: &App) -> (String, Form, bool) {
        let world = &self.game.read(cx).world;
        sound::example(world.companions().first().and_then(|id| world.creature(*id)))
    }

    fn play_sample(&mut self, cx: &mut Context<Self>) {
        self.settings.sample = music::sample(sound::chosen_music_volume(cx)).map(|music| {
            let ends = cx.spawn(async move |this, cx| {
                cx.background_executor().timer(SAMPLE).await;
                _ = this.update(cx, |this, cx| {
                    this.settings.sample = None;
                    cx.notify();
                });
            });
            (music, ends)
        });
        cx.notify();
    }

    /// Everything that helps with a problem, for whoever you want to send it to.
    fn copy_details(&mut self, cx: &mut Context<Self>) {
        // It reads the logs, and a disk can be slow.
        let made = cx.background_spawn(async { log::report() });
        cx.spawn(async move |this, cx| {
            let report = made.await;
            let shows = |this: &mut Self, has_copied, cx: &mut Context<Self>| {
                this.settings.has_copied = has_copied;
                cx.notify();
            };
            this.update(cx, |this, cx| {
                cx.write_to_clipboard(ClipboardItem::new_string(report));
                shows(this, true, cx);
            })?;
            cx.background_executor().timer(Duration::from_secs(2)).await;
            this.update(cx, |this, cx| shows(this, false, cx))
        })
        .detach();
    }

    fn program(&mut self, cx: &mut Context<Self>) -> Div {
        let starts = Switch::new("autostart")
            .accessibility_label(STARTS)
            .checked(self.settings.starts_with_windows)
            .on_change(cx.listener(|this, on: &bool, _, cx| {
                let done = start_with_windows(*on);
                this.settings.starts_with_windows = autostart::is_on(PROGRAM);
                this.problem = done.err().map(|error| format!("{error:#}"));
                cx.notify();
            }));
        let folder = button("folder", "Open folder")
            .outline()
            .on_click(cx.listener(|this, _, _, cx| this.open_folder(cx)));
        let copied =
            if self.settings.has_copied { (Sign::Check, "Copied") } else { (Sign::Copy, COPY_DETAILS) };
        let details = button_with(copied.0, "details", copied.1)
            .outline()
            .on_click(cx.listener(|this, _, _, cx| this.copy_details(cx)));
        let logs =
            button("logs", "Open log folder").outline().on_click(cx.listener(
                |this, _, _, cx| match log::file() {
                    Some(file) => cx.reveal_path(&file),
                    None => this.open_folder(cx),
                },
            ));
        let more = Switch::new("more-log").accessibility_label(MORE).checked(log::shows_more()).on_change(
            cx.listener(|this, on: &bool, _, cx| {
                this.problem = log::show_more(*on).err().map(|error| format!("{error:#}"));
                cx.notify();
            }),
        );
        let report = button("report", "Report a bug").outline();
        let report = match updates::reports() {
            _ if counts::takes_reports() => Some(report.on_click(
                cx.listener(|this, _, window, cx| this.visit(Page::Feedback(Kind::Bug), window, cx)),
            )),
            Some(address) => Some(report.on_click(move |_, _, cx| cx.open_url(&address))),
            None => None,
        };
        let problem = h_flex().flex_wrap().gap(px(8.)).child(details).child(logs).children(report);
        let start_over =
            button("start-over", "Start over").outline().on_click(cx.listener(|_, _, window, cx| {
                let home = cx.weak_entity();
                window.open_alert_dialog(cx, move |dialog, _, cx| {
                    let home = home.clone();
                    let theme = cx.theme();
                    dialog
                        .bg(theme.popover)
                        .confirm()
                        .title("Start over?")
                        .description(
                            "This removes all your Clankemon and eggs, and you choose a new starter. A backup is kept in the data folder.",
                        )
                        .button_props(
                            DialogButtonProps::default()
                                .ok_text("Start over")
                                .ok_variant(ButtonVariant::Danger)
                                .cancel_text("Cancel"),
                        )
                        .on_ok(move |_, window, cx| {
                            _ = home.update(cx, |home, cx| {
                                let done = home.game.update(cx, |game, cx| game.start_over(cx));
                                if let Err(error) = &done {
                                    log::failed("save", "can't start over", error);
                                }
                                home.go(Page::Home, window, cx);
                                home.problem = done.err().map(|error| format!("{error:#}"));
                            });
                            true
                        })
                });
            }));
        let version = note(env!("CARGO_PKG_VERSION"), cx);
        let mut all = vec![row(STARTS, starts), row("Version", version)];
        all.extend(self.updates_row(cx));
        all.push(self.diary_row(cx));
        all.extend([
            row("Data and settings", folder),
            explained(
                "Something\u{2019}s wrong?",
                "Includes your version, system and recent log lines. Nothing about your work.",
                problem,
                cx,
            ),
            explained(MORE, "For finding recurring problems", more, cx),
        ]);
        // Only a download has it. Whoever built it has the sources.
        all.extend(licenses().map(|file| {
            let open = button("licenses", "Open").outline();
            row("Licenses", open.on_click(move |_, _, cx| cx.open_with_system(&file)))
        }));
        all.extend(self.counting_row(cx));
        all.push(row("Reset everything", start_over));
        rows(all, cx)
    }
}

/// Beside the program on Windows. A Mac wants only programs there, and on Linux it's a folder for all programs.
fn licenses() -> Option<std::path::PathBuf> {
    let program = std::env::current_exe().ok()?;
    let folder = program.parent()?;
    let places = [folder.to_owned(), folder.join("../Resources"), folder.join("../share/clankemon")];
    places.map(|place| place.join("THIRD-PARTY-LICENSES.txt")).into_iter().find(|file| file.is_file())
}

/// Which variables of WSL our program gets.
const TELLS: &str = "WSLENV=$WSLENV:TMUX:TMUX_PANE:WSL_DISTRO_NAME ";

/// What you paste. A path with a space needs quotes, and in PowerShell, quotes alone would only print it.
fn command(program: &str, is_powershell: bool) -> String {
    let marks = if is_powershell { r"\:._-" } else { "/._-+" };
    let is_plain = |c: char| c.is_ascii_alphanumeric() || marks.contains(c);
    match (program.chars().all(is_plain), is_powershell) {
        (true, _) => format!("{program} show --pane"),
        (false, true) => format!("& '{}' show --pane", program.replace('\'', "''")),
        (false, false) => format!("'{}' show --pane", program.replace('\'', r"'\''")),
    }
}

/// With a line below that explains it.
fn words(label: &'static str, line: &'static str, cx: &App) -> Div {
    v_flex().gap(px(2.)).child(text_of(label, 13.5)).child(note(line, cx))
}

pub(super) fn explained(label: &'static str, line: &'static str, control: impl IntoElement, cx: &App) -> Div {
    wide_row(words(label, line, cx).flex_1().min_w(px(240.)), control)
}

/// Your screens as they stand next to each other. With your mouse on one, the real one gets a green line.
fn displays(screens: &[Monitor], chosen: Option<usize>, cx: &App) -> Div {
    let all = screens.iter().map(|s| s.area).reduce(|a, b| a.union(&b)).unwrap_or_default();
    let scale = (260. / all.size.width as f32).min(96. / all.size.height as f32);
    let real = |length: i32| px(length as f32 * scale);
    let tiles = screens.iter().cloned().enumerate().map(|(i, screen)| {
        let (area, name) = (screen.area, format!("Display {}", i + 1));
        let is_chosen = chosen == Some(i);
        let (hovered, hovered_name) = (screen.clone(), name.clone());
        let tile = h_flex()
            .justify_center()
            .size_full()
            .rounded(px(5.))
            .border_2()
            .border_color(rgb(if is_chosen { look::GOOD } else { look::EDGE }))
            .bg(if is_chosen { Hsla::from(rgb(look::GOOD)).opacity(0.14) } else { cx.theme().secondary })
            .child(text_of(format!("{}", i + 1), 15.).font_weight(FontWeight::SEMIBOLD));
        let tile = parts::clickable(tile, ("display", i), name.clone(), cx)
            .hover(|tile| tile.border_color(rgb(look::GOOD)))
            .on_hover(move |is_there, _, cx| {
                if *is_there {
                    outline::show(&hovered, hovered_name.clone(), cx);
                }
            })
            .on_click(move |_, _, cx| {
                outline::show(&screen, name.clone(), cx);
                kept::change(cx, |kept| {
                    kept.anchor.get_or_insert_default().screen = Some(screen.name.clone());
                });
            });
        div()
            .absolute()
            .left(real(area.left() - all.left()))
            .top(real(area.top() - all.top()))
            .w(real(area.size.width))
            .h(real(area.size.height))
            .p(px(1.))
            .child(tile)
    });
    div().relative().flex_none().w(real(all.size.width)).h(real(all.size.height)).children(tiles)
}

fn row(label: &'static str, control: impl IntoElement) -> Div {
    wide_row(text_of(label, 13.5).font_weight(FontWeight::NORMAL), control)
}

pub(super) fn wide_row(words: Div, control: impl IntoElement) -> Div {
    h_flex()
        .min_h(px(52.))
        .py(px(8.))
        .justify_between()
        .flex_wrap()
        .gap_x(px(24.))
        .gap_y(px(6.))
        .child(words)
        .child(control)
}

/// One card, with a line between its rows.
pub(super) fn rows(rows: Vec<Div>, cx: &App) -> Div {
    let border = cx.theme().border;
    let rows = rows.into_iter().enumerate();
    let rows = rows.map(|(i, row)| if i > 0 { row.border_t_1().border_color(border) } else { row });
    card(cx).px(px(20.)).children(rows)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_command_works_with_any_path() {
        assert_eq!(command(r"C:\Users\you\hook.exe", true), r"C:\Users\you\hook.exe show --pane");
        assert_eq!(
            command(r"C:\Users\Jo O'Neil\hook.exe", true),
            r"& 'C:\Users\Jo O''Neil\hook.exe' show --pane"
        );
        assert_eq!(command("/mnt/c/Users/you/hook.exe", false), "/mnt/c/Users/you/hook.exe show --pane");
        assert_eq!(command("/Users/Jo O'Neil/hook", false), r"'/Users/Jo O'\''Neil/hook' show --pane");
    }
}
