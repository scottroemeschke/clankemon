//! The small parts that all pages are made of. Their sizes are the ones from the drawings in
//! `docs/program/window.md`.

use std::sync::Arc;

use gpui::{
    AnyElement, App, BoxShadow, Div, ElementId, FontFeatures, FontWeight, InteractiveElement as _,
    IntoElement, ObjectFit, ParentElement as _, RenderImage, SharedString, Stateful,
    StatefulInteractiveElement as _, Styled as _, StyledImage as _, Window, div, img,
    prelude::FluentBuilder as _, px, rgb,
};
use gpui_kit::component::{
    ActiveTheme as _, Icon, Selectable, Sizable as _,
    button::{Button, ButtonVariants as _},
    h_flex,
    progress::Progress,
    tab::{Tab, TabBar},
};

use crate::look;

/// Our own icons, so that they all have the same thin lines.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Sign {
    Home,
    Grid,
    Pair,
    Sliders,
    Back,
    Pen,
    Sound,
    Search,
    Copy,
    Check,
    Info,
    Close,
    Play,
}

impl Sign {
    fn path(self) -> &'static str {
        match self {
            Self::Home => "M2 8l6-5.5L14 8M3.5 7v6.5h9V7",
            Self::Grid => "M2.5 2.5h4.5v4.5h-4.5zM9 2.5h4.5v4.5H9zM2.5 9h4.5v4.5h-4.5zM9 9h4.5v4.5H9z",
            Self::Pair => {
                "M8 13.5C3 10 2 7.5 2 5.6C2 3.8 3.4 2.5 5 2.5c1.2 0 2.3.7 3 1.8c.7-1.1 1.8-1.8 3-1.8c1.6 0 3 1.3 3 \
                 3.1c0 1.9-1 4.4-6 7.9z"
            }
            Self::Sliders => {
                "M2 4.5h7M12.5 4.5H14M2 11.5h1.5M7 11.5h7M9 4.5a1.75 1.75 0 1 0 3.5 0a1.75 1.75 0 1 0-3.5 0M3.5 \
                 11.5a1.75 1.75 0 1 0 3.5 0a1.75 1.75 0 1 0-3.5 0"
            }
            Self::Back => "M9 3L4 8l5 5M4 8h9",
            Self::Pen => "M2.5 13.5l1-3.5l7-7l2.5 2.5l-7 7zM9.5 4l2.5 2.5",
            Self::Sound => "M2.5 6v4h2.5l3.5 3V3L5 6zM11 5.5c1 1.2 1 3.8 0 5M12.8 3.6c2 2.4 2 6.4 0 8.8",
            Self::Search => "M7 2.5a4.5 4.5 0 1 0 0 9a4.5 4.5 0 1 0 0-9M10.4 10.4L14 14",
            Self::Copy => "M5.5 5.5h8v8h-8zM3 10.5h-.5v-8h8V3",
            Self::Check => "M3 8.5l3.2 3.2L13 4.8",
            Self::Info => "M8 1.5a6.5 6.5 0 1 0 0 13a6.5 6.5 0 1 0 0-13M8 7.2v4M8 4.6v.6",
            Self::Close => "M4 4l8 8M12 4l-8 8",
            Self::Play => "M5 3l8 5l-8 5z",
        }
    }

    pub fn icon(self) -> Icon {
        let svg = format!(
            r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16"><path d="{}" fill="none" stroke="#000" stroke-width="1.4" stroke-linecap="round" stroke-linejoin="round"/></svg>"##,
            self.path()
        );
        Icon::default().data(svg.as_bytes()).size(px(16.))
    }
}

/// The name of a page.
pub fn title(text: impl Into<SharedString>) -> Div {
    text_of(text, 24.).font_weight(FontWeight::SEMIBOLD).line_height(px(32.))
}

/// Above a group of cards.
pub fn heading(text: impl Into<SharedString>) -> Div {
    text_of(text, 15.).font_weight(FontWeight::SEMIBOLD)
}

/// A quiet word above a part of a page.
pub fn over(text: &str, cx: &App) -> Div {
    let color = cx.theme().muted_foreground;
    text_of(text.to_uppercase(), 11.).font_weight(FontWeight::SEMIBOLD).text_color(color)
}

pub fn strong(text: impl Into<SharedString>) -> Div {
    text_of(text, 13.).font_weight(FontWeight::SEMIBOLD)
}

pub fn note(text: impl Into<SharedString>, cx: &App) -> Div {
    text_of(text, 12.5).text_color(cx.theme().muted_foreground)
}

