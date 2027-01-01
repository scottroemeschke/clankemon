//! What GPUI can't do on a Mac: letting clicks through, a window without a frame that stays out of your way, the icon
//! in the menu bar, small windows that open at the mouse, and bringing another program to the front.
//!
//! macOS counts from the lower left corner of the main screen upwards, in points. A sharp screen has two pixels for
//! each of them.

use clankemon_events::log;
use dispatch2::{DispatchQueue, MainThreadBound};
use gpui::{Bounds, Point, Window, point, size};
use objc2::{
    AnyThread as _, DefinedClass as _, MainThreadMarker, define_class, msg_send, rc::Retained,
    runtime::NSObject, sel,
};
use objc2_app_kit::{
    NSAppearance, NSAppearanceCustomization as _, NSAppearanceNameDarkAqua, NSApplication,
    NSApplicationActivationOptions, NSApplicationActivationPolicy, NSEvent, NSNormalWindowLevel, NSPanel,
    NSRunningApplication, NSScreen, NSStatusWindowLevel, NSView, NSWindow, NSWindowCollectionBehavior,
    NSWindowOcclusionState, NSWindowSharingType, NSWindowStyleMask, NSWorkspace,
    NSWorkspaceOpenConfiguration,
};
use objc2_core_foundation::{CFString, CFUserNotification, kCFUserNotificationCautionAlertLevel};
use objc2_core_graphics::{CGEventSource, CGEventSourceStateID, CGEventType};
use objc2_core_services::{kAEReopenApplication, kCoreEventClass};
use objc2_foundation::{NSAppleEventDescriptor, NSAppleEventManager, NSPoint, NSRect, NSSize};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use tray_icon::menu::{ContextMenu as _, Menu as NativeMenu};

use crate::{
    Entry, Layer, Monitor, Near, Spot,
    native::{self, POINTS, Tray},
};

pub struct Desktop {
    window: Retained<NSWindow>,
    tray: Tray,
    clicks_go_through: bool,
    hidden_by_you: bool,
    rests: bool,
    shown: bool,
}

pub struct Menu {
    window: Retained<NSWindow>,
    items: NativeMenu,
}

impl Menu {
    /// Opens at the mouse, and only returns when the menu is closed.
    pub fn open(&self) {
        let Some(view) = self.window.contentView() else { return };
        // SAFETY: the view lives until the end of this call.
        unsafe { self.items.show_context_menu_for_nsview(Retained::as_ptr(&view).cast(), None) };
    }
}

impl Desktop {
    /// `name` is the program's name, for the icon in the menu bar.
    pub fn new(window: &Window, name: &'static str, tray_menu: &[Entry], show_in_captures: bool) -> Self {
        let window = native_window(window);
        // GPUI's way would also put it on top of a program in full screen.
        window.setCollectionBehavior(
            NSWindowCollectionBehavior::CanJoinAllSpaces
                | NSWindowCollectionBehavior::Stationary
                | NSWindowCollectionBehavior::IgnoresCycle
                | NSWindowCollectionBehavior::FullScreenNone,
        );
        // "Hide" in the menu of our other window is only about that one.
        window.setCanHide(false);
        if let Some(panel) = window.downcast_ref::<NSPanel>() {
            // You can click on it, and go on typing in your editor.
            panel.setBecomesKeyOnlyIfNeeded(true);
        }
        // From now on, only this decides about clicks, and not how solid a pixel is.
        window.setIgnoresMouseEvents(false);
        later(&window, remove_frame);
        let it = Self {
            window,
            tray: Tray::new(name, tray_menu),
            clicks_go_through: false,
            hidden_by_you: false,
            rests: false,
            shown: true,
        };
        it.hide_from_captures(!show_in_captures);
        it
    }

    /// Only older programs that record the screen respect that. Since macOS 15.4, the others see it anyway, and nothing
    /// can be done about it.
    pub fn hide_from_captures(&self, hides: bool) {
        hide_from_captures(&self.window, hides);
    }

    /// On top, it's also above the Dock. Menus are still above it.
    pub fn stack(&mut self, layer: Layer) {
        self.window.setLevel(match layer {
            Layer::Top => NSStatusWindowLevel,
            Layer::Normal => NSNormalWindowLevel,
            Layer::Behind => NSNormalWindowLevel - 1,
        });
    }

    pub fn menu(&self, entries: &[Entry]) -> Option<Menu> {
        let items = native::menu(entries)
            .inspect_err(|error| log::warn("desktop", format_args!("no menu: {error}")))
            .ok()?;
        Some(Menu { window: self.window.clone(), items })
    }

