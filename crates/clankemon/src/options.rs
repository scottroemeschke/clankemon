//! Command line options. They're for developing, not for users.

use std::time::Duration;

use clankemon_art::{Form, Move, looks::Look, summon::Throw};
use clankemon_core::Id;

use crate::{
    counts::Kind,
    home::{Page, SettingsTab, Step, Tab},
};

/// Something that has just happened in the demo, for looking at a page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scene {
    /// Nothing but your first one.
    FirstDay,
    /// Only what `--demo` days bring, however many: for a collection that's half full.
    Half,
    /// One hatched, and you haven't looked at it.
    New,
    /// An egg is ready, and the AI model doesn't answer.
    Ready,
    /// Nothing more counts today.
    Full,
    /// Your egg is a special one.
    Special,
    /// There's a newer version.
    Update,
    /// Two are on your desktop.
    Together,
    /// You clicked on a black shape.
    Unknown,
}

#[derive(Clone, Debug)]
pub struct Options {
    /// Shows this kind, instead of your own.
    pub show: Option<String>,
    pub form: Form,
    /// Rare traits for it, such as `wizard,golden`, `colors` for rare colors, and `holo`.
    pub look: Look,
    /// Its dream comes true, a moment after the start.
    pub dream: bool,
    /// It reaches a new level, a moment after the start. Only in the demo.
    pub level_up: bool,
    /// It comes to your desktop in this way, such as `gold`.
    pub summon: Option<Throw>,
    /// The egg on your desktop is a special one. Only in the demo.
    pub special: bool,
    /// Two are together in the demo, and with `true`, they make an egg after a moment.
    pub together: Option<bool>,
    /// It does only this, whatever your agents do. For pictures.
    pub does: Option<Move>,
    /// Pretends that you've used it for this many days, and saves nothing.
    pub demo: Option<u32>,
    /// Explains the connection to this agent in the setup, such as `claude-code@`. For pictures.
    pub explain: Option<String>,
    /// Opens the window right away, at this page.
    pub open: Option<Page>,
    pub scene: Option<Scene>,
    /// All sounds are off. For pictures.
    pub muted: bool,
    /// As if Windows were set to show no animations.
    pub less_motion: bool,
    /// As if Windows were set to "do not disturb".
    pub do_not_disturb: bool,
    /// How large that window is, for example to see a whole page in one picture.
    pub window: Option<(f32, f32)>,
    /// Opens its menu right away, with this submenu if it isn't empty. For pictures.
    pub menu: Option<String>,
    /// How high a grown-up is, in logical pixels, instead of the size you chose.
    pub height: Option<f32>,
    pub frames_per_second: f32,
    /// Lets screenshots and screen sharing see it.
    pub show_in_captures: bool,
    /// The system started it, and not you.
    pub at_login: bool,
    /// A second one next to yours, with its data in this folder, see [`crate::separate`].
    pub separate: Option<std::path::PathBuf>,
    /// Stops by itself, and prints how much memory and CPU it used.
    pub measure: Option<Duration>,
}

impl Options {
    /// For how many days it pretends. A scene is only for looking at one page, so there it does too.
    pub fn pretends(&self) -> Option<u32> {
        self.demo.or(self.scene.map(|_| 40))
    }

    pub fn saves_nothing(&self) -> bool {
        self.pretends().is_some() || self.measure.is_some()
    }

