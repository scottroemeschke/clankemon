//! The AI model: which one, your key, what it costs, and your limit. The same page is step 3 of the first start.

use clankemon_mind::{Key, Model, OpenRouter, Per, Problem, Settings, Uses, dollars_for_1000_turns};
use gpui::{
    AnyElement, App, AppContext as _, Context, Div, Entity, FontWeight, IntoElement, ParentElement as _,
    SharedString, StatefulInteractiveElement as _, Styled as _, Subscription, Window, div, px, rgb,
};
use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, IndexPath,
    combobox::{Combobox, ComboboxEvent, ComboboxState},
    h_flex,
    input::{Input, InputEvent, InputState},
    searchable_list::{SearchableListItem, SearchableVec},
    v_flex,
};

use super::{
    Home,
    parts::{self, button, card, note, strong, text_of},
};
use crate::{game::Game, log, look};

const WAYS: [(Uses, &str); 4] = [
    (Uses::OpenRouter, "OpenRouter"),
    (Uses::Local, "On this computer"),
    (Uses::Compatible, "A different URL"),
    (Uses::Nothing, "Off"),
];
/// What needs AI. All of it is in `docs/program/ai-model.md`.
const MISSED: [&str; 3] = [
    "Eggs are chosen by keywords in your messages. This matches your work about 60% of the time.",
    "Dreams about a kind of work may miss some of your work.",
    "Eggs only show the date you found them, not the kind of work or the folder.",
];
const STAYS: &str = "Everything else works the same, and you find just as many eggs.";
const WHY: &str = "It identifies the kind of work you do, which decides the eggs you find. Without one, Clankemon \
                   guesses from keywords and is right about 60% of the time.";
const FIELD: f32 = 520.;
/// Nobody ever sees a key again, only that there is one.
const HIDDEN: &str =
    "\u{2022}\u{2022}\u{2022}\u{2022}\u{2022}\u{2022}\u{2022}\u{2022}\u{2022}\u{2022}\u{2022}\u{2022}";

type Picker = ComboboxState<SearchableVec<Offer>>;

/// A model in the list, with its price.
#[derive(Clone)]
struct Offer {
    id: String,
    name: SharedString,
    price: SharedString,
}

impl Offer {
    fn new(model: &Model) -> Self {
        let price = match model.price {
            0.0 => "Free".into(),
            price => format!("${} for 1M tokens", (price * 1000.0).round() / 1000.0),
        };
        Self { id: model.id.clone(), name: model.name.clone().into(), price: price.into() }
    }

    /// Before we have the list, or when it isn't in there.
    fn unknown(id: &str) -> Self {
        Self { id: id.into(), name: id.to_string().into(), price: "".into() }
    }
}

impl SearchableListItem for Offer {
    type Value = String;

    fn title(&self) -> SharedString {
        self.name.clone()
    }

    fn render(&self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        h_flex()
            .w_full()
            .justify_between()
            .gap_4()
            .child(self.name.clone())
            .child(text_of(self.price.clone(), 12.).text_color(cx.theme().muted_foreground))
    }

    fn value(&self) -> &String {
        &self.id
    }
}

pub struct Ai {
    openrouter_key: Entity<InputState>,
    decides: Entity<Picker>,
    /// What OpenRouter has, once it has told us.
    models: Option<Vec<Model>>,
    local_url: Entity<InputState>,
    local_model: Entity<InputState>,
    limit: Entity<InputState>,
    url: Entity<InputState>,
    model: Entity<InputState>,
    compatible_key: Entity<InputState>,
    test: Test,
}

