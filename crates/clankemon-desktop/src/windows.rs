//! What GPUI can't do on Windows: letting clicks through, dragging without a title bar, hiding from
//! screen sharing, the tray icon and the menu, small windows that open at the mouse, and bringing another
//! program's window to the front.

use std::time::{Duration, Instant};

use clankemon_events::log;
use gpui::{Bounds, Point, Window, point, size};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use tray_icon::menu::{ContextMenu as _, Menu as NativeMenu};
use windows::{
    Win32::{
        Foundation::{FILETIME, HWND, LPARAM, POINT, RECT},
        Graphics::Dwm::{DWMWA_USE_IMMERSIVE_DARK_MODE, DwmFlush, DwmSetWindowAttribute},
        Graphics::Gdi::{
            DISPLAY_DEVICEW, EnumDisplayDevicesW, EnumDisplayMonitors, GetMonitorInfoW, HDC, HMONITOR,
            MONITOR_DEFAULTTONEAREST, MONITORINFO, MONITORINFOEXW, MonitorFromPoint,
        },
        System::{
            ProcessStatus::{GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS, PROCESS_MEMORY_COUNTERS_EX2},
            Registry::{HKEY_CURRENT_USER, RRF_RT_REG_DWORD, RegGetValueW},
            Threading::{GetCurrentProcess, GetProcessTimes},
        },
        UI::{
            Accessibility::{HCF_HIGHCONTRASTON, HIGHCONTRASTW},
            HiDpi::{GetDpiForMonitor, GetDpiForWindow, GetSystemMetricsForDpi, MDT_EFFECTIVE_DPI},
            Input::KeyboardAndMouse::{GetAsyncKeyState, VK_LBUTTON, VK_MBUTTON, VK_RBUTTON},
            Shell::{
                QUNS_BUSY, QUNS_PRESENTATION_MODE, QUNS_RUNNING_D3D_FULL_SCREEN, SHQueryUserNotificationState,
            },
            WindowsAndMessaging::*,
        },
    },
    core::{BOOL, HSTRING, PCWSTR, w},
};

use crate::{
    Entry, Layer, Monitor, Near, Spot, TRAY_ICON,
    native::{self, Tray},
};

pub struct Desktop {
    window: HWND,
    tray: Tray,
    clicks_go_through: bool,
    hidden_by_you: bool,
    rests: bool,
    something_is_fullscreen: bool,
    do_not_disturb: bool,
    shown: bool,
    looked: Instant,
}

pub struct Menu {
    window: HWND,
    items: NativeMenu,
}

impl Menu {
    /// Opens at the mouse, and only returns when the menu is closed.
    pub fn open(&self) {
        // SAFETY: the menu is only opened while our window exists.
        unsafe { self.items.show_context_menu_for_hwnd(self.window.0 as isize, None) };
    }
}

impl Desktop {
    /// `name` is the program's name, for the tray icon.
    pub fn new(window: &Window, name: &'static str, tray_menu: &[Entry], show_in_captures: bool) -> Self {
        let window = handle(window);
        remove_frame(window);
        let it = Self {
            window,
            tray: Tray::new(name, tray_menu),
            clicks_go_through: false,
            hidden_by_you: false,
            rests: false,
            something_is_fullscreen: false,
            do_not_disturb: do_not_disturb(),
            shown: true,
            looked: Instant::now(),
        };
        it.hide_from_captures(!show_in_captures);
        it
    }

    /// Whether screenshots, recordings and screen sharing leave it out. You still see it.
    pub fn hide_from_captures(&self, hides: bool) {
        hide_from_captures(self.window, hides);
    }

    /// A click brings a window to the front, so [`Layer::Behind`] has to be said again now and then.
    pub fn stack(&mut self, layer: Layer) {
        let place = match layer {
            Layer::Top => HWND_TOPMOST,
            Layer::Normal => HWND_NOTOPMOST,
            Layer::Behind => HWND_BOTTOM,
        };
        let only_that = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE;
        if let Err(error) = unsafe { SetWindowPos(self.window, Some(place), 0, 0, 0, 0, only_that) } {
            log::warn("desktop", format_args!("can't change what it's above: {error}"));
        }
    }

    pub fn menu(&self, entries: &[Entry]) -> Option<Menu> {
        let items = native::menu(entries)
            .inspect_err(|error| log::warn("desktop", format_args!("no menu: {error}")))
            .ok()?;
        Some(Menu { window: self.window, items })
    }