/// The number of a clankemon. All digits have the same width, so they don't jump from one to the next.
pub fn number(text: impl Into<SharedString>, size: f32, cx: &App) -> Div {
    let same_width = FontFeatures(Arc::new(vec![("tnum".into(), 1)]));
    text_of(text, size).font_features(same_width).text_color(cx.theme().muted_foreground)
}

pub fn text_of(text: impl Into<SharedString>, size: f32) -> Div {
    div().text_size(px(size)).child(text.into())
}

/// A quiet surface for things that belong together.
pub fn card(cx: &App) -> Div {
    div().rounded(px(10.)).bg(cx.theme().muted)
}

/// An edge that takes no room, so that nothing moves when it comes or goes.
pub fn edge(color: impl Into<gpui::Hsla>, wide: f32) -> Vec<BoxShadow> {
    vec![BoxShadow {
        color: color.into(),
        offset: gpui::point(px(0.), px(0.)),
        blur_radius: px(0.),
        spread_radius: px(wide),
        inset: true,
    }]
}

/// Something that you can click, and reach with the keyboard.
pub fn clickable(
    it: Div,
    id: impl Into<ElementId>,
    name: impl Into<SharedString>,
    cx: &App,
) -> Stateful<Div> {
    let ring = cx.theme().ring;
    it.id(id)
        .role(gpui::Role::Button)
        .aria_label(name.into())
        .tab_index(0)
        .cursor_pointer()
        .focus_visible(move |d| d.shadow(edge(ring, 2.)))
}

/// The same, for a whole card.
pub fn opens(it: Div, id: impl Into<ElementId>, name: impl Into<SharedString>, cx: &App) -> Stateful<Div> {
    let hover = cx.theme().list_hover;
    clickable(it, id, name, cx).hover(move |d| d.bg(hover))
}

/// A few words that take you somewhere.
pub fn link(id: impl Into<ElementId>, text: impl Into<SharedString>, cx: &App) -> Stateful<Div> {
    let text = text.into();
    let hover = cx.theme().link_hover;
    clickable(div(), id, text.clone(), cx)
        .flex_none()
        .text_color(rgb(look::VIOLET))
        .font_weight(FontWeight::MEDIUM)
        .rounded(px(3.))
        .hover(move |d| d.text_color(hover))
        .child(text)
}