    pub fn read(mut args: impl Iterator<Item = String>) -> Result<Self, String> {
        let mut o = Self {
            show: None,
            dream: false,
            level_up: false,
            summon: None,
            special: false,
            together: None,
            does: None,
            demo: None,
            explain: None,
            open: None,
            scene: None,
            muted: false,
            less_motion: false,
            do_not_disturb: false,
            window: None,
            menu: None,
            form: Form::Grown,
            look: Look::default(),
            height: None,
            frames_per_second: 20.0,
            show_in_captures: false,
            at_login: false,
            separate: None,
            measure: None,
        };
        while let Some(arg) = args.next() {
            let mut next = || args.next().ok_or(format!("{arg} needs a value"));
            let number = |text: String| {
                text.parse::<f32>().ok().filter(|n| *n > 0.0).ok_or(format!("`{text}` isn't a number"))
            };
            match arg.as_str() {
                "--show" => o.show = Some(next()?),
                "--form" => {
                    o.form = match next()?.as_str() {
                        "baby" => Form::Baby,
                        "grown" => Form::Grown,
                        "last" => Form::Last,
                        other => return Err(format!("there's no form `{other}`")),
                    }
                }
                "--traits" => {
                    let all = next()?;
                    let mut traits: Vec<_> = all.split(',').map(str::to_owned).collect();
                    let mut takes = |what: &str| {
                        let before = traits.len();
                        traits.retain(|t| t != what);
                        traits.len() < before
                    };
                    let (has_rare_colors, is_holo) = (takes("colors"), takes("holo"));
                    o.look = Look { has_rare_colors, is_holo, traits };
                }
                "--dream" => o.dream = true,
                "--level-up" => {
                    o.level_up = true;
                    o.demo = o.demo.or(Some(40));
                }
                "--summon" => {
                    let throw = next()?;
                    let named = Throw::ALL.into_iter().find(|t| t.name() == throw);
                    o.summon = Some(named.ok_or(format!("nobody comes like `{throw}`"))?);
                }
                "--special" => {
                    o.special = true;
                    o.demo = o.demo.or(Some(40));
                }
                "--together" | "--lights-out" => {
                    o.together = Some(arg == "--lights-out");
                    o.demo = o.demo.or(Some(40));
                }
                "--does" => {
                    o.does = Some(match next()?.as_str() {
                        "works" => Move::Working,
                        "needs-you" => Move::NeedsYou,
                        "celebrates" => Move::Celebrating,
                        "sleeps" => Move::Sleeping,
                        "stuck" => Move::Stuck,
                        "talks" => Move::Talking,
                        other => return Err(format!("nobody can `{other}`")),
                    })
                }
                "--explain" => o.explain = Some(next()?),
                "--demo" => o.demo = Some(number(next()?)? as u32),
                "--open" => {
                    let page = next()?;
                    if let Some(submenu) = page.strip_prefix("menu") {
                        o.menu = Some(submenu.trim_start_matches(':').into());
                        continue;
                    }
                    let (page, scene) = match (page.as_str(), page.parse()) {
                        ("home", _) => (Page::Home, None),
                        ("home-first-day", _) => (Page::Home, Some(Scene::FirstDay)),
                        ("home-new", _) => (Page::Home, Some(Scene::New)),
                        ("home-hatch", _) => (Page::Home, Some(Scene::Ready)),
                        ("home-update", _) => (Page::Home, Some(Scene::Update)),
                        ("home-special", _) => (Page::Home, Some(Scene::Special)),
                        ("home-full", _) => (Page::Home, Some(Scene::Full)),
                        ("home-together", _) => (Page::Home, Some(Scene::Together)),
                        ("collection", _) => (Page::Collection(Tab::Kinds), None),
                        ("collection-first-day", _) => (Page::Collection(Tab::Kinds), Some(Scene::FirstDay)),
                        ("collection-half", _) => (Page::Collection(Tab::Kinds), Some(Scene::Half)),
                        ("collection-unknown", _) => (Page::Collection(Tab::Kinds), Some(Scene::Unknown)),
                        ("collection-yours", _) => (Page::Collection(Tab::Yours), Some(Scene::New)),
                        ("breeding", _) => (Page::Breeding, None),
                        ("breeding-together", _) => (Page::Breeding, Some(Scene::Together)),
                        ("breeding-first-day", _) => (Page::Breeding, Some(Scene::FirstDay)),
                        ("settings-agents", _) => (Page::Settings(SettingsTab::Agents), None),
                        ("settings-ai", _) => (Page::Settings(SettingsTab::Ai), None),
                        ("settings-desktop", _) => (Page::Settings(SettingsTab::Desktop), None),
                        ("settings-program", _) => (Page::Settings(SettingsTab::Program), None),
                        ("feedback", _) => (Page::Feedback(Kind::Bug), None),
                        ("feedback-wish", _) => (Page::Feedback(Kind::Wish), None),
                        ("chooser", _) => (Page::Chooser, None),
                        ("nickname", _) => (Page::Nickname(Id(1)), None),
                        ("demo", _) => (Page::Demo, None),
                        ("welcome-agent", _) => (Page::Welcome(Step::Agent), Some(Scene::FirstDay)),
                        ("welcome-ai", _) => (Page::Welcome(Step::Ai), Some(Scene::FirstDay)),
                        ("welcome-counting", _) => (Page::Welcome(Step::Counting), Some(Scene::FirstDay)),
                        ("welcome-done", _) => (Page::Welcome(Step::Done), Some(Scene::FirstDay)),
                        (_, Ok(id)) => (Page::Creature(Id(id)), None),
                        _ => return Err(format!("there's no page `{page}`")),
                    };
                    (o.open, o.scene) = (Some(page), scene);
                }
                clankemon_desktop::AT_LOGIN => o.at_login = true,
                "--muted" => o.muted = true,
                "--less-motion" => o.less_motion = true,
                "--do-not-disturb" => o.do_not_disturb = true,
                "--separate" => o.separate = Some(next()?.into()),
                "--window" => {
                    let size = next()?;
                    let (width, height) =
                        size.split_once('x').ok_or("a window needs two numbers: 760x520")?;
                    o.window = Some((number(width.into())?, number(height.into())?));
                }
                "--height" => o.height = Some(number(next()?)?),
                "--fps" => o.frames_per_second = number(next()?)?,
                "--measure" => o.measure = Some(Duration::from_secs_f32(number(next()?)?)),
                "--show-in-captures" => o.show_in_captures = true,
                _ => return Err(format!("unknown option `{arg}`")),
            }
        }
        Ok(o)
    }
}