    /// The id of what you picked in a menu.
    pub fn choice(&self) -> Option<String> {
        native::choice()
    }

    /// Turns the tray icon orange while agents need you, so you see it even when the creature is hidden.
    pub fn show_in_tray(&mut self, needs_you: usize) {
        self.tray.show(needs_you);
    }

    /// Another menu for the tray icon, for example with other check marks.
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
        let mut area = RECT::default();
        // SAFETY: Windows only fills it in. If the window is gone, it's an error.
        unsafe { GetWindowRect(self.window, &mut area).ok()? };
        Some(bounds(area))
    }

    /// Puts it there, in the pixels of [`screens`]. When you call what you get is the same as for `resize`.
    pub fn move_to(&self, to: Bounds<i32>) -> impl FnOnce() + 'static {
        self.place(to)
    }

    /// You chose *Show or hide*, and not something else that hides it for a while.
    pub fn is_hidden_by_you(&self) -> bool {
        self.hidden_by_you
    }

    pub fn toggle_hidden(&mut self) {
        self.hidden_by_you = !self.hidden_by_you;
    }

    /// Hides or shows the window when needed, and says if it can be seen now.
    pub fn is_visible(&mut self) -> bool {
        if self.looked.elapsed() > Duration::from_secs(1) {
            self.looked = Instant::now();
            self.do_not_disturb = do_not_disturb();
            let state = unsafe { SHQueryUserNotificationState() };
            self.something_is_fullscreen = state.is_ok_and(|s| {
                [QUNS_BUSY, QUNS_PRESENTATION_MODE, QUNS_RUNNING_D3D_FULL_SCREEN].contains(&s)
            });
        }
        let show = !self.hidden_by_you && !self.rests && !self.something_is_fullscreen;
        if show != self.shown {
            self.shown = show;
            _ = unsafe { ShowWindow(self.window, if show { SW_SHOWNOACTIVATE } else { SW_HIDE }) };
        }
        show
    }

    /// If you told Windows that you don't want to be disturbed.
    pub fn do_not_disturb(&self) -> bool {
        self.do_not_disturb
    }

    pub fn is_dragging(&self) -> bool {
        is_button_down()
    }

    /// Moves the window along with the mouse until you let go. Windows can do that too, but it draws a frame around the
    /// whole window instead if you turned off "Show window contents while dragging", and ours is mostly empty.
    pub fn start_drag(&self) {
        let (mut mouse, mut area) = (POINT::default(), RECT::default());
        // SAFETY: Windows only fills in both.
        let is_known =
            unsafe { GetCursorPos(&mut mouse).is_ok() && GetWindowRect(self.window, &mut area).is_ok() };
        if !is_known || area.right <= area.left || area.bottom <= area.top {
            return;
        }
        // Where you grabbed it, as a part of its size: a screen with another zoom level gives it another size.
        let part = |at: i32, from: i32, to: i32| (at - from) as f32 / (to - from) as f32;
        let grabbed = (part(mouse.x, area.left, area.right), part(mouse.y, area.top, area.bottom));
        let window = self.window.0 as isize;
        std::thread::spawn(move || follow_mouse(HWND(window as _), grabbed, mouse));
    }

    /// Lets clicks through where the drawing is empty. Windows can only do that for a whole window,
    /// so we switch it on and off as the mouse moves.
    pub fn let_clicks_through(&mut self, is_empty: impl Fn(i32, i32) -> bool) {
        if self.is_dragging() {
            return;
        }
        let (mut mouse, mut area) = (POINT::default(), RECT::default());
        unsafe {
            if GetCursorPos(&mut mouse).is_err() || GetWindowRect(self.window, &mut area).is_err() {
                return;
            }
        }
        let through = is_empty(mouse.x - area.left, mouse.y - area.top);
        if through != self.clicks_go_through {
            self.clicks_go_through = through;
            let_clicks_through(self.window, through);
        }
    }

    /// Gives the window exactly this size, in real pixels. Its middle stays where it is, and its lower edge
    /// goes down by `lower`, for when there's more room below the feet than before.
    /// GPUI would add room for the frame that we removed, and then the picture gets blurry.
    ///
    /// Only call what you get when the window isn't in use, so in a task of its own. Windows tells GPUI about
    /// the new size at once, and in the middle of its work it wouldn't notice.
    pub fn resize(&self, width: f32, height: f32, lower: f32) -> impl FnOnce() + 'static {
        let (window, width, height) = (self.window, width.round() as i32, height.round() as i32);
        let lower = lower.round() as i32;
        move || {
            let mut area = RECT::default();
            // SAFETY: if the window is gone, both calls only return an error.
            unsafe {
                if GetWindowRect(window, &mut area).is_ok() {
                    let left = (area.left + area.right - width) / 2;
                    let quietly = SWP_NOZORDER | SWP_NOACTIVATE;
                    _ = SetWindowPos(
                        window,
                        None,
                        left,
                        area.bottom + lower - height,
                        width,
                        height,
                        quietly,
                    );
                }
            }
        }
    }

    /// Puts the window exactly there, in real pixels. When you call what you get is the same as for `resize`.
    pub fn place(&self, to: Bounds<i32>) -> impl FnOnce() + 'static {
        let window = self.window;
        move || {
            let (at, size) = (to.origin, to.size);
            let quietly = SWP_NOZORDER | SWP_NOACTIVATE;
            // SAFETY: if the window is gone, it only returns an error.
            _ = unsafe { SetWindowPos(window, None, at.x, at.y, size.width, size.height, quietly) };
        }
    }

    /// Memory and CPU since the start, for tests.
    pub fn usage(&self, seconds: f32) -> String {
        let mut memory = PROCESS_MEMORY_COUNTERS_EX2::default();
        let size = size_of::<PROCESS_MEMORY_COUNTERS_EX2>() as u32;
        let [mut created, mut ended, mut kernel, mut user] = [FILETIME::default(); 4];
        unsafe {
            let process = GetCurrentProcess();
            let counters = (&raw mut memory).cast::<PROCESS_MEMORY_COUNTERS>();
            if GetProcessMemoryInfo(process, counters, size).is_err()
                || GetProcessTimes(process, &mut created, &mut ended, &mut kernel, &mut user).is_err()
            {
                return "usage unknown".into();
            }
        }
        format!(
            "{:.1}% of one core, {:.0} MB of memory ({:.0} MB private)",
            (ticks(kernel) + ticks(user)) as f32 / 1e7 / seconds * 100.0,
            memory.WorkingSetSize as f32 / 1048576.0,
            memory.PrivateUsage as f32 / 1048576.0,
        )
    }
}

