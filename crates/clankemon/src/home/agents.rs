//! The agents that you connect, and the folders where nobody looks. The same page is step 2 of the first start.

use std::{
    collections::HashMap,
    ffi::OsStr,
    path::{Path, PathBuf},
    time::Duration,
};

use clankemon_desktop::autostart;
use clankemon_events::{
    Settings as Rules,
    plugins::{self, Harness, beside_prompt},
    settings::change_list,
    wsl::{self, Linux},
};
use gpui::{
    AppContext as _, Context, Div, ParentElement as _, PathPromptOptions, StatefulInteractiveElement as _,
    Styled as _, px, rgb,
};
use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, Selectable as _, alert::Alert, button::ButtonVariants as _, h_flex,
    switch::Switch, v_flex,
};

use super::{
    Home,
    parts::{self, Sign, button, dot, heading, note, strong, text_of},
};
use crate::{log, look, menu::PROGRAM, separate::is_separate};

/// Somebody can connect one outside of our window, too.
const LOOK: Duration = Duration::from_secs(5);
const BESIDE: &str = "Show next to the Claude Code prompt";

pub struct Agents {
    /// Those on this computer. `None` until we've looked for the first time.
    here: Option<Vec<Agent>>,
    /// Those in a Linux inside of Windows.
    in_linux: Option<Vec<Agent>>,
    versions: HashMap<String, Version>,
    /// The agent whose connection is explained now.
    explained: Option<String>,
    blocked: Vec<String>,
}

/// An agent, and where it runs.
#[derive(Clone)]
struct Agent {
    harness: &'static Harness,
    linux: Option<Linux>,
    is_installed: bool,
    is_connected: bool,
    /// Whether your clankemon also stands beside its prompt. Only Claude Code has room for that.
    is_beside: Option<bool>,
}

/// What we know about the version of a harness, before we connect.
enum Version {
    Asking,
    TooOld(String),
    /// Connecting or disconnecting didn't work, and nothing has changed.
    Failed(String),
}

impl Agents {
    pub fn new(cx: &Context<Home>) -> Self {
        Self {
            here: None,
            in_linux: None,
            versions: HashMap::new(),
            explained: cx.global::<crate::Chosen>().0.explain.clone(),
            blocked: Vec::new(),
        }
    }

    fn change(&mut self, id: &str, change: impl FnOnce(&mut Agent)) {
        let mut all = [&mut self.here, &mut self.in_linux].into_iter().flatten().flatten();
        if let Some(agent) = all.find(|agent| agent.id() == id) {
            change(agent);
        }
    }
}

impl Home {
    /// `None` while we don't know it yet.
    pub(super) fn has_agent(&self) -> Option<bool> {
        let has = |agents: &Option<Vec<Agent>>| agents.as_ref().map(|a| a.iter().any(|a| a.is_connected));
        match (has(&self.agents.here), has(&self.agents.in_linux)) {
            (Some(true), _) | (_, Some(true)) => Some(true),
            (Some(false), Some(false)) => Some(false),
            _ => None,
        }
    }

    /// Looks at the settings of the agents on this computer, in the background.
    pub(super) fn look_for_agents(&mut self, cx: &mut Context<Self>) {
        let look = cx.background_spawn(async {
            let here = plugins::all().iter().map(|harness| Agent {
                harness,
                linux: None,
                is_installed: harness.is_installed(),
                is_connected: harness.is_connected(),
                is_beside: has_room(harness).then(|| beside_prompt::is_on(None)),
            });
            let blocked = Rules::load().map(|rules| rules.read.block_projects);
            (here.collect::<Vec<_>>(), blocked, autostart::is_on(PROGRAM))
        });
        cx.spawn(async move |this, cx| {
            let (here, blocked, starts) = look.await;
            this.update(cx, |this, cx| {
                this.agents.here = Some(here);
                this.settings.starts_with_windows = starts;
                match blocked {
                    Ok(blocked) => this.agents.blocked = blocked,
                    Err(error) => {
                        log::failed("agents", "config.toml can't be read", &error);
                        this.problem = Some(format!("{error:#}"));
                    }
                }
                cx.notify();
            })
        })
        .detach();
    }