    /// The id of what you picked in a menu.
    pub fn choice(&self) -> Option<String> {
        native::choice()
    }

    /// Adds an orange dot to the icon while agents need you, so you see it even when the creature is hidden.
    pub fn show_in_tray(&mut self, needs_you: usize) {
        self.tray.show(needs_you);
    }

    /// Another menu for the icon, for example with other check marks.
    pub fn set_tray_menu(&self, entries: &[Entry]) {
        self.tray.set_menu(entries);
    }

    /// The creature itself, as red, green, blue and opacity for each pixel. It has to be a square, and is sharp if it's
    /// as big as [`tray_size`] says.
    pub fn set_tray_picture(&mut self, picture: Option<Vec<u8>>) {
        self.tray.set_picture(picture);
    }

    /// Hides it while nothing happens, without changing what you chose.
    pub fn rest(&mut self, rests: bool) {
        self.rests = rests;
    }

    pub fn rests(&self) -> bool {
        self.rests
    }

    /// Where the window is, in the pixels of [`screens`].
    pub fn area(&self) -> Option<Bounds<i32>> {
        let high = main_height(&NSScreen::screens(main_thread()).to_vec());
        Some(from_top(self.window.frame(), high))
    }

    /// Puts it there, in the pixels of [`screens`]. When you call what you get is the same as for `resize`.
    pub fn move_to(&self, to: Bounds<i32>) -> impl FnOnce() + 'static {
        let window = self.window.clone();
        move || {
            let high = main_height(&NSScreen::screens(main_thread()).to_vec());
            let [x, y, width, height] =
                [to.origin.x, to.origin.y, to.size.width, to.size.height].map(f64::from);
            let to = NSRect::new(NSPoint::new(x, high - y - height), NSSize::new(width, height));
            window.setFrame_display(to, true);
        }
    }

    /// You chose *Show or hide*, and not something else that hides it for a while.
    pub fn is_hidden_by_you(&self) -> bool {
        self.hidden_by_you
    }

    pub fn toggle_hidden(&mut self) {
        self.hidden_by_you = !self.hidden_by_you;
    }

    /// Hides or shows the window when needed, and says if it can be seen now. It can't while a program is in full
    /// screen, while your screen is locked, or when other windows cover all of it.
    pub fn is_visible(&mut self) -> bool {
        let show = !self.hidden_by_you && !self.rests;
        if show != self.shown {
            self.shown = show;
            later(&self.window, move |window| match show {
                true => window.orderFrontRegardless(),
                false => window.orderOut(None),
            });
        }
        show && self.window.occlusionState().contains(NSWindowOcclusionState::Visible)
    }

    /// macOS only tells that to programs with a signature, after you've allowed it.
    pub fn do_not_disturb(&self) -> bool {
        false
    }

    pub fn is_dragging(&self) -> bool {
        NSEvent::pressedMouseButtons() & 1 != 0
    }

    /// The system moves the window along with the mouse from now on. Call it while the button goes down.
    pub fn start_drag(&self) {
        if let Some(event) = NSApplication::sharedApplication(main_thread()).currentEvent() {
            self.window.performWindowDragWithEvent(&event);
        }
    }

    /// Lets clicks through where the drawing is empty. macOS can only do that for a whole window, so we switch it on
    /// and off as the mouse moves.
    pub fn let_clicks_through(&mut self, is_empty: impl Fn(i32, i32) -> bool) {
        if self.is_dragging() {
            return;
        }
        let mouse = mouse_in(&self.window);
        let through = is_empty(mouse.x, mouse.y);
        if through != self.clicks_go_through {
            self.clicks_go_through = through;
            self.window.setIgnoresMouseEvents(through);
        }
    }

    /// Gives the window exactly this size, in real pixels. Its middle stays where it is, and its lower edge goes down
    /// by `lower`, for when there's more room below the feet than before.
    ///
    /// Only call what you get when the window isn't in use, so in a task of its own. macOS tells GPUI about the new
    /// size at once, and in the middle of its work it wouldn't notice.
    pub fn resize(&self, width: f32, height: f32, lower: f32) -> impl FnOnce() + 'static {
        let (window, scale) = (self.window.clone(), self.window.backingScaleFactor());
        let [width, height, lower] = [width, height, lower].map(|x| f64::from(x.round()) / scale);
        move || {
            let old = window.frame();
            let left = old.origin.x + (old.size.width - width) / 2.0;
            let to = NSRect::new(NSPoint::new(left, old.origin.y - lower), NSSize::new(width, height));
            window.setFrame_display(to, true);
        }
    }

    /// Puts the window exactly there, in real pixels from the upper left corner of its screen: that's how GPUI counts on
    /// a Mac. When you call what you get is the same as for `resize`.
    pub fn place(&self, to: Bounds<i32>) -> impl FnOnce() + 'static {
        let (window, scale) = (self.window.clone(), self.window.backingScaleFactor());
        let [x, y] = [to.origin.x, to.origin.y].map(|x| f64::from(x) / scale);
        let [width, height] = [to.size.width, to.size.height].map(|x| f64::from(x) / scale);
        move || {
            let Some(screen) = window.screen().map(|screen| screen.frame()) else { return };
            let bottom = screen.origin.y + screen.size.height - y - height;
            let at = NSPoint::new(screen.origin.x + x, bottom);
            window.setFrame_display(NSRect::new(at, NSSize::new(width, height)), true);
        }
    }

    /// Memory and CPU since the start, for tests.
    pub fn usage(&self, seconds: f32) -> String {
        // SAFETY: zeros are fine for this plain struct, and the call only fills it in.
        let usage = unsafe {
            let mut usage: libc::rusage = std::mem::zeroed();
            libc::getrusage(libc::RUSAGE_SELF, &raw mut usage);
            usage
        };
        let time = |t: libc::timeval| t.tv_sec as f32 + t.tv_usec as f32 / 1e6;
        format!(
            "{:.1}% of one core, at most {:.0} MB of memory",
            (time(usage.ru_utime) + time(usage.ru_stime)) / seconds * 100.0,
            usage.ru_maxrss as f32 / 1048576.0,
        )
    }
}