fn is_button_down() -> bool {
    // SAFETY: both only read something. The highest bit says that the button is down right now, and it means the button
    // itself, so for a left-handed mouse it's the other one.
    unsafe {
        let main = if GetSystemMetrics(SM_SWAPBUTTON) != 0 { VK_RBUTTON } else { VK_LBUTTON };
        GetAsyncKeyState(main.0 as i32) < 0
    }
}

/// Runs in a thread of its own, once for each picture on the screen. That's smoother than our own pictures.
fn follow_mouse(window: HWND, grabbed: (f32, f32), start: POINT) {
    let mut last = start;
    while is_button_down() {
        // SAFETY: if the window is gone, all of these only return an error.
        unsafe {
            if DwmFlush().is_err() {
                std::thread::sleep(Duration::from_millis(8));
            }
            let (mut mouse, mut area) = (POINT::default(), RECT::default());
            if GetCursorPos(&mut mouse).is_err() || mouse == last {
                continue;
            }
            if GetWindowRect(window, &mut area).is_err() {
                return;
            }
            last = mouse;
            let part = |part: f32, size: i32| (part * size as f32).round() as i32;
            let left = mouse.x - part(grabbed.0, area.right - area.left);
            let top = mouse.y - part(grabbed.1, area.bottom - area.top);
            // The thread of the window does it when it has time, so nobody waits for the other.
            let quietly = SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS;
            _ = SetWindowPos(window, None, left, top, 0, 0, quietly);
        }
    }
}

fn handle(window: &Window) -> HWND {
    let Ok(RawWindowHandle::Win32(handle)) = HasWindowHandle::window_handle(window).map(|h| h.as_raw())
    else {
        unreachable!("on Windows, every window has a Win32 handle")
    };
    HWND(handle.hwnd.get() as _)
}

/// Makes the title bar dark, also when Windows is set to light.
pub fn darken_title_bar(window: &Window) {
    let dark = BOOL::from(true);
    // SAFETY: it's our own window, and Windows only reads the setting during the call.
    let done = unsafe {
        let size = size_of::<BOOL>() as u32;
        DwmSetWindowAttribute(handle(window), DWMWA_USE_IMMERSIVE_DARK_MODE, (&raw const dark).cast(), size)
    };
    // Older ones can't, and then it's only a white bar.
    if let Err(error) = done {
        eprintln!("can't make the title bar dark: {error}");
    }
}