/// It still needs a kind, such as `primary`, and what it does.
pub fn button(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Button {
    let label = label.into();
    Button::new(id).accessibility_label(label.clone()).px(px(13.)).child(words(label))
}

pub fn button_with(sign: Sign, id: impl Into<ElementId>, label: impl Into<SharedString>) -> Button {
    let label = label.into();
    let content = h_flex().gap_2().child(sign.icon()).child(words(label.clone()));
    Button::new(id).accessibility_label(label).px(px(12.)).child(content)
}

fn words(text: SharedString) -> Div {
    text_of(text, 13.).font_weight(FontWeight::MEDIUM)
}

/// For the best moments.
pub fn golden_button(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Button {
    // Our look makes this one golden. Nothing else uses it.
    button(id, label).warning()
}

/// Only an icon.
pub fn small_button(sign: Sign, id: impl Into<ElementId>, name: impl Into<SharedString>) -> Button {
    let name = name.into();
    Button::new(id).ghost().small().icon(sign.icon()).tooltip(name.clone()).accessibility_label(name)
}

pub fn chip(text: impl Into<SharedString>, cx: &App) -> Div {
    label(text, 11.5, 22.).bg(cx.theme().secondary)
}

pub fn golden_chip(text: impl Into<SharedString>, is_small: bool) -> Div {
    let (size, high) = if is_small { (10., 18.) } else { (11.5, 22.) };
    label(text, size, high).bg(rgb(look::GOLD)).text_color(rgb(look::ON_GOLD))
}

fn label(text: impl Into<SharedString>, size: f32, high: f32) -> Div {
    text_of(text, size)
        .flex()
        .flex_none()
        .items_center()
        .h(px(high))
        .px(px(9.))
        .rounded(px(high / 2.))
        .font_weight(FontWeight::MEDIUM)
}

/// How far something is, from 0 to 1.
pub fn bar(id: &'static str, part: f32, color: u32) -> Div {
    let color: gpui::Hsla = rgb(color).into();
    div()
        .w_full()
        .rounded(px(3.))
        .bg(rgb(look::TRACK))
        .child(Progress::new(id).with_size(px(6.)).color(color).value(part * 100.))
}

/// A place for somebody that you don't know yet.
pub fn unknown(wide: f32, cx: &App) -> Div {
    round(wide)
        .border_1()
        .border_dashed()
        .border_color(rgb(look::EDGE))
        .bg(rgb(look::HOLE))
        .text_size(px(wide * 0.48))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(cx.theme().muted_foreground)
        .child("?")
}

pub fn round(wide: f32) -> Div {
    div().flex().flex_none().items_center().justify_center().w(px(wide)).h(px(wide)).rounded(px(wide / 2.))
}

pub fn dot(color: u32) -> Div {
    div().flex_none().w(px(8.)).h(px(8.)).rounded(px(4.)).bg(rgb(color))
}

/// One orange line with one button.
pub fn strip(text: impl Into<SharedString>, action: Button, cx: &App) -> Div {
    let sign = round(16.)
        .bg(rgb(look::WARN))
        .text_color(rgb(look::ON_GOLD))
        .text_size(px(12.))
        .font_weight(FontWeight::BOLD)
        .child("!");
    h_flex()
        .min_h(px(44.))
        .py(px(5.))
        .pl(px(14.))
        .pr(px(8.))
        .gap(px(12.))
        .rounded(px(8.))
        .bg(rgb(look::WARN_CARD))
        .border_1()
        .border_color(rgb(look::WARN))
        .text_color(cx.theme().foreground)
        .child(sign)
        .child(text_of(text, 13.).flex_1().min_w_0())
        .child(action)
}

/// One of a few, next to each other.
pub fn segments(
    id: &'static str,
    labels: &[&str],
    chosen: Option<usize>,
    choose: impl Fn(&usize, &mut Window, &mut App) + 'static,
    cx: &App,
) -> Div {
    let tabs = labels.iter().map(|label| {
        Tab::new()
            .aria_label(label.to_string())
            .child(text_of(label.to_string(), 12.5).font_weight(FontWeight::MEDIUM))
    });
    let bar = TabBar::new(id).segmented().children(tabs).on_click(choose);
    div().flex_none().rounded(px(8.)).border_1().border_color(cx.theme().border).bg(cx.theme().sidebar).child(
        match chosen {
            Some(chosen) => bar.selected_index(chosen),
            None => bar,
        },
    )
}

/// The tabs of a page. One with a dot has a problem.
pub fn tabs(
    id: &'static str,
    labels: Vec<(SharedString, bool)>,
    chosen: usize,
    choose: impl Fn(&usize, &mut Window, &mut App) + 'static,
) -> Div {
    let tabs = labels.into_iter().enumerate().map(|(i, (label, has_dot))| {
        let weight = if i == chosen { FontWeight::SEMIBOLD } else { FontWeight::NORMAL };
        Tab::new()
            .aria_label(label.clone())
            .mr(px(12.))
            .child(text_of(label, 14.).font_weight(weight))
            .when(has_dot, |tab| tab.suffix(dot(look::WARN).ml(px(6.)).mb(px(8.))))
    });
    let bar = TabBar::new(id).underline().children(tabs).selected_index(chosen).on_click(choose);
    div().w_full().child(bar)
}

/// A filter, on or off.
pub fn filter(id: &'static str, text: &'static str, is_on: bool, cx: &App) -> Stateful<Div> {
    let theme = cx.theme();
    let (color, back, border) = match is_on {
        true => (theme.foreground, theme.secondary, rgb(look::VIOLET).into()),
        false => (theme.muted_foreground, gpui::transparent_black(), theme.input),
    };
    let hover = theme.foreground;
    clickable(label(text, 12., 24.), id, text, cx)
        .border_1()
        .border_color(border)
        .bg(back)
        .text_color(color)
        .hover(move |d| d.text_color(hover))
}

/// Behind the content of a card: an edge in all colors, for a holo.
pub fn rainbow_edge(rainbow: Arc<RenderImage>, cx: &App) -> AnyElement {
    div()
        .absolute()
        .inset_0()
        .child(img(rainbow).absolute().size_full().rounded(px(10.)).object_fit(ObjectFit::Fill))
        .child(div().absolute().inset(px(1.5)).rounded(px(8.5)).bg(cx.theme().muted))
        .into_any_element()
}

/// Anything can open a small card next to it.
#[derive(gpui::IntoElement)]
pub struct Trigger(pub Stateful<Div>, pub bool);

impl Selectable for Trigger {
    fn selected(self, is_selected: bool) -> Self {
        Self(self.0, is_selected)
    }

    fn is_selected(&self) -> bool {
        self.1
    }
}

impl gpui::RenderOnce for Trigger {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        self.0
    }
}

/// "1 child", "2 children".
pub fn count(number: usize, one: &str, more: &str) -> String {
    format!("{number} {}", if number == 1 { one } else { more })
}