    pub(super) fn keep_looking_for_agents(&mut self, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            while this.update(cx, |this, cx| this.look_for_agents(cx)).is_ok() {
                cx.background_executor().timer(LOOK).await;
            }
        })
        .detach();
    }

    /// Looks for agents in a Linux inside of Windows, in the background. That takes a moment.
    pub(super) fn look_into_linux(&mut self, cx: &mut Context<Self>) {
        let updates = !cx.global::<crate::Chosen>().0.saves_nothing() && !is_separate();
        let found = cx.background_spawn(async move {
            let Ok(program) = hook_program() else { return Vec::new() };
            let all = wsl::running(&program).into_iter();
            let agents = all.flat_map(|linux| plugins::all().iter().map(move |h| (h, linux.clone())));
            let agents = agents.filter(|(harness, linux)| harness.is_installed_in(linux));
            agents
                .map(|(harness, linux)| Agent {
                    is_installed: true,
                    is_connected: harness.is_connected_in(&linux),
                    is_beside: has_room(harness).then(|| {
                        if updates {
                            update_beside_prompt(Some(&linux));
                        }
                        beside_prompt::is_on(Some(&linux))
                    }),
                    harness,
                    linux: Some(linux),
                })
                .collect::<Vec<_>>()
        });
        cx.spawn(async move |this, cx| {
            let found = found.await;
            let all: Vec<_> = found.iter().map(|agent| (agent.harness.id, agent.is_connected)).collect();
            if !all.is_empty() {
                let all =
                    all.iter().map(|(id, is)| format!("{id} {}", if *is { "is connected" } else { "isn't" }));
                log::about("agents in Linux", all.collect::<Vec<_>>().join(", "));
            }
            this.update(cx, |this, cx| {
                this.agents.in_linux = Some(found);
                cx.notify();
            })
        })
        .detach();
    }

    /// Every Linux inside of Windows that has an agent.
    pub(super) fn linuxes(&self) -> Vec<Linux> {
        let mut all: Vec<_> = self.agents.in_linux.iter().flatten().filter_map(|a| a.linux.clone()).collect();
        all.dedup();
        all
    }

    /// The agents that this computer has. If there's none, all of them, so that you see what works.
    /// During the setup, there's only what you need to connect one.
    pub(super) fn agents(&self, is_setup: bool, cx: &mut Context<Self>) -> Div {
        let lists = [&self.agents.here, &self.agents.in_linux];
        let mut agents: Vec<_> = lists.into_iter().flatten().flatten().cloned().collect();
        let has = |a: &Agent| a.is_connected || a.is_installed;
        if agents.iter().any(has) {
            agents.retain(has);
        }
        let rows: Vec<_> =
            agents.into_iter().enumerate().map(|(i, agent)| self.agent(i, agent, is_setup, cx)).collect();
        super::settings::rows(rows, cx).py(px(4.))
    }

    fn agent(&self, i: usize, agent: Agent, is_setup: bool, cx: &mut Context<Self>) -> Div {
        let (harness, connected) = (agent.harness, agent.is_connected);
        let version = self.agents.versions.get(&agent.id());
        let asking = matches!(version, Some(Version::Asking));
        let (name, id) = (agent.name(), agent.id());
        let is_explained = self.agents.explained.as_ref() == Some(&id);
        let info =
            parts::small_button(Sign::Info, ("explain", i), format!("How the connection to {name} works"))
                .selected(is_explained)
                .text_color(cx.theme().muted_foreground)
                .on_click(cx.listener(move |this, _, _, cx| {
                    let old = this.agents.explained.take();
                    this.agents.explained = (old.as_ref() != Some(&id)).then(|| id.clone());
                    cx.notify();
                }));
        let explanation = is_explained.then(|| explanation(&agent, cx));
        let heard = self.game.read(cx).heard.get(harness.id).copied();
        let too_old = match version {
            Some(Version::TooOld(version)) if !connected => {
                Some(format!("Version {version} is too old. Update it with:  {}", harness.update))
            }
            _ => None,
        };
        let color = match (&too_old, asking, connected) {
            (Some(_), ..) => look::WARN,
            (_, true, _) => look::BUSY,
            (_, _, true) => look::GOOD,
            _ => look::EDGE,
        };
        // Without a line, it isn't connected. The button says so.
        let line = match (too_old, connected, heard) {
            (Some(text), ..) => Some(text_of(text, 12.5).text_color(rgb(look::WARN))),
            (_, true, Some(at)) => Some(note(format!("Last activity: {}", ago(at)), cx)),
            (_, true, None) if !harness.after_connecting.is_empty() => {
                Some(note(harness.after_connecting, cx))
            }
            _ => None,
        };
        let failed = match version {
            Some(Version::Failed(problem)) => {
                let title = format!("{} wasn\u{2019}t changed", harness.name);
                Some(Alert::error(("failed", i), problem.clone()).title(title))
            }
            _ => None,
        };
        let beside = agent.is_beside.filter(|_| connected && !is_setup);
        let beside = beside.map(|is_on| self.beside(i, agent.clone(), is_on, cx));
        let label = if connected { "Disconnect" } else { "Connect" };
        let change = button(("change", i), label).accessibility_label(format!("{label} {name}"));
        let change = if connected { change.outline() } else { change.primary() };
        let change = change
            .loading(asking)
            .disabled(asking)
            .on_click(cx.listener(move |this, _, _, cx| this.change(agent.clone(), cx)));
        v_flex()
            .py(px(12.))
            .gap(px(12.))
            .child(
                h_flex()
                    .min_h(px(40.))
                    .gap(px(14.))
                    .child(
                        v_flex()
                            .flex_1()
                            .min_w_0()
                            .child(
                                h_flex()
                                    .h(px(22.))
                                    .gap(px(4.))
                                    .child(dot(color).mr(px(10.)))
                                    .child(strong(name).text_size(px(14.)))
                                    .child(info),
                            )
                            .children(line.map(|line| line.pl(px(22.)))),
                    )
                    .child(change),
            )
            .children(explanation)
            .children(failed)
            .children(beside)
    }

    /// Whether it also stands beside the prompt of this agent.
    fn beside(&self, i: usize, agent: Agent, is_on: bool, cx: &mut Context<Self>) -> Div {
        let version = self.agents.versions.get(&agent.id_beside());
        let (line, is_wrong) = match version {
            Some(Version::TooOld(version)) => {
                let needs = beside_prompt::OLDEST;
                let update = agent.harness.update;
                (format!("You have version {version}, and it needs {needs}. Update it with:  {update}"), true)
            }
            Some(Version::Failed(problem)) => (format!("That didn\u{2019}t work: {problem}"), true),
            _ if is_on => {
                ("Applies to new sessions. Type /clankemon there to hide or show it.".into(), false)
            }
            _ => ("A small text version of your Clankemon. Uses no tokens.".into(), false),
        };
        let switch = Switch::new(("beside", i))
            .accessibility_label(format!("{BESIDE}: {}", agent.name()))
            .checked(is_on)
            .disabled(matches!(version, Some(Version::Asking)))
            .on_change(cx.listener(move |this, on: &bool, _, cx| this.turn_beside(agent.clone(), *on, cx)));
        let line = if is_wrong { text_of(line, 12.5).text_color(rgb(look::WARN)) } else { note(line, cx) };
        let words = v_flex().flex_1().min_w_0().child(text_of(BESIDE, 13.)).child(line);
        // Below the name, not below the dot.
        h_flex().pl(px(22.)).gap(px(14.)).child(words).child(switch)
    }

    fn turn_beside(&mut self, agent: Agent, on: bool, cx: &mut Context<Self>) {
        let (id, id_beside) = (agent.id(), agent.id_beside());
        self.agents.versions.insert(id_beside.clone(), Version::Asking);
        let done = cx.background_spawn(async move {
            let linux = agent.linux.as_ref();
            if on { beside_prompt::turn_on(linux) } else { beside_prompt::turn_off(linux).map(|()| None) }
        });
        cx.spawn(async move |this, cx| {
            let done = done.await;
            this.update(cx, |this, cx| {
                this.agents.versions.remove(&id_beside);
                match done {
                    Ok(None) => {
                        log::info("agents", format_args!("beside the prompt: {on}"));
                        this.agents.change(&id, |agent| agent.is_beside = Some(on));
                    }
                    Ok(Some(version)) => {
                        log::warn("agents", format_args!("too old to be beside the prompt: {version}"));
                        this.agents.versions.insert(id_beside, Version::TooOld(version));
                    }
                    Err(error) => {
                        log::failed("agents", "can't change who's beside the prompt", &error);
                        this.agents.versions.insert(id_beside, Version::Failed(format!("{error:#}")));
                    }
                }
                cx.notify();
            })
        })
        .detach();
        cx.notify();
    }

    /// Connects or disconnects. Before connecting, it asks the harness for its version. All of that can take
    /// a second, so it happens in the background.
    fn change(&mut self, agent: Agent, cx: &mut Context<Self>) {
        let id = agent.id();
        self.agents.versions.insert(id.clone(), Version::Asking);
        // A Linux can have any name, so the log doesn't say it.
        let place = if agent.linux.is_some() { " in a Linux" } else { "" };
        let (name, does) = (agent.harness.id, if agent.is_connected { "disconnected" } else { "connected" });
        let done = cx.background_spawn(async move { agent.change() });
        cx.spawn(async move |this, cx| {
            let done = done.await;
            this.update(cx, |this, cx| {
                this.agents.versions.remove(&id);
                this.problem = None;
                match done {
                    Ok(Some(version)) => {
                        log::warn("agents", format_args!("{name}{place} is too old: {version}"));
                        this.agents.versions.insert(id, Version::TooOld(version));
                    }
                    Ok(None) => {
                        log::info("agents", format_args!("you {does} {name}{place}"));
                        this.agents.change(&id, |agent| {
                            agent.is_connected = !agent.is_connected;
                            agent.is_beside = agent.is_beside.map(|_| false);
                        });
                    }
                    Err(error) => {
                        log::failed(
                            "agents",
                            format_args!("can't change the settings of {name}{place}"),
                            &error,
                        );
                        this.agents.versions.insert(id, Version::Failed(format!("{error:#}")));
                    }
                }
                cx.notify();
            })
        })
        .detach();
        cx.notify();
    }

    /// Folders where nothing counts, and that nobody ever hears about.
    pub(super) fn folders(&self, cx: &mut Context<Self>) -> Div {
        let blocked = self.agents.blocked.iter().enumerate();
        let mut rows: Vec<_> = blocked
            .map(|(i, folder)| {
                let name = shown(folder);
                let away = parts::small_button(Sign::Close, ("look-again", i), format!("Remove {name}"))
                    .text_color(cx.theme().muted_foreground)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        let mut new = this.agents.blocked.clone();
                        new.remove(i);
                        this.block(new, cx);
                    }));
                h_flex()
                    .h(px(40.))
                    .gap(px(12.))
                    .justify_between()
                    .child(text_of(name, 13.).truncate())
                    .child(away)
            })
            .collect();
        let add = parts::link("add-folder", "+  Add a folder", cx).on_click(cx.listener(|_, _, _, cx| {
            let options = PathPromptOptions { files: false, directories: true, multiple: true, prompt: None };
            let chosen = cx.prompt_for_paths(options);
            cx.spawn(async move |this, cx| {
                let Ok(Ok(Some(folders))) = chosen.await else { return };
                _ = this.update(cx, |this, cx| {
                    let mut new = this.agents.blocked.clone();
                    let folders = folders.iter().map(|f| f.to_string_lossy().into_owned());
                    new.extend(folders.filter(|f| !this.agents.blocked.contains(f)).collect::<Vec<_>>());
                    this.block(new, cx);
                });
            })
            .detach();
        }));
        rows.push(h_flex().h(px(40.)).child(add));
        v_flex()
            .gap(px(14.))
            .child(h_flex().gap(px(6.)).child(heading("Folder blacklist")).child(parts::info(
                "about-blacklist",
                "Clankemon ignores all agent activity in these folders. It doesn\u{2019}t count toward eggs or levels, and \
                 none of it is sent to an AI model.",
                cx,
            )))
            .child(super::settings::rows(rows, cx))
    }

    fn block(&mut self, folders: Vec<String>, cx: &mut Context<Self>) {
        match change_list("read", "block_projects", &folders) {
            Ok(()) => (self.agents.blocked, self.problem) = (folders, None),
            Err(error) => {
                log::failed("agents", "can't change which folders it never looks at", &error);
                self.problem = Some(format!("{error:#}"));
            }
        }
        cx.notify();
    }
}