fn hide_from_captures(window: HWND, hides: bool) {
    let affinity = if hides { WDA_EXCLUDEFROMCAPTURE } else { WDA_NONE };
    // SAFETY: this and all calls below use our own window, on the thread that made it.
    if let Err(error) = unsafe { SetWindowDisplayAffinity(window, affinity) } {
        log::warn("desktop", format_args!("can't change if it's in screenshots: {error}"));
    }
}

fn let_clicks_through(window: HWND, through: bool) {
    let both = (WS_EX_TRANSPARENT | WS_EX_LAYERED).0 as isize;
    unsafe {
        let style = GetWindowLongPtrW(window, GWL_EXSTYLE);
        SetWindowLongPtrW(window, GWL_EXSTYLE, if through { style | both } else { style & !both });
    }
}

/// The screen at this place, or where your mouse is. Nothing if you chose high contrast in Windows: its own
/// menus follow that, and ours don't.
pub fn spot(at: Option<Point<i32>>) -> Option<Spot> {
    let mut contrast = HIGHCONTRASTW { cbSize: size_of::<HIGHCONTRASTW>() as u32, ..Default::default() };
    let mut mouse = POINT::default();
    let mut info = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
    let (mut dpi, mut same) = (96, 96);
    // SAFETY: Windows only fills in these values, and each one says how big it is.
    unsafe {
        let into = Some((&raw mut contrast).cast());
        let known = SystemParametersInfoW(SPI_GETHIGHCONTRAST, contrast.cbSize, into, Default::default());
        if known.is_ok() && contrast.dwFlags.contains(HCF_HIGHCONTRASTON) {
            return None;
        }
        match at {
            Some(at) => mouse = POINT { x: at.x, y: at.y },
            None => GetCursorPos(&mut mouse).ok()?,
        }
        let monitor = MonitorFromPoint(mouse, MONITOR_DEFAULTTONEAREST);
        GetMonitorInfoW(monitor, &mut info).ok().ok()?;
        GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut dpi, &mut same).ok()?;
    }
    let work = info.rcWork;
    Some(Spot {
        at: point(mouse.x, mouse.y),
        screen: Bounds {
            origin: point(work.left, work.top),
            size: size(work.right - work.left, work.bottom - work.top),
        },
        scale: dpi as f32 / 96.0,
        text: text_size(),
    })
}

fn bounds(area: RECT) -> Bounds<i32> {
    Bounds { origin: point(area.left, area.top), size: size(area.right - area.left, area.bottom - area.top) }
}

/// All of your screens, in the order in which Windows numbers them.
pub fn screens() -> Vec<Monitor> {
    unsafe extern "system" fn add(monitor: HMONITOR, _: HDC, _: *mut RECT, all: LPARAM) -> BOOL {
        // SAFETY: `EnumDisplayMonitors` hands us back our own pointer, while `all` still exists.
        unsafe { &mut *(all.0 as *mut Vec<HMONITOR>) }.push(monitor);
        true.into()
    }
    let mut all: Vec<HMONITOR> = Vec::new();
    // SAFETY: the call is over before `all` is gone.
    _ = unsafe { EnumDisplayMonitors(None, None, Some(add), LPARAM(&raw mut all as isize)) };
    let mut all: Vec<_> = all.into_iter().filter_map(about).collect();
    // The tenth one comes after the second one.
    all.sort_by_key(|(device, _)| (device.len(), device.clone()));
    all.into_iter().map(|(_, monitor)| monitor).collect()
}

/// The name that Windows gives it for now, and everything else.
fn about(monitor: HMONITOR) -> Option<(String, Monitor)> {
    let text = |letters: &[u16]| {
        String::from_utf16_lossy(letters.split(|letter| *letter == 0).next().unwrap_or_default())
    };
    let mut info = MONITORINFOEXW::default();
    info.monitorInfo.cbSize = size_of::<MONITORINFOEXW>() as u32;
    let mut device = DISPLAY_DEVICEW { cb: size_of::<DISPLAY_DEVICEW>() as u32, ..Default::default() };
    let (mut dpi, mut same) = (96, 96);
    // SAFETY: Windows only fills in these values, and each one says how big it is.
    unsafe {
        GetMonitorInfoW(monitor, (&raw mut info).cast()).ok().ok()?;
        _ = GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut dpi, &mut same);
        // The last number asks for the name of the screen itself. The other one can change when you plug in another.
        _ = EnumDisplayDevicesW(PCWSTR(info.szDevice.as_ptr()), 0, &mut device, 1);
    }
    let (now, own) = (text(&info.szDevice), text(&device.DeviceID));
    let monitor = Monitor {
        name: if own.is_empty() { now.clone() } else { own },
        area: bounds(info.monitorInfo.rcMonitor),
        free: bounds(info.monitorInfo.rcWork),
        scale: dpi as f32 / 96.0,
        // MONITORINFOF_PRIMARY
        is_main: info.monitorInfo.dwFlags & 1 != 0,
    };
    Some((now, monitor))
}