fn main_thread() -> MainThreadMarker {
    MainThreadMarker::new().expect("GPUI only runs its windows on the main thread")
}

fn native_view(window: &Window) -> Retained<NSView> {
    let Ok(RawWindowHandle::AppKit(handle)) = HasWindowHandle::window_handle(window).map(|h| h.as_raw())
    else {
        unreachable!("on a Mac, every window has an AppKit handle")
    };
    // SAFETY: it's the view of a window that GPUI has open right now, and this is the main thread.
    unsafe { Retained::retain(handle.ns_view.as_ptr().cast::<NSView>()) }.expect("it isn't null")
}

fn native_window(window: &Window) -> Retained<NSWindow> {
    native_view(window).window().expect("GPUI has put the view into its window")
}

/// Does something with a window when nobody else is using it. Otherwise macOS would tell GPUI about it in the middle of
/// its work.
fn later(window: &Retained<NSWindow>, work: impl FnOnce(&NSWindow) + Send + 'static) {
    let window = MainThreadBound::new(window.clone(), main_thread());
    DispatchQueue::main().exec_async(move || work(window.get(main_thread())));
}

/// GPUI gives every window a title bar that you can't see. It has round corners and a shadow, and macOS doesn't let
/// it go near the menu bar.
fn remove_frame(window: &NSWindow) {
    // Another style takes the keyboard away from the view inside.
    let first = window.firstResponder();
    window.setStyleMask(NSWindowStyleMask::Borderless | NSWindowStyleMask::NonactivatingPanel);
    window.makeFirstResponder(first.as_deref());
    window.setHasShadow(false);
    // Otherwise it's only there while you use our other window.
    window.setHidesOnDeactivate(false);
}

/// Makes the title bar dark, also when macOS is set to light. Only for this window, so the menu in the menu bar still
/// looks like the others there.
pub fn darken_title_bar(window: &Window) {
    later(&native_window(window), |window| {
        // SAFETY: it's only a name, and it never changes.
        let dark = NSAppearance::appearanceNamed(unsafe { NSAppearanceNameDarkAqua });
        window.setAppearance(dark.as_deref());
    });
}

fn hide_from_captures(window: &NSWindow, hides: bool) {
    window.setSharingType(if hides { NSWindowSharingType::None } else { NSWindowSharingType::ReadOnly });
}

/// In real pixels, from the upper left corner of the window.
fn mouse_in(window: &NSWindow) -> Point<i32> {
    let (mouse, area, scale) = (NSEvent::mouseLocation(), window.frame(), window.backingScaleFactor());
    let (x, y) = (mouse.x - area.origin.x, area.origin.y + area.size.height - mouse.y);
    point((x * scale).floor() as i32, (y * scale).floor() as i32)
}