enum Test {
    No,
    Running,
    Works,
    Failed(Problem),
    /// What's in the clipboard isn't a key, so nothing was tried.
    NoKeyToPaste(&'static str),
}

impl Ai {
    pub fn new(
        game: &Entity<Game>,
        window: &mut Window,
        cx: &mut Context<Home>,
        subscriptions: &mut Vec<Subscription>,
    ) -> Self {
        let ai = game.read(cx).ai().clone();
        let decides = {
            let offers = SearchableVec::new(vec![Offer::unknown(&ai.openrouter.decides)]);
            cx.new(|cx| ComboboxState::new(offers, vec![IndexPath::default()], window, cx).searchable(true))
        };
        subscriptions.push(cx.subscribe_in(
            &decides,
            window,
            |home: &mut Home, _, event: &ComboboxEvent<SearchableVec<Offer>>, window, cx| {
                if let ComboboxEvent::Change(chosen) = event
                    && let Some(id) = chosen.first().cloned()
                {
                    home.save_ai(|new| new.openrouter.decides = id, window, cx);
                }
            },
        ));
        cx.defer_in(window, |home, window, cx| home.look_up_models(window, cx));
        let mut line = |placeholder: &str, value: &str, masked: bool| {
            let (placeholder, value) = (placeholder.to_string(), value.to_string());
            let input = cx.new(|cx| {
                InputState::new(window, cx).placeholder(placeholder).default_value(value).masked(masked)
            });
            subscriptions.push(cx.subscribe_in(
                &input,
                window,
                |home: &mut Home, _, event: &InputEvent, window, cx| match event {
                    InputEvent::PressEnter { .. } | InputEvent::Blur => home.save_ai(|_| {}, window, cx),
                    InputEvent::Change => cx.notify(),
                    _ => {}
                },
            ));
            input
        };
        let hidden = |key: &Option<Key>, without: &'static str| if key.is_some() { HIDDEN } else { without };
        Self {
            openrouter_key: line(hidden(&ai.openrouter.key, "sk-or-..."), "", true),
            decides,
            models: None,
            local_url: line("", &ai.local.url, false),
            local_model: line("qwen3.5:9b", &ai.local.model, false),
            limit: line("No limit", &ai.limit.dollars.map(|d| d.to_string()).unwrap_or_default(), false),
            url: line("https://api.example.com/v1", &ai.compatible.url, false),
            model: line("The name of the model", &ai.compatible.model, false),
            compatible_key: line(hidden(&ai.compatible.key, "Only if it needs one"), "", true),
            test: Test::No,
        }
    }
}

impl Home {
    /// During the setup, it also says why, and there are no costs yet.
    pub(super) fn ai(&self, is_setup: bool, cx: &mut Context<Self>) -> Div {
        let game = self.game.read(cx);
        let ai = game.ai().clone();
        let problem = match &self.ai.test {
            Test::Failed(problem) => Some(problem.clone()),
            Test::No if ai.uses != Uses::Nothing => game.ai_problem.clone(),
            _ => None,
        };
        let has_wrong_key = matches!(problem, Some(Problem::WrongKey | Problem::NoKey | Problem::NoMoney));
        let chosen = WAYS.iter().position(|(uses, _)| *uses == ai.uses);
        let choose = cx.listener(|this: &mut Self, i: &usize, window, cx| {
            this.save_ai(|new| new.uses = WAYS[*i].0, window, cx);
        });
        let ways = parts::segments("ways", &WAYS.map(|(_, name)| name), chosen, choose, cx);
        let result = match (&self.ai.test, &problem) {
            (Test::Works, _) => Some(text_of("It works.", 12.5).text_color(rgb(look::GOOD))),
            (Test::NoKeyToPaste(text), _) => Some(text_of(*text, 12.5).text_color(rgb(look::BAD))),
            (_, Some(problem)) => Some(text_of(says(problem, ai.uses), 12.5).text_color(rgb(look::BAD))),
            _ => None,
        };
        let is_running = matches!(self.ai.test, Test::Running);
        let test = button("test", "Test it")
            .outline()
            .loading(is_running)
            .disabled(is_running)
            .on_click(cx.listener(|this, _, window, cx| this.test(window, cx)));
        let own = &self.ai;
        let fields = match ai.uses {
            Uses::Nothing => None,
            Uses::OpenRouter => {
                let key = Input::new(&own.openrouter_key).mask_toggle();
                let paste = self.paste(Uses::OpenRouter, cx);
                let get = parts::link("get-a-key", "Get a key", cx)
                    .on_click(|_, _, cx| cx.open_url("https://openrouter.ai/keys"));
                let is_ours = ai.openrouter.decides == OpenRouter::default().decides;
                let ours = (!is_ours).then(|| {
                    parts::link("ours", "Use the default", cx).on_click(cx.listener(|this, _, window, cx| {
                        let ours = OpenRouter::default().decides;
                        this.save_ai(|new| new.openrouter.decides = ours, window, cx);
                        this.show_models(window, cx);
                    }))
                });
                let price = self.a_month(cx).map(|dollars| {
                    note(format!("About {} a month for one agent", about(dollars)), cx).into_any_element()
                });
                let model = Combobox::new(&own.decides).search_placeholder("Search");
                Some(vec![
                    field(
                        "API key",
                        key,
                        has_wrong_key,
                        vec![paste.into_any_element(), test.into_any_element(), get.into_any_element()],
                        cx,
                    )
                    .children(result),
                    field(
                        "Model",
                        model,
                        false,
                        price.into_iter().chain(ours.map(IntoElement::into_any_element)).collect(),
                        cx,
                    ),
                ])
            }
            Uses::Local => Some(vec![
                field("Address", Input::new(&own.local_url), false, vec![test.into_any_element()], cx)
                    .children(result),
                field("Model", Input::new(&own.local_model), false, vec![], cx),
            ]),
            Uses::Compatible => {
                let key = Input::new(&own.compatible_key).mask_toggle();
                let paste = self.paste(Uses::Compatible, cx);
                Some(vec![
                    field("Address", Input::new(&own.url), false, vec![], cx),
                    field("Model", Input::new(&own.model), false, vec![], cx),
                    field(
                        "API key",
                        key,
                        has_wrong_key,
                        vec![paste.into_any_element(), test.into_any_element()],
                        cx,
                    )
                    .children(result),
                ])
            }
        };
        let fields = fields
            .map(|fields| card(cx).p(px(20.)).pb(px(24.)).flex().flex_col().gap(px(20.)).children(fields));
        let costs = matches!(ai.uses, Uses::OpenRouter | Uses::Compatible).then(|| self.costs(is_setup, cx));
        let why = is_setup.then(|| {
            card(cx).p(px(20.)).child(strong("Why do you need an AI model?")).child(plain(WHY).pt(px(6.)))
        });
        v_flex()
            .gap(px(16.))
            .children(why)
            .children((!is_setup).then(|| {
                note("Identifies the kind of work you do, which decides the eggs you find.", cx)
                    .text_size(px(13.))
            }))
            .child(h_flex().child(ways))
            .children(how_it_works(ai.uses).map(|text| note(text, cx).text_size(px(13.)).max_w(px(700.))))
            .children(fields)
            .children((ai.uses == Uses::Nothing).then(|| without_ai(cx)))
            .children(costs)
            .child(note(what_leaves(ai.uses), cx).max_w(px(700.)).pt(px(2.)))
    }