/// "Make text bigger", from the settings of Windows.
fn text_size() -> f32 {
    let (mut percent, mut size) = (100u32, 4);
    let (key, name) = (w!(r"Software\Microsoft\Accessibility"), w!("TextScaleFactor"));
    let into = Some((&raw mut percent).cast());
    // SAFETY: Windows writes at most `size` bytes to `percent`, and it's 4 bytes big.
    let result =
        unsafe { RegGetValueW(HKEY_CURRENT_USER, key, name, RRF_RT_REG_DWORD, None, into, Some(&mut size)) };
    if result.is_ok() { (percent as f32 / 100.0).clamp(1.0, 2.25) } else { 1.0 }
}

/// Whether Windows shows animations. In its settings, that's under *Accessibility*, *Visual effects*.
pub fn has_animations() -> bool {
    let mut has = BOOL(1);
    let into = Some((&raw mut has).cast());
    // SAFETY: Windows writes one `BOOL`. If it doesn't work, the value stays as it is.
    _ = unsafe { SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, into, Default::default()) };
    has.as_bool()
}

/// How wide and high the taskbar draws an icon next to the clock. With exactly this size, it's sharp.
pub fn tray_size() -> u32 {
    // SAFETY: these calls only ask for numbers. Without a taskbar, the first one is an error.
    let size = unsafe {
        FindWindowW(w!("Shell_TrayWnd"), None)
            .map(|taskbar| GetSystemMetricsForDpi(SM_CXSMICON, GetDpiForWindow(taskbar)))
    };
    let size = size.ok().and_then(|size| u32::try_from(size).ok());
    size.filter(|size| (16..=64).contains(size)).unwrap_or(TRAY_ICON)
}

/// A small window that's only there for a moment, such as a menu.
pub struct Popup {
    window: HWND,
    clicks_go_through: bool,
    a_button_is_down: bool,
    had_keyboard: bool,
}

impl Popup {
    /// The window must still be hidden.
    pub fn new(window: &Window, hides_from_captures: bool) -> Self {
        let window = handle(window);
        remove_frame(window);
        hide_from_captures(window, hides_from_captures);
        // This forgets the clicks from before, and the button that opened it is still down.
        let _ = clicks();
        Self { window, clicks_go_through: false, a_button_is_down: true, had_keyboard: false }
    }

    /// Shows it above everything else. Like [`Desktop::resize`], only call what you get in a task of its own.
    pub fn show(&self, to: Bounds<i32>, takes_keyboard: bool) -> impl FnOnce() + use<> {
        let window = self.window;
        move || {
            let place = || {
                let (at, size) = (to.origin, to.size);
                let top = Some(HWND_TOPMOST);
                _ = unsafe { SetWindowPos(window, top, at.x, at.y, size.width, size.height, SWP_NOACTIVATE) };
            };
            // On a screen with another scale, Windows changes the size, so we have to say it again.
            place();
            place();
            unsafe {
                _ = ShowWindow(window, SW_SHOWNOACTIVATE);
                if takes_keyboard {
                    _ = SetForegroundWindow(window);
                }
            }
        }
    }

    pub fn near(&mut self) -> Option<Near> {
        let (mut mouse, mut area) = (POINT::default(), RECT::default());
        let has_keyboard = unsafe {
            GetCursorPos(&mut mouse).ok()?;
            GetWindowRect(self.window, &mut area).ok()?;
            GetForegroundWindow() == self.window
        };
        let (is_down, was_quick) = clicks();
        let clicked = !self.a_button_is_down && (is_down || was_quick);
        self.a_button_is_down = is_down;
        let left = self.had_keyboard && !has_keyboard;
        self.had_keyboard |= has_keyboard;
        Some(Near { mouse: point(mouse.x - area.left, mouse.y - area.top), clicked, left })
    }

    pub fn let_clicks_through(&mut self, through: bool) {
        if through != self.clicks_go_through && !self.a_button_is_down {
            self.clicks_go_through = through;
            let_clicks_through(self.window, through);
        }
    }
}