/// How high the main screen is. Everything is counted from its corner.
fn main_height(screens: &[Retained<NSScreen>]) -> f64 {
    screens.first().map_or(0.0, |screen| screen.frame().size.height)
}

/// The screen at this place, or where your mouse is. In points, from the upper left corner of the main screen. Nothing
/// if you chose more contrast: the menus of macOS follow that, and ours don't.
pub fn spot(at: Option<Point<i32>>) -> Option<Spot> {
    if NSWorkspace::sharedWorkspace().accessibilityDisplayShouldIncreaseContrast() {
        return None;
    }
    let screens = NSScreen::screens(main_thread()).to_vec();
    let high = main_height(&screens);
    let mouse = match at {
        Some(at) => NSPoint::new(at.x.into(), high - f64::from(at.y)),
        None => NSEvent::mouseLocation(),
    };
    let is_here = |screen: &&Retained<NSScreen>| {
        let area = screen.frame();
        let (x, y) = (mouse.x - area.origin.x, mouse.y - area.origin.y);
        // At the upper edge, the mouse is exactly as high as the screen.
        (0.0..area.size.width).contains(&x) && y > 0.0 && y <= area.size.height
    };
    let screen = screens.iter().find(is_here).or(screens.first())?;
    let free = screen.visibleFrame();
    let top = high - free.origin.y - free.size.height;
    Some(Spot {
        at: point(mouse.x as i32, (high - mouse.y) as i32),
        screen: Bounds {
            origin: point(free.origin.x as i32, top as i32),
            size: size(free.size.width as i32, free.size.height as i32),
        },
        scale: 1.0,
        text: 1.0,
    })
}

/// From how macOS counts to how we count: from the upper left corner of the main screen, which is this `high`.
fn from_top(it: NSRect, high: f64) -> Bounds<i32> {
    let top = high - it.origin.y - it.size.height;
    Bounds {
        origin: point(it.origin.x.round() as i32, top.round() as i32),
        size: size(it.size.width.round() as i32, it.size.height.round() as i32),
    }
}

/// All of your screens, the main one first.
pub fn screens() -> Vec<Monitor> {
    let screens = NSScreen::screens(main_thread()).to_vec();
    let high = main_height(&screens);
    let about = |(i, screen): (usize, &Retained<NSScreen>)| {
        let area = from_top(screen.frame(), high);
        Monitor {
            name: format!("{}x{} at {}, {}", area.size.width, area.size.height, area.origin.x, area.origin.y),
            area,
            free: from_top(screen.visibleFrame(), high),
            scale: 1.0,
            is_main: i == 0,
        }
    };
    screens.iter().enumerate().map(about).collect()
}

/// Whether macOS shows animations. In its settings, that's under *Accessibility*, *Reduce motion*.
pub fn has_animations() -> bool {
    !NSWorkspace::sharedWorkspace().accessibilityDisplayShouldReduceMotion()
}

/// How many pixels an icon in the menu bar has on your sharpest screen.
pub fn tray_size() -> u32 {
    let screens = NSScreen::screens(main_thread()).to_vec();
    let sharpest = screens.iter().map(|screen| screen.backingScaleFactor()).fold(1.0, f64::max);
    (POINTS * sharpest) as u32
}

/// A small window that's only there for a moment, such as a menu.
pub struct Popup {
    window: Retained<NSWindow>,
    clicks_go_through: bool,
    clicks: u32,
    had_keyboard: bool,
}

impl Popup {
    /// The window must still be hidden.
    pub fn new(window: &Window, hides_from_captures: bool) -> Self {
        let window = native_window(window);
        hide_from_captures(&window, hides_from_captures);
        window.setCanHide(false);
        window.setIgnoresMouseEvents(false);
        Self { window, clicks_go_through: false, clicks: clicks(), had_keyboard: false }
    }

    /// Shows it above everything else, in the points of [`spot`]. Like [`Desktop::resize`], only call what you get in a
    /// task of its own.
    pub fn show(&self, to: Bounds<i32>, takes_keyboard: bool) -> impl FnOnce() + use<> {
        let window = self.window.clone();
        move || {
            remove_frame(&window);
            let high = main_height(&NSScreen::screens(main_thread()).to_vec());
            let [x, y, width, height] =
                [to.origin.x, to.origin.y, to.size.width, to.size.height].map(f64::from);
            let place = NSRect::new(NSPoint::new(x, high - y - height), NSSize::new(width, height));
            window.setFrame_display(place, true);
            window.orderFrontRegardless();
            if takes_keyboard {
                // Only the keyboard. Your program stays the active one.
                window.makeKeyWindow();
            }
        }
    }

