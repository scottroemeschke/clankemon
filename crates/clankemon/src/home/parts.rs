//! The small parts that all pages are made of. Their sizes are the ones from the drawings in
//! `docs/program/window.md`.

use std::{cell::RefCell, collections::HashMap, sync::Arc};

use gpui::{
    AnyElement, App, BoxShadow, Div, ElementId, FontFeatures, FontWeight, InteractiveElement as _,
    IntoElement, ObjectFit, ParentElement as _, RenderImage, SharedString, Stateful,
    StatefulInteractiveElement as _, Styled as _, StyledImage as _, Window, div, img,
    prelude::FluentBuilder as _, px, rgb,
};
use gpui_kit::base::{ElementExt as _, SelectableText};
use gpui_kit::component::{
    ActiveTheme as _, Icon, Selectable, Sizable as _,
    button::{Button, ButtonVariants as _},
    h_flex,
    popover::Popover,
    progress::Progress,
    tab::{Tab, TabBar},
};

use crate::{fonts, look};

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
    Speech,
    Egg,
    Evolve,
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
            Self::Speech => "M2.5 3h11v8H8l-3 2.6V11H2.5zM5.3 6h5.4M5.3 8.2h3.4",
            // With a crack all around.
            Self::Egg => {
                "M8 1.6C5.5 1.6 3.3 5.6 3.3 9.3a4.7 4.9 0 0 0 9.4 0C12.7 5.6 10.5 1.6 8 1.6zM3.4 8.6l2.1-1.4l1.7 \
                 2l1.7-2l1.7 2l2-1.2"
            }
            Self::Evolve => "M6.5 14V4M2.5 8l4-4l4 4",
        }
    }

    pub fn icon(self) -> Icon {
        self.drawn(1.4)
    }

    /// With thicker lines, for the pages on the left.
    pub fn heavy(self) -> Icon {
        self.drawn(1.8)
    }

    fn drawn(self, wide: f32) -> Icon {
        let svg = format!(
            r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16"><path d="{}" fill="none" stroke="#000" stroke-width="{wide}" stroke-linecap="round" stroke-linejoin="round"/></svg>"##,
            self.path()
        );
        Icon::default().data(svg.as_bytes()).size(px(16.))
    }
}

/// The outline of a heart, in a square of 16.
const HEART: &str = "M8 14C3 10.4 1.6 8 1.6 5.6C1.6 3.6 3.1 2.2 4.8 2.2c1.3 0 2.5.7 3.2 1.9c.7-1.2 1.9-1.9 3.2-1.9c1.7 0 3.2 \
                     1.4 3.2 3.4c0 2.4-1.4 4.8-6.4 8.4z";

/// "4/5", for how far a couple is.
pub fn rank_of(step: usize) -> Div {
    text_of(format!("{}/{}", step + 1, clankemon_core::RANKS), 12.)
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(rgb(look::LOVE))
}