/// If a mouse button is down now, and if one was pressed since the last time.
fn clicks() -> (bool, bool) {
    let states = [VK_LBUTTON, VK_RBUTTON, VK_MBUTTON].map(|b| unsafe { GetAsyncKeyState(b.0 as i32) });
    (states.iter().any(|s| *s < 0), states.iter().any(|s| s & 1 != 0))
}

/// Brings the window of the nearest of these programs that has one to the front. Says if it worked.
pub fn bring_to_front(processes: &[u32]) -> bool {
    struct Search<'a> {
        processes: &'a [u32],
        best: Option<(usize, HWND)>,
    }
    unsafe extern "system" fn look(window: HWND, search: LPARAM) -> BOOL {
        // SAFETY: `EnumWindows` hands us back our own pointer, while `search` still exists.
        let search = unsafe { &mut *(search.0 as *mut Search) };
        let (mut process, mut title) = (0, [0u16; 2]);
        let is_real = unsafe {
            GetWindowThreadProcessId(window, Some(&mut process));
            IsWindowVisible(window).as_bool() && GetWindowTextW(window, &mut title) > 0
        };
        let distance = search.processes.iter().position(|p| *p == process);
        if let Some(distance) = distance.filter(|_| is_real)
            && search.best.is_none_or(|(best, _)| distance < best)
        {
            search.best = Some((distance, window));
        }
        true.into()
    }
    let mut search = Search { processes, best: None };
    unsafe {
        _ = EnumWindows(Some(look), LPARAM(&raw mut search as isize));
        let Some((_, window)) = search.best else { return false };
        if IsIconic(window).as_bool() {
            _ = ShowWindow(window, SW_RESTORE);
        }
        SetForegroundWindow(window).as_bool()
    }
}

/// Windows only lets a program take the front if you've just used it. You've just started us, so we hand that on
/// to the one that's already running.
pub fn let_others_come_to_front() {
    // SAFETY: it only takes a number. If Windows doesn't allow it, the other window blinks in the taskbar.
    _ = unsafe { AllowSetForegroundWindow(ASFW_ANY) };
}

/// A plain message from Windows, for when we can't open a window of our own. It waits until you close it, so it
/// needs a thread of its own.
pub fn tell(title: &str, text: &str) {
    let (title, text) = (HSTRING::from(title), HSTRING::from(text));
    // SAFETY: both texts live until the call is done.
    unsafe { MessageBoxW(None, &text, &title, MB_OK | MB_ICONWARNING | MB_SETFOREGROUND) };
}

/// Windows has no official way to ask this. Other programs ask like this too. If it ever stops working, the
/// creature talks as usual.
fn do_not_disturb() -> bool {
    #[link(name = "ntdll", kind = "raw-dylib")]
    unsafe extern "system" {
        fn NtQueryWnfStateData(
            name: *const u64,
            kind: *const u8,
            scope: *const u8,
            stamp: *mut u32,
            data: *mut u32,
            size: *mut u32,
        ) -> i32;
    }
    /// `WNF_SHEL_QUIETHOURS_ACTIVE_PROFILE_CHANGED`: 0 is off, 1 lets important things through, 2 only alarms.
    const PROFILE: u64 = 0x0D83_063E_A3BF_1C75;
    let (mut stamp, mut profile, mut size) = (0, 0, 4);
    // SAFETY: Windows writes at most `size` bytes to `profile`, and it's 4 bytes big.
    let result = unsafe {
        NtQueryWnfStateData(&PROFILE, std::ptr::null(), std::ptr::null(), &mut stamp, &mut profile, &mut size)
    };
    result >= 0 && profile > 0
}

/// Windows counts time in steps of 100 nanoseconds.
fn ticks(time: FILETIME) -> u64 {
    (time.dwHighDateTime as u64) << 32 | time.dwLowDateTime as u64
}

/// GPUI leaves a thin frame around the window on Windows 10. A plain popup has none.
fn remove_frame(window: HWND) {
    unsafe {
        let shown = GetWindowLongPtrW(window, GWL_STYLE) & WS_VISIBLE.0 as isize;
        SetWindowLongPtrW(window, GWL_STYLE, WS_POPUP.0 as isize | shown);
        let only_the_frame = SWP_FRAMECHANGED | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE;
        if let Err(error) = SetWindowPos(window, None, 0, 0, 0, 0, only_the_frame) {
            log::warn("desktop", format_args!("can't remove the frame: {error}"));
        }
    }
}