    pub fn near(&mut self) -> Option<Near> {
        let has_keyboard = self.window.isKeyWindow();
        let before = std::mem::replace(&mut self.clicks, clicks());
        let left = self.had_keyboard && !has_keyboard;
        self.had_keyboard |= has_keyboard;
        Some(Near { mouse: mouse_in(&self.window), clicked: self.clicks != before, left })
    }

    pub fn let_clicks_through(&mut self, through: bool) {
        if through != self.clicks_go_through && NSEvent::pressedMouseButtons() == 0 {
            self.clicks_go_through = through;
            self.window.setIgnoresMouseEvents(through);
        }
    }
}

/// How often a mouse button was pressed since you logged in, anywhere. That needs no permission.
fn clicks() -> u32 {
    let buttons = [CGEventType::LeftMouseDown, CGEventType::RightMouseDown, CGEventType::OtherMouseDown];
    let count =
        |button| CGEventSource::counter_for_event_type(CGEventSourceStateID::CombinedSessionState, button);
    buttons.map(count).iter().fold(0, |all, count| all.wrapping_add(*count))
}

/// Brings the nearest of these programs that has windows to the front. Says if there is one. Which of its windows comes
/// is up to macOS: choosing one needs a permission.
pub fn bring_to_front(processes: &[u32]) -> bool {
    let program = |id: &u32| {
        let it = NSRunningApplication::runningApplicationWithProcessIdentifier(i32::try_from(*id).ok()?)?;
        // A helper has no windows, such as the one that runs the terminal in an editor.
        (it.activationPolicy() == NSApplicationActivationPolicy::Regular).then_some(it)
    };
    let Some(it) = processes.iter().find_map(program) else { return false };
    let Some(place) = it.bundleURL() else {
        return it.activateWithOptions(NSApplicationActivationOptions::ActivateAllWindows);
    };
    // Since macOS 14, a program that isn't the active one can't hand over the front. Opening one that already runs works.
    let how = NSWorkspaceOpenConfiguration::configuration();
    NSWorkspace::sharedWorkspace().openApplicationAtURL_configuration_completionHandler(&place, &how, None);
    true
}

/// Only Windows needs that.
pub fn let_others_come_to_front() {}

/// A plain message from macOS, for when we can't open a window of our own. It waits until you close it, so it needs a
/// thread of its own.
pub fn tell(title: &str, text: &str) {
    let [title, text, ok] = [title, text, "OK"].map(CFString::from_str);
    let mut answer = 0;
    // SAFETY: all texts and the answer live until the call is done.
    unsafe {
        CFUserNotification::display_alert(
            0.0,
            kCFUserNotificationCautionAlertLevel,
            None,
            None,
            None,
            Some(&title),
            Some(&text),
            Some(&ok),
            None,
            None,
            &raw mut answer,
        )
    };
}

define_class!(
    // SAFETY: NSObject has no rules for those that are made from it, and we don't have a `Drop`.
    #[unsafe(super(NSObject))]
    #[name = "ClankemonReopen"]
    #[ivars = Box<dyn Fn()>]
    struct Reopen;

    impl Reopen {
        #[unsafe(method(reopen:withReply:))]
        fn reopen(&self, _: &NSAppleEventDescriptor, _: &NSAppleEventDescriptor) {
            (self.ivars())();
        }
    }
);

/// Somebody opens the program again while it runs. macOS never starts a second one, and only tells the first. GPUI has
/// that too, but only while it has no window, and the creature is one. Call it once, after the start.
pub fn on_reopen(then: impl Fn() + 'static) {
    let it = Reopen::alloc().set_ivars(Box::new(then) as Box<dyn Fn()>);
    // SAFETY: `init` of NSObject has no arguments and returns the object.
    let it: Retained<Reopen> = unsafe { msg_send![super(it), init] };
    // SAFETY: the method has exactly the two arguments that macOS passes to it.
    unsafe {
        NSAppleEventManager::sharedAppleEventManager().setEventHandler_andSelector_forEventClass_andEventID(
            &it,
            sel!(reopen:withReply:),
            kCoreEventClass,
            kAEReopenApplication,
        );
    }
    // macOS doesn't keep it alive, and it's needed until the end.
    std::mem::forget(it);
}
