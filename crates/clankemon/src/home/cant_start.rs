//! When the program can't start, a small window says why. It never touches a file, so nothing gets worse.

use std::path::PathBuf;

use clankemon_core::Unreadable;
use clankemon_events::pipe::Taken;
use gpui::{
    App, AppContext as _, ClipboardItem, Context, FontWeight, IntoElement, ParentElement as _, Render,
    Styled as _, TitlebarOptions, Window, WindowBounds, WindowOptions, prelude::FluentBuilder as _, px, rgb,
    size,
};
use gpui_kit::component::{ActiveTheme as _, button::ButtonVariants as _, h_flex, v_flex};

use super::{
    parts::{button, note, round, text_of, title},
    settings::COPY_DETAILS,
};
use crate::{kept, log, look, saving::Why};

const SIZE: (f32, f32) = (540., 380.);

/// What's wrong, in plain words.
#[derive(Clone, Debug, PartialEq)]
struct Words {
    title: &'static str,
    what: String,
    /// What you can do.
    then: String,
}

impl Words {
    fn of(error: &anyhow::Error) -> Self {
        let cant_start = "Clankemon can\u{2019}t start";
        match error.downcast_ref() {
            Some(Unreadable::NoBackupWorks { .. }) => {
                return Self {
                    title: "Your clankemon can\u{2019}t be read",
                    what: "The file with your clankemon is broken, and there\u{2019}s no copy that works. Nothing was \
                           changed or deleted."
                        .into(),
                    then: "If you have an older clankemon.json somewhere, put it into the folder, and start Clankemon \
                           again. To begin a new collection, move all files that start with \u{201c}clankemon\u{201d} \
                           out of the folder."
                        .into(),
                };
            }
            Some(Unreadable::IsNewer { .. }) => {
                return Self {
                    title: "Your clankemon are from a newer version",
                    what: "This version of Clankemon can\u{2019}t read them. Nothing was changed or deleted."
                        .into(),
                    then: "Install the newest version, and they\u{2019}re all there.".into(),
                };
            }
            None => {}
        }
        if error.is::<Taken>() {
            return Self {
                title: cant_start,
                what: "It can\u{2019}t hear your agents. Maybe another Clankemon is still running, but doesn\u{2019}t \
                       answer."
                    .into(),
                then: "End it in the Task Manager, or restart your computer.".into(),
            };
        }
        if error.chain().any(|e| e.is::<std::io::Error>()) {
            return Self {
                title: cant_start,
                what: format!("It can\u{2019}t open your clankemon, {}", Why::of(error).text()),
                then: "Once that\u{2019}s solved, start Clankemon again. Nothing was changed or deleted."
                    .into(),
            };
        }
        Self {
            title: cant_start,
            what: "Something in the program doesn\u{2019}t work. Your clankemon are still in their folder."
                .into(),
            then: "Restart your computer. If that doesn\u{2019}t help, install Clankemon again.".into(),
        }
    }
}

struct CantStart {
    words: Words,
    /// For whoever wants to know exactly, and when there's no log.
    exactly: String,
    folder: Option<PathBuf>,
}

/// Says why, and quits when you close it.
pub fn cant_start(error: anyhow::Error, cx: &mut App) {
    let exactly = format!("{error:#}");
    log::failed("start", "it can't start", &error);
    log::will_stop("it couldn't start");
    let words = Words::of(&error);
    let folder = kept::home().ok().filter(|folder| folder.is_dir());
    let plain = format!("{}\n\n{}\n\n{exactly}", words.what, words.then);
    let view = CantStart { words, exactly, folder };
    let heading = view.words.title;
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::centered(None, size(px(SIZE.0), px(SIZE.1)), cx)),
        titlebar: Some(TitlebarOptions { title: Some("Clankemon".into()), ..Default::default() }),
        is_resizable: false,
        ..Default::default()
    };
    #[cfg(target_os = "macos")]
    crate::dock::appear(cx);
    let opened = gpui_kit::open_window(options, cx, move |window, cx| {
        super::keep_title_bar_dark(window);
        window.on_window_should_close(cx, |_, cx| {
            cx.quit();
            true
        });
        cx.new(|_| view)
    });
    cx.spawn(async move |cx| {
        if let Err(error) = opened.await {
            log::failed("window", "can't open a window", &error);
            // Without a window of our own, the system has to say it.
            cx.background_executor().spawn(async move { clankemon_desktop::tell(heading, &plain) }).await;
            cx.update(|cx| cx.quit());
        }
    })
    .detach();
}