    /// In dollars, for one agent and 40 hours a week.
    fn a_month(&self, cx: &App) -> Option<f64> {
        let decides = &self.game.read(cx).ai().openrouter.decides;
        match &self.ai.models {
            Some(models) => models.iter().find(|m| m.id == *decides).map(dollars_for_1000_turns),
            None => (*decides == OpenRouter::default().decides).then_some(0.07),
        }
    }

    /// Takes the key from the clipboard, so that nobody has to see it. One for OpenRouter is tried out right away.
    fn paste(&self, uses: Uses, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        button("paste", "Paste").outline().accessibility_label("Paste the API key").on_click(cx.listener(
            move |this, _, window, cx| {
                let text = cx.read_from_clipboard().and_then(|item| item.text()).unwrap_or_default();
                let Some(key) = key_in(&text, uses) else {
                    this.ai.test = Test::NoKeyToPaste(match uses {
                        Uses::OpenRouter => {
                            "There\u{2019}s no OpenRouter key in the clipboard. It starts with sk-or-."
                        }
                        _ => "There\u{2019}s no API key in the clipboard.",
                    });
                    return cx.notify();
                };
                let (key, input) = (
                    key.to_string(),
                    match uses {
                        Uses::OpenRouter => this.ai.openrouter_key.clone(),
                        _ => this.ai.compatible_key.clone(),
                    },
                );
                input.update(cx, |input, cx| input.set_value(key, window, cx));
                // Saving does nothing if it's the key that you have already.
                this.ai.test = Test::No;
                cx.notify();
                match uses {
                    Uses::OpenRouter => this.test(window, cx),
                    _ => this.save_ai(|_| {}, window, cx),
                }
            },
        ))
    }