/// One for each rank of a couple: empty, half full, full, with an arrow, and two of them.
pub fn heart(rank: usize) -> Icon {
    let line =
        r##"fill="none" stroke="#000" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round""##;
    let outline = format!(r#"<path d="{HEART}" {line}/>"#);
    let full = format!(
        r##"<path d="{HEART}" fill="#000" stroke="#000" stroke-width="1.5" stroke-linejoin="round""##
    );
    // A gap around what's in front, so that it can be told apart in one color.
    let without = |cut: &str| {
        format!(
            r##"<mask id="m" maskUnits="userSpaceOnUse" x="-4" y="-4" width="24" height="24"><path d="M-4-4h24v24h-24z" fill="#fff"/>{cut}</mask>"##
        )
    };
    let inside = match rank {
        0 => outline,
        1 => format!(
            r#"<clipPath id="c"><path d="M-4 7.6h24v12h-24z"/></clipPath>{outline}{full} clip-path="url(#c)"/>"#
        ),
        2 => format!("{full}/>"),
        3 => {
            let cut = without(r##"<path d="M-2 14.6L18 2.4" stroke="#000" stroke-width="4.2"/>"##);
            format!(
                r#"{cut}{full} mask="url(#m)"/><path d="M-2 14.6L18 2.4M13.7 1.9l4.3.5l-1.7 4M-2 14.6l-.6-2.6M-2 14.6l2.5 1M.6 13l-.6-2.6M.6 13l2.5 1" {line}/>"#
            )
        }
        _ => {
            let small = "translate(6.6 6.2) scale(.72)";
            let cut = without(&format!(
                r##"<path d="{HEART}" transform="{small}" fill="#000" stroke="#000" stroke-width="5"/>"##
            ));
            format!(
                r#"{cut}<g mask="url(#m)">{full} transform="translate(-3.2 -2.6)"/></g>{full} transform="{small}"/>"#
            )
        }
    };
    let svg = format!(r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="-4 -4 24 24">{inside}</svg>"#);
    Icon::default().data(svg.as_bytes())
}

/// The name of a page.
pub fn title(text: impl Into<SharedString>) -> Div {
    headline(text, 24.).line_height(px(32.))
}

/// Above a group of cards.
pub fn heading(text: impl Into<SharedString>) -> Div {
    headline(text, 15.5)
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

/// For names and titles.
pub fn headline(text: impl Into<SharedString>, size: f32) -> Div {
    text_of(text, size).font_family(fonts::HEADING).font_weight(FontWeight::NORMAL)
}

/// The number of a clankemon. All digits have the same width, so they don't jump from one to the next.
pub fn number(text: impl Into<SharedString>, size: f32, cx: &App) -> Div {
    let same_width = FontFeatures(Arc::new(vec![("tnum".into(), 1)]));
    text_of(text, size).font_features(same_width).text_color(cx.theme().muted_foreground)
}

thread_local! {
    /// How often each text is on the page so far. Nothing while no page is made.
    static TEXTS: RefCell<Option<HashMap<SharedString, u64>>> = const { RefCell::new(None) };
}

/// You can select every [`text_of`] that's made in here, and copy it.
pub fn selectable<T>(page: impl FnOnce() -> T) -> T {
    TEXTS.set(Some(HashMap::new()));
    let page = page();
    TEXTS.set(None);
    page
}

/// A text that you can select, if it's on a page. For what's on a button, there's [`label_of`].
pub fn text_of(text: impl Into<SharedString>, size: f32) -> Div {
    let text = text.into();
    let nth = TEXTS.with_borrow_mut(|texts| {
        let nth = texts.as_mut()?.entry(text.clone()).or_default();
        *nth += 1;
        Some(*nth)
    });
    let room = div().text_size(px(size));
    match nth {
        // The same text can be there more than once, and each one needs its own name.
        Some(nth) => {
            let id = ElementId::NamedInteger(text.clone(), nth);
            room.cursor_text().child(SelectableText::new(id, text).in_paint_order())
        }
        None => room.child(text),
    }
}

/// A text that belongs to something that you click.
pub fn label_of(text: impl Into<SharedString>, size: f32) -> Div {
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
    // Over the texts in it, so that a click there isn't the start of a selection.
    let cover = div().absolute().inset_0().cursor_pointer();
    it.child(cover)
        .keep_text_selection("click")
        .id(id)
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
    button_around(sign.icon(), id, label)
}

/// With an icon that you make yourself.
pub fn button_around(
    icon: impl IntoElement,
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
) -> Button {
    let label = label.into();
    let content = h_flex().gap_2().child(icon).child(words(label.clone()));
    Button::new(id).accessibility_label(label).px(px(12.)).child(content)
}

fn words(text: SharedString) -> Div {
    label_of(text, 13.).font_weight(FontWeight::MEDIUM)
}

/// Only an icon, as high as the buttons next to it.
pub fn icon_button(sign: Sign, id: impl Into<ElementId>, name: impl Into<SharedString>) -> Button {
    let name = name.into();
    Button::new(id)
        .outline()
        .w(px(34.))
        .h(px(34.))
        .icon(sign.icon())
        .tooltip(name.clone())
        .accessibility_label(name)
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
            .child(label_of(label.to_string(), 12.5).font_weight(FontWeight::MEDIUM))
    });
    let bar = TabBar::new(id).segmented().children(tabs).on_click(choose);
    div().flex_none().rounded(px(8.)).border_1().border_color(cx.theme().border).bg(cx.theme().sidebar).child(
        match chosen {
            Some(chosen) => bar.selected_index(chosen),
            None => bar,
        },
    )
}

/// The tabs of a page: the name, how many there are, and if it has a problem. The open one is one piece with the page.
pub fn tabs(
    id: &'static str,
    labels: Vec<(SharedString, Option<SharedString>, bool)>,
    chosen: usize,
    choose: impl Fn(&usize, &mut Window, &mut App) + 'static,
    cx: &App,
) -> Div {
    let theme = cx.theme();
    let (border, back, muted, hover) =
        (theme.border, theme.background, theme.muted_foreground, theme.list_hover);
    let choose = std::rc::Rc::new(choose);
    let tabs = labels.into_iter().enumerate().map(|(i, (label, count, has_dot))| {
        let (is_open, choose) = (i == chosen, choose.clone());
        let count = count.map(|count| {
            label_of(count, 11.5).px(px(7.)).rounded(px(9.)).line_height(px(18.)).bg(if is_open {
                rgb(look::EDGE).into()
            } else {
                cx.theme().secondary
            })
        });
        let tab = h_flex()
            .h(px(38.))
            .px(px(18.))
            .gap(px(8.))
            .rounded_t(px(9.))
            .border_t_1()
            .border_l_1()
            .border_r_1()
            .child(label_of(label.clone(), 14.).font_weight(FontWeight::SEMIBOLD))
            .children(count)
            .when(has_dot, |tab| tab.child(dot(look::WARN)));
        clickable(tab, (id, i), label, cx)
            .role(gpui::Role::Tab)
            .aria_selected(is_open)
            .map(|tab| match is_open {
                true => tab.bg(back).border_color(border),
                false => tab
                    .bg(cx.theme().sidebar)
                    .border_color(border)
                    .text_color(muted)
                    .hover(move |tab| tab.bg(hover)),
            })
            .on_click(move |_, window, cx| choose(&i, window, cx))
    });
    let tabs = h_flex().gap(px(4.)).px(px(8.)).items_end().children(tabs);
    // The open one covers its part of the line.
    let line = div().absolute().left_0().right_0().bottom_0().h(px(1.)).bg(border);
    div().w_full().child(div().relative().child(line).child(tabs))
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

/// An "i" that opens a few sentences.
pub fn info(id: &'static str, text: &'static str, cx: &App) -> Popover {
    let sign = small_button(Sign::Info, SharedString::from(format!("{id}-sign")), "More info")
        .text_color(cx.theme().muted_foreground);
    Popover::new(id)
        .anchor(gpui::Anchor::TopCenter)
        .trigger(sign)
        .p(px(14.))
        .rounded(px(10.))
        .content(move |_, _, _| text_of(text, 13.).line_height(px(20.)).w(px(300.)))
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
