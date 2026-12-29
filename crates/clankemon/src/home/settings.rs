//! The settings, in four tabs. The tabs for the agents and the AI model have their own files.

use std::time::Duration;

use clankemon_art::Form;
use clankemon_desktop::autostart;
use clankemon_mind::{Per, Problem, Uses};
use gpui::{
    App, AppContext as _, ClipboardItem, Context, Div, Entity, FontWeight, IntoElement, ParentElement as _,
    SharedString, Styled as _, Subscription, Task, Window, div, prelude::FluentBuilder as _, px,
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
    kept::{self, Kept},
    log,
    menu::{self, BEHINDS, PROGRAM, SIZES, STARTS, start_with_windows},
    motion::LessMotion,
    music::{self, Music},
    options::Scene,
    saving::{TookCopy, Why},
    sound, updates,
};

/// Here, there's more room than in the menu.
const HIDES: &str =
    if cfg!(target_os = "macos") { menu::HIDES } else { "Hide it in screenshots and screen sharing" };
/// The first choice of less motion.
const LIKE: &str = if cfg!(target_os = "macos") {
    "Like your Mac"
} else if menu::ON_LINUX {
    "Like your desktop"
} else {
    "Like Windows"
};

const LESS_MOTION: [(LessMotion, &str); 3] =
    [(LessMotion::LikeWindows, LIKE), (LessMotion::Always, "Always"), (LessMotion::Never, "Never")];

/// Also in the small window that says why it can't start.
pub(super) const COPY_DETAILS: &str = "Copy details for a report";
const MORE: &str = "Write more into the logs";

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
                    "Your clankemon can\u{2019}t be saved, {} Don\u{2019}t quit until this line is gone.",
                    why.text()
                )
            }
            Self::TookCopy(copy) => copy.text(),
            Self::NoAgent => "No agent is connected yet, so nothing counts.".into(),
            Self::WrongKey => {
                "The key for the AI model doesn\u{2019}t work. Until it does, your eggs are guessed.".into()
            }
            Self::NoMoney => {
                "There\u{2019}s no money left for the AI model. Until there is, your eggs are guessed.".into()
            }
            Self::NoAnswer => {
                "The AI model doesn\u{2019}t answer. Until it does, your eggs are guessed.".into()
            }
            Self::NoAi => "There\u{2019}s no AI model yet, so your eggs are guessed.".into(),
            Self::OverLimit(per) => {
                format!(
                    "You\u{2019}ve reached your limit, so your eggs are guessed until the next {}.",
                    per.name()
                )
            }
        }
    }

    pub fn action(&self) -> &'static str {
        match self {
            Self::TookCopy(TookCopy { broken: Some(_), .. }) => "Show it",
            Self::CantSave(_) | Self::TookCopy(_) => "Open the folder",
            Self::NoAgent => "Connect one",
            Self::NoAi => "Choose one",
            Self::OverLimit(_) => "Change it",
            _ => "Fix it",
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
            _ => self.problem = Some("There\u{2019}s nothing saved yet.".into()),
        }
        cx.notify();
    }

    pub(super) fn settings(&mut self, tab: Tab, cx: &mut Context<Self>) -> Div {
        let trouble = self.trouble(cx).and_then(|trouble| trouble.tab());
        let labels = TABS.map(|t| (SharedString::from(t.name()), trouble == Some(t))).to_vec();
        let chosen = TABS.iter().position(|t| *t == tab).unwrap_or_default();
        let choose = cx.listener(|this: &mut Self, i: &usize, window, cx| {
            this.show(Page::Settings(TABS[*i]), window, cx);
        });
        v_flex()
            .child(title("Settings"))
            .child(parts::tabs("settings", labels, chosen, choose).pt(px(12.)).pb(px(22.)))
            .child(match tab {
                Tab::Agents => v_flex().child(self.agents(cx)).child(self.folders(cx).pt(px(36.))),
                Tab::Ai => self.ai(cx),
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
            &SIZES.map(|(_, name)| name),
            size,
            |i, _, cx| kept::change(cx, |kept| kept.height = Some(SIZES[*i].0 as f32)),
            cx,
        );
        let who = parts::segments(
            "who",
            &["Show the egg", "Show your clankemon"],
            Some(usize::from(kept.always_clankemon)),
            |i, _, cx| kept::change(cx, |kept| kept.always_clankemon = *i == 1),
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
        let mut desktop = vec![
            row("Size", sizes),
            row("While an egg matures", who),
            row("Background", behind),
            row("Less motion", less_motion),
        ];
        if !menu::ON_LINUX {
            desktop.extend([row("Always on top", on_top), row(HIDES, hides)]);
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
        let line = "Paste this command into it, and your clankemon shows up in a small pane beside you";
        rows(vec![explained("Next to your agent", line, buttons, cx)], cx)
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
            parts::small_button(Sign::Sound, "hear-music", if plays { "Stop" } else { "Hear some music" })
                .on_click(cx.listener(|this, _, _, cx| match this.settings.sample.take() {
                    Some(_) => cx.notify(),
                    None => this.play_sample(cx),
                }));
        let (kind, form, is_holo) = self.example(cx);
        let hear_chirp = parts::small_button(Sign::Sound, "hear-chirp", "Hear a chirp")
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
                    "When an egg hatches, when one grows up, and when two make an egg",
                    of_music,
                    cx,
                ),
                explained(
                    "Chirps",
                    "When one hatches, grows up or comes to your desktop, and when two are together",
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
        let folder = button("folder", "Open the folder")
            .outline()
            .on_click(cx.listener(|this, _, _, cx| this.open_folder(cx)));
        let copied =
            if self.settings.has_copied { (Sign::Check, "Copied") } else { (Sign::Copy, COPY_DETAILS) };
        let details = button_with(copied.0, "details", copied.1)
            .outline()
            .on_click(cx.listener(|this, _, _, cx| this.copy_details(cx)));
        let logs = button("logs", "Open the folder with the logs").outline().on_click(cx.listener(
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
        let report = updates::reports().map(|address| {
            button("report", "Report a problem").outline().on_click(move |_, _, cx| cx.open_url(&address))
        });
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
                            "You choose your first one again, and all your clankemon are gone. Their files \
                             move into a folder next to them, so you can still get them back.",
                        )
                        .button_props(
                            DialogButtonProps::default()
                                .ok_text("Start over")
                                .ok_variant(ButtonVariant::Danger)
                                .cancel_text("Keep them"),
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
        all.extend([
            row("Your clankemon and your settings", folder),
            explained(
                "Something\u{2019}s wrong?",
                "The details have your version, your system and the last lines of the logs. Nothing about your work",
                problem,
                cx,
            ),
            explained(MORE, "To find a problem that happens again and again", more, cx),
        ]);
        // Only a download has it. Whoever built it has the sources.
        all.extend(licenses().map(|file| {
            let open = button("licenses", "Open the licenses").outline();
            row("The work of others in it", open.on_click(move |_, _, cx| cx.open_with_system(&file)))
        }));
        all.extend(self.counting_row(cx));
        all.push(row("Start again with your first one", start_over));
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