    /// What it has cost, and when it stops.
    fn costs(&self, is_setup: bool, cx: &mut Context<Self>) -> Div {
        let game = self.game.read(cx);
        let (uses, limit, today) = (game.ai().uses, game.ai().limit, crate::game::now().day);
        let is_over = game.is_over_limit();
        let so_far = Per::ALL.map(|per| {
            let name = if per == Per::Day { "Today".into() } else { format!("This {}", per.name()) };
            v_flex().w(px(116.)).child(note(name, cx)).child(strong(money(game.spent.during(per, today))))
        });
        let choose = cx.listener(|this: &mut Self, i: &usize, window, cx| {
            this.save_ai(|new| new.limit.per = Per::ALL[*i], window, cx);
        });
        let chosen = Per::ALL.iter().position(|per| *per == limit.per);
        let pers = parts::segments("per", &["a day", "a week", "a month", "a year"], chosen, choose, cx);
        let dollars = Input::new(&self.ai.limit).prefix(text_of("$", 13.));
        let dollars = div().w(px(if limit.dollars.is_some() { 80. } else { 110. })).child(dollars);
        let question = parts::link("at-the-limit", "What happens if I hit the limit?", cx).text_size(px(13.));
        let question = question.on_click(cx.listener(|this, _, _, cx| {
            this.shows_limit = !this.shows_limit;
            cx.notify();
        }));
        let answer = self.shows_limit.then(|| note(at_the_limit(uses, limit.per), cx).pt(px(10.)));
        let row = h_flex().flex_wrap().gap(px(12.)).child(strong("Limit")).child(dollars);
        if is_setup {
            let per = text_of(format!("a {}", limit.per.name()), 13.);
            let row = row.child(per).child(div().flex_1()).child(question);
            return card(cx).px(px(20.)).py(px(16.)).child(row).children(answer);
        }
        let reached = is_over.then(|| {
            note(format!("Limit reached. Guessing from keywords until the next {}.", limit.per.name()), cx)
                .text_color(rgb(look::WARN))
                .pt(px(10.))
        });
        card(cx)
            .p(px(20.))
            .child(strong("Cost so far"))
            .child(h_flex().pt(px(10.)).flex_wrap().gap_y(px(8.)).children(so_far))
            .child(row.pt(px(18.)).child(pers).child(div().flex_1()).child(question))
            .children(reached)
            .children(answer)
    }

    /// Saves what's in the fields now, and what `change` does on top.
    fn save_ai(&mut self, change: impl FnOnce(&mut Settings), window: &mut Window, cx: &mut Context<Self>) {
        let old = self.game.read(cx).ai().clone();
        let text = |input: &Entity<InputState>| input.read(cx).value().trim().to_string();
        let or = |text: String, ours: String| if text.is_empty() { ours } else { text };
        let (mut new, ours) = (old.clone(), Settings::default());
        new.local.url = or(text(&self.ai.local_url), ours.local.url);
        new.local.model = text(&self.ai.local_model);
        new.compatible.url = text(&self.ai.url);
        new.compatible.model = text(&self.ai.model);
        let limit = text(&self.ai.limit).trim_start_matches('$').replace(',', ".");
        match limit.trim().parse::<f64>() {
            Ok(dollars) if dollars.is_finite() && dollars >= 0.0 => new.limit.dollars = Some(dollars),
            _ if limit.trim().is_empty() => new.limit.dollars = None,
            _ => {}
        }
        let keys = [&self.ai.openrouter_key, &self.ai.compatible_key].map(|input| Key::new(&text(input)));
        let [openrouter, compatible] = keys;
        let has_new_key = [openrouter.is_some(), compatible.is_some()];
        new.openrouter.key = openrouter.or(new.openrouter.key);
        new.compatible.key = compatible.or(new.compatible.key);
        change(&mut new);
        // So you always see what counts.
        let shown = [
            (&self.ai.local_url, new.local.url.clone()),
            (&self.ai.limit, new.limit.dollars.map(|d| d.to_string()).unwrap_or_default()),
        ];
        for (input, wanted) in shown {
            if input.read(cx).value().as_ref() != wanted {
                input.update(cx, |input, cx| input.set_value(wanted, window, cx));
            }
        }
        if new == old {
            return;
        }
        self.ai.test = Test::No;
        let done = self.game.update(cx, |game, cx| game.use_ai(new, cx));
        if done.is_ok() {
            // It's saved, so nobody has to see it anymore.
            let inputs = [self.ai.openrouter_key.clone(), self.ai.compatible_key.clone()];
            for input in inputs.into_iter().zip(has_new_key).filter_map(|(input, new)| new.then_some(input)) {
                input.update(cx, |input, cx| {
                    input.set_value("", window, cx);
                    input.set_placeholder(HIDDEN, window, cx);
                });
            }
        }
        if let Err(error) = &done {
            log::failed("ai", "can't save the settings for the AI model", error);
        }
        self.problem = done.err().map(|error| format!("{error:#}"));
        self.look_up_models(window, cx);
        cx.notify();
    }