/// `\\wsl.localhost\Ubuntu\home\me\notes` is "~/notes in Ubuntu".
fn shown(folder: &str) -> String {
    let path = folder.replace('/', "\\");
    let linux = ["\\\\wsl.localhost\\", "\\\\wsl$\\"].iter().find_map(|start| path.strip_prefix(start));
    let Some((linux, path)) = linux.and_then(|rest| rest.split_once('\\')) else { return folder.into() };
    let path = match path.strip_prefix("home\\") {
        Some(rest) => rest.split_once('\\').map_or("~".to_string(), |(_, rest)| format!("~\\{rest}")),
        None => format!("\\{path}"),
    };
    format!("{} in {linux}", path.replace('\\', "/"))
}

fn ago(at: u64) -> String {
    let minutes = crate::game::now().ms.saturating_sub(at) / 60_000;
    match minutes {
        0 => "just now".into(),
        1 => "a minute ago".into(),
        2..60 => format!("{minutes} minutes ago"),
        60..120 => "an hour ago".into(),
        _ => format!("{} hours ago", minutes / 60),
    }
}

/// What connecting changes in your harness, and what it doesn't.
fn explanation(agent: &Agent, cx: &Context<Home>) -> Div {
    let harness = agent.harness;
    let parts = [
        (
            "What changes",
            format!(
                "{}: {}. They run {} on each event, such as a message, a command or an error.",
                harness.how,
                harness.place(agent.linux.as_ref()),
                clankemon_events::us().hook
            ),
        ),
        (
            "What Clankemon reads",
            "Your messages, your agent\u{2019}s replies, commands, files it works with, and errors. This stays on \
             your computer. If you set up an AI model, parts of your messages and replies are sent to it."
                .into(),
        ),
        (
            "What Clankemon can\u{2019}t do",
            format!(
                "It can\u{2019}t change, approve or stop anything your agent does. It adds nothing to the context and \
                 uses no tokens. {}",
                harness.waits
            ),
        ),
        (
            "How to undo it",
            "Press Disconnect, or uninstall Clankemon. Your other settings stay as they are.".into(),
        ),
    ];
    let limits = (!harness.limits.is_empty()).then(|| ("Limitations", harness.limits.to_string()));
    let parts = parts
        .into_iter()
        .chain(limits)
        .map(|(label, text)| v_flex().gap(px(2.)).child(strong(label)).child(note(text, cx)));
    v_flex().gap(px(12.)).p(px(16.)).rounded(px(8.)).bg(cx.theme().secondary).children(parts)
}