impl Render for CantStart {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let sign = round(22.)
            .bg(rgb(look::WARN))
            .text_color(rgb(look::ON_GOLD))
            .text_size(px(15.))
            .font_weight(FontWeight::BOLD)
            .child("!");
        let buttons = h_flex()
            .gap(px(8.))
            .when_some(self.folder.clone(), |row, folder| {
                row.child(
                    button("folder", "Open the folder")
                        .outline()
                        .on_click(move |_, _, cx| cx.open_with_system(&folder)),
                )
            })
            .child(button("details", COPY_DETAILS).outline().on_click(|_, _, cx| {
                cx.write_to_clipboard(ClipboardItem::new_string(log::report()));
            }))
            .child(button("quit", "Quit").primary().on_click(|_, _, cx| cx.quit()));
        let (background, foreground) = (cx.theme().background, cx.theme().foreground);
        v_flex()
            .size_full()
            .justify_between()
            .p(px(28.))
            .gap(px(16.))
            .bg(background)
            .text_color(foreground)
            .text_size(px(13.))
            .line_height(px(19.))
            .child(
                v_flex()
                    .gap(px(12.))
                    .child(
                        h_flex().gap(px(12.)).child(sign).child(title(self.words.title).text_size(px(18.))),
                    )
                    .child(text_of(self.words.what.clone(), 13.5))
                    .child(text_of(self.words.then.clone(), 13.5))
                    .child(note(self.exactly.clone(), cx).line_clamp(3)),
            )
            .child(h_flex().justify_end().child(buttons))
    }
}

#[cfg(test)]
mod tests {
    use std::{fs, io};

    use clankemon_core::Store;

    use super::*;

    #[test]
    fn it_says_in_plain_words_why_it_cant_start() {
        let folder = std::env::temp_dir().join(format!("clankemon-cant-start-{}", std::process::id()));
        _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(&folder).unwrap();
        let words = |text: &str| {
            fs::write(folder.join("clankemon.json"), text).unwrap();
            let words = Words::of(&Store::open(&folder).unwrap_err());
            assert_eq!(
                fs::read_to_string(folder.join("clankemon.json")).unwrap(),
                text,
                "nothing is changed"
            );
            assert_eq!(fs::read_dir(&folder).unwrap().count(), 1);
            words
        };
        assert_eq!(words("half of").title, "Your clankemon can\u{2019}t be read");
        assert_eq!(words(r#"{"version":999}"#).title, "Your clankemon are from a newer version");
        // A file where the folder should be.
        let error = Store::open(&folder.join("clankemon.json")).unwrap_err();
        fs::remove_dir_all(&folder).unwrap();
        assert!(Words::of(&error).what.starts_with("It can\u{2019}t open your clankemon, "), "{error:#}");

        let not_allowed = anyhow::Error::new(io::Error::from(io::ErrorKind::PermissionDenied));
        let what = Words::of(&not_allowed.context("can't read it")).what;
        let expected = format!("because {} doesn\u{2019}t allow it", clankemon_desktop::SYSTEM);
        assert!(what.contains(&expected), "{what}");
        // That one is about the connection, and not about a file.
        let taken = anyhow::Error::new(io::Error::from(io::ErrorKind::PermissionDenied)).context(Taken);
        assert!(Words::of(&taken).what.contains("another Clankemon"));
        assert!(Words::of(&anyhow::anyhow!("no picture")).what.starts_with("Something in the program"));
    }
}