    /// Asks OpenRouter for its list, once you have a key for it.
    fn look_up_models(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let ai = self.game.read(cx).ai();
        if self.ai.models.is_some() || ai.uses != Uses::OpenRouter || ai.openrouter.key.is_none() {
            return;
        }
        let open = ai.openrouter.clone();
        let asks = cx.background_spawn(async move { clankemon_mind::models(&open) });
        cx.spawn_in(window, async move |this, cx| {
            let answer = asks.await;
            this.update_in(cx, |this, window, cx| match answer {
                Ok(models) => {
                    this.ai.models = Some(models);
                    this.show_models(window, cx);
                }
                Err(error) => log::warn("ai", format_args!("can't list the models: {}", error.plain())),
            })
        })
        .detach();
    }

    /// Fills the list, and chooses what's in your settings.
    fn show_models(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let open = self.game.read(cx).ai().openrouter.clone();
        let models = self.ai.models.clone().unwrap_or_default();
        let mut offers: Vec<_> = models.iter().map(Offer::new).collect();
        if !offers.iter().any(|o| o.id == open.decides) {
            offers.insert(0, Offer::unknown(&open.decides));
        }
        self.ai.decides.update(cx, |picker, cx| {
            picker.set_items(SearchableVec::new(offers), window, cx);
            picker.set_selected_values(&[open.decides], window, cx);
        });
        cx.notify();
    }