impl Agent {
    fn name(&self) -> String {
        match &self.linux {
            Some(linux) => format!("{} in {}", self.harness.name, linux.name),
            None => self.harness.name.into(),
        }
    }

    fn id(&self) -> String {
        format!("{}@{}", self.harness.id, self.linux.as_ref().map_or("", |l| &l.name))
    }

    fn id_beside(&self) -> String {
        format!("{} beside", self.id())
    }

    /// Gives its version if that's too old, and then nothing has changed.
    fn change(&self) -> anyhow::Result<Option<String>> {
        let (harness, linux) = (self.harness, self.linux.as_ref());
        if self.is_connected {
            linux.map_or_else(|| harness.disconnect(), |linux| harness.disconnect_in(linux))?;
            if has_room(harness) {
                beside_prompt::turn_off(linux)?;
            }
            return Ok(None);
        }
        let too_old = linux.map_or_else(|| harness.too_old(), |linux| harness.too_old_in(linux));
        if too_old.is_none() {
            linux.map_or_else(|| harness.connect(&hook_program()?), |linux| harness.connect_in(linux))?;
        }
        Ok(too_old)
    }
}

fn has_room(harness: &Harness) -> bool {
    harness.id == plugins::claude_code::NAME
}

/// The one beside the prompt comes with us, so it gets updated with us.
pub fn update_beside_prompt(linux: Option<&Linux>) {
    if let Err(error) = beside_prompt::update(linux) {
        log::failed("agents", "can't update who's beside the prompt", &error);
    }
}