    fn test(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.save_ai(|_| {}, window, cx);
        let Some(service) = self.game.read(cx).ai().service() else {
            self.ai.test = Test::Failed(match self.game.read(cx).ai().uses {
                Uses::OpenRouter => Problem::NoKey,
                _ => Problem::Other("it needs an address and a model.".into()),
            });
            return cx.notify();
        };
        self.ai.test = Test::Running;
        let result = cx.background_spawn(async move { clankemon_mind::test(&service) });
        cx.spawn(async move |this, cx| {
            let result = result.await;
            this.update(cx, |this, cx| {
                this.ai.test = match result {
                    Ok(()) => {
                        // The orange line on Home isn't true anymore.
                        this.game.update(cx, |game, cx| game.ai_works(cx));
                        Test::Works
                    }
                    Err(problem) => Test::Failed(problem),
                };
                cx.notify();
            })
        })
        .detach();
        cx.notify();
    }
}

/// A field with its name above, and what belongs to it on its right.
fn field(
    label: &'static str,
    input: impl IntoElement,
    is_wrong: bool,
    beside: Vec<AnyElement>,
    cx: &App,
) -> Div {
    let edge = if is_wrong { rgb(look::BAD).into() } else { cx.theme().input };
    let input = div()
        .flex_1()
        .min_w(px(240.))
        .max_w(px(FIELD))
        .rounded(px(6.))
        .border_1()
        .border_color(edge)
        .child(input);
    v_flex()
        .gap(px(8.))
        .child(text_of(label, 13.).font_weight(FontWeight::SEMIBOLD))
        .child(h_flex().flex_wrap().gap(px(14.)).child(input).children(beside))
}

fn says(problem: &Problem, uses: Uses) -> String {
    let who = if uses == Uses::OpenRouter { "OpenRouter" } else { "It" };
    let what = match problem {
        Problem::WrongKey => format!("{who} doesn\u{2019}t accept this key."),
        _ => problem.to_string(),
    };
    format!("{what} Until this works, Clankemon guesses from keywords.")
}

fn at_the_limit(uses: Uses, per: Per) -> String {
    let text = format!(
        "Clankemon stops using the AI model until the next {} and guesses from keywords. You still find eggs.",
        per.name()
    );
    match uses {
        Uses::OpenRouter => text,
        // The limit is only as good as what the service says about its costs.
        _ => text + " If your service doesn\u{2019}t report costs, the limit is never reached.",
    }
}

fn how_it_works(uses: Uses) -> Option<&'static str> {
    Some(match uses {
        Uses::OpenRouter => {
            "OpenRouter offers many AI models with one account. Create an account, add credit, then create a key and \
             paste it here."
        }
        Uses::Local => {
            "Runs a model on your computer with Ollama, LM Studio or a similar program. It\u{2019}s free. Start the \
             program, then enter its address and the model\u{2019}s name."
        }
        Uses::Compatible => {
            "Works with any service that has an OpenAI-compatible API. Enter its address, the model\u{2019}s name \
             and your key."
        }
        Uses::Nothing => return None,
    })
}

fn what_leaves(uses: Uses) -> &'static str {
    match uses {
        Uses::OpenRouter => {
            "Sends parts of your messages and replies to OpenRouter and the model\u{2019}s provider. Detected keys and \
             passwords are removed."
        }
        Uses::Compatible => {
            "Sends parts of your messages and replies to this address. Detected keys and passwords are removed."
        }
        Uses::Local | Uses::Nothing => "Your messages stay on this computer.",
    }
}

/// The key in this text, if it can be one. Whatever else is in the clipboard isn't sent anywhere.
fn key_in(text: &str, uses: Uses) -> Option<&str> {
    let text = text.trim();
    let is_one = (8..=300).contains(&text.len()) && text.chars().all(|c| c.is_ascii_graphic());
    (is_one && (uses != Uses::OpenRouter || text.starts_with("sk-or-"))).then_some(text)
}

fn plain(text: &'static str) -> Div {
    text_of(text, 13.).line_height(px(20.))
}

/// What you miss when it's off, and what you don't.
fn without_ai(cx: &App) -> Div {
    card(cx)
        .p(px(20.))
        .flex()
        .flex_col()
        .gap(px(8.))
        .child(strong("Without an AI model"))
        .children(MISSED.map(plain))
        .child(plain(STAYS))
}

/// For an estimate, so without exact numbers.
fn about(dollars: f64) -> String {
    match dollars {
        d if d < 0.005 => "nothing".into(),
        d if d < 0.995 => format!("{:.0} cents", d * 100.0),
        d if d < 10.0 => format!("${d:.1}"),
        d => format!("${d:.0}"),
    }
}

fn money(dollars: f64) -> String {
    match dollars {
        0.0 => "Nothing".into(),
        d if d < 0.001 => "Under 0.1 cents".into(),
        d if d < 1.0 => format!("{:.1} cents", d * 100.0),
        d => format!("${d:.2}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_key_is_taken_from_the_clipboard() {
        assert_eq!(key_in("  sk-or-v1-0123456789\n", Uses::OpenRouter), Some("sk-or-v1-0123456789"));
        for text in ["", "sk-or-", "sk-ant-0123456789", "sk-or-v1 my secret diary", "sk-or-v1-0123\n456789"] {
            assert_eq!(key_in(text, Uses::OpenRouter), None, "{text}");
        }
        assert_eq!(key_in("any-0123456789", Uses::Compatible), Some("any-0123456789"));
        assert_eq!(key_in("two words", Uses::Compatible), None);
    }
}