/// Before it's uninstalled: disconnects every agent, and doesn't start with the computer anymore. One problem
/// doesn't stop the rest.
pub fn leave() -> anyhow::Result<()> {
    let here = plugins::all().iter().filter(|h| h.is_connected()).map(|h| h.disconnect());
    let mut done: Vec<_> = here.collect();
    done.push(beside_prompt::turn_off(None));
    for linux in wsl::all(&hook_program()?) {
        done.push(beside_prompt::turn_off(Some(&linux)));
        let connected = plugins::all().iter().filter(|h| h.is_connected_in(&linux));
        done.extend(connected.map(|h| h.disconnect_in(&linux)));
    }
    done.push(autostart::turn(PROGRAM, false));
    #[cfg(windows)]
    done.push(clankemon_desktop::start_menu::remove(PROGRAM));
    for error in done.iter().filter_map(|done| done.as_ref().err()) {
        log::failed("agents", "can't leave", error);
    }
    log::will_stop("it was uninstalled");
    log::stops();
    done.into_iter().collect()
}

/// The harness runs this program on every event. It's installed next to us.
pub fn hook_program() -> anyhow::Result<PathBuf> {
    let name = format!("{}{}", clankemon_events::us().hook, std::env::consts::EXE_SUFFIX);
    let program = std::env::current_exe()?.with_file_name(&name);
    clankemon_desktop::stays(&program)?;
    anyhow::ensure!(program.is_file(), "{name} is missing. It should be here: {}", program.display());
    Ok(on_path(&program, &std::env::var_os("PATH").unwrap_or_default()).unwrap_or(program))
}

/// The same program as a link in a folder of `PATH`. With Nix, our own folder has another name after each update, and
/// the old one is deleted later. The link stays, so that's what an agent should call.
fn on_path(program: &Path, folders: &OsStr) -> Option<PathBuf> {
    let (name, real) = (program.file_name()?, program.canonicalize().ok()?);
    let mut links = std::env::split_paths(folders).filter(|f| f.is_absolute()).map(|f| f.join(name));
    links.find(|link| link.canonicalize().is_ok_and(|to| to == real))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(unix)]
    #[test]
    fn an_agent_calls_the_link_that_stays() {
        let home = std::env::temp_dir().join(format!("clankemon-on-path-{}", std::process::id()));
        let [real, link, other] = ["store", "profile", "other"].map(|name| home.join(name));
        for folder in [&real, &link, &other] {
            std::fs::create_dir_all(folder).unwrap();
        }
        let program = real.join("clankemon-hook");
        std::fs::write(&program, "").unwrap();
        std::fs::write(other.join("clankemon-hook"), "").unwrap();
        std::os::unix::fs::symlink(&program, link.join("clankemon-hook")).unwrap();
        let folders = |all: &[&PathBuf]| std::env::join_paths(all).unwrap();
        assert_eq!(on_path(&program, &folders(&[&other, &link])), Some(link.join("clankemon-hook")));
        assert_eq!(on_path(&program, &folders(&[&other])), None);
        std::fs::remove_dir_all(home).unwrap();
    }

    #[test]
    fn a_folder_in_linux_is_short() {
        assert_eq!(shown(r"C:\work\people"), r"C:\work\people");
        assert_eq!(shown(r"\\wsl.localhost\Ubuntu\home\me\notes\private"), "~/notes/private in Ubuntu");
        assert_eq!(shown(r"\\wsl$\Debian\srv\secret"), "/srv/secret in Debian");
        assert_eq!(shown("//wsl.localhost/Ubuntu/home/me"), "~ in Ubuntu");
    }
}
