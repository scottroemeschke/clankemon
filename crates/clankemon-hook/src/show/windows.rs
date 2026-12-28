//! The terminal on Windows. One in WSL is the same, because Windows gives us a console there too.

use std::{
    io::Write as _,
    sync::atomic::{AtomicBool, Ordering},
    time::Duration,
};

use windows::{
    Win32::{
        Foundation::{HANDLE, WAIT_OBJECT_0},
        System::{
            Console::{
                CONSOLE_MODE, CONSOLE_SCREEN_BUFFER_INFO, ENABLE_ECHO_INPUT, ENABLE_LINE_INPUT,
                ENABLE_PROCESSED_INPUT, ENABLE_PROCESSED_OUTPUT, ENABLE_VIRTUAL_TERMINAL_PROCESSING,
                GetConsoleMode, GetConsoleOutputCP, GetConsoleScreenBufferInfo, GetStdHandle, INPUT_RECORD,
                KEY_EVENT, ReadConsoleInputW, STD_HANDLE, STD_INPUT_HANDLE, STD_OUTPUT_HANDLE,
                SetConsoleCtrlHandler, SetConsoleMode, SetConsoleOutputCP,
            },
            Threading::WaitForSingleObject,
        },
    },
    core::BOOL,
};

/// Ctrl+C, or the terminal was closed.
static IS_OVER: AtomicBool = AtomicBool::new(false);
const UTF_8: u32 = 65001;

unsafe extern "system" fn stop(_: u32) -> BOOL {
    IS_OVER.store(true, Ordering::Relaxed);
    BOOL(1)
}

/// Columns and rows.
pub fn size() -> (usize, usize) {
    let mut info = CONSOLE_SCREEN_BUFFER_INFO::default();
    // SAFETY: it only fills in the struct.
    let known = unsafe {
        GetStdHandle(STD_OUTPUT_HANDLE).and_then(|out| GetConsoleScreenBufferInfo(out, &raw mut info))
    };
    let window = info.srWindow;
    let long = |from: i16, to: i16| usize::try_from(i32::from(to) - i32::from(from) + 1).unwrap_or(0);
    match known {
        Ok(()) => (long(window.Left, window.Right), long(window.Top, window.Bottom)),
        Err(_) => (80, 24),
    }
}

/// Together with how it was before.
type Console = (HANDLE, CONSOLE_MODE);

pub struct Terminal {
    /// `None` if they come from a file.
    keys: Option<Console>,
    has_keys: bool,
    out: Console,
    letters: u32,
}

fn console(which: STD_HANDLE) -> Option<Console> {
    let mut mode = CONSOLE_MODE::default();
    // SAFETY: it only fills in the mode.
    unsafe {
        let handle = GetStdHandle(which).ok()?;
        GetConsoleMode(handle, &raw mut mode).ok()?;
        Some((handle, mode))
    }
}

impl Terminal {
    pub fn open() -> Option<Self> {
        let (out, keys) = (console(STD_OUTPUT_HANDLE)?, console(STD_INPUT_HANDLE));
        // SAFETY: both are consoles, and the handler only sets a flag.
        let terminal = unsafe {
            let new = out.1 | ENABLE_PROCESSED_OUTPUT | ENABLE_VIRTUAL_TERMINAL_PROCESSING;
            SetConsoleMode(out.0, new).ok()?;
            let terminal = Self { keys, has_keys: keys.is_some(), out, letters: GetConsoleOutputCP() };
            if let Some((keys, mode)) = keys {
                // Each key arrives at once and isn't shown.
                let new = (mode | ENABLE_PROCESSED_INPUT) & !(ENABLE_LINE_INPUT | ENABLE_ECHO_INPUT);
                _ = SetConsoleMode(keys, new);
            }
            _ = SetConsoleOutputCP(UTF_8);
            _ = SetConsoleCtrlHandler(Some(stop), true);
            terminal
        };
        // A screen of its own, so that what you did before is still there afterwards.
        let mut out = std::io::stdout();
        out.write_all(b"\x1b[?1049h\x1b[?25l").and_then(|()| out.flush()).ok()?;
        Some(terminal)
    }

    pub fn is_over(&self) -> bool {
        IS_OVER.load(Ordering::Relaxed)
    }

    /// Waits that long, or until you press a key.
    pub fn wait(&mut self, long: Duration) {
        let Some((keys, _)) = self.keys.filter(|_| self.has_keys) else { return std::thread::sleep(long) };
        let (mut read, mut count) = ([INPUT_RECORD::default(); 32], 0);
        // SAFETY: it's a console, and it's told how many records fit.
        unsafe {
            if WaitForSingleObject(keys, long.as_millis().try_into().unwrap_or(u32::MAX)) != WAIT_OBJECT_0 {
                return;
            }
            self.has_keys = ReadConsoleInputW(keys, &mut read, &raw mut count).is_ok();
        }
        for record in read.iter().take(count as usize).filter(|r| u32::from(r.EventType) == KEY_EVENT) {
            // SAFETY: the type says which one of them it is.
            let (is_down, letter) = unsafe {
                let key = record.Event.KeyEvent;
                (key.bKeyDown.as_bool(), key.uChar.UnicodeChar)
            };
            // 3 is Ctrl+C, where it arrives as a key.
            if is_down && [u16::from(b'q'), u16::from(b'Q'), 3].contains(&letter) {
                IS_OVER.store(true, Ordering::Relaxed);
            }
        }
    }
}

impl Drop for Terminal {
    fn drop(&mut self) {
        let mut out = std::io::stdout();
        _ = out.write_all(b"\x1b[0m\x1b[?25h\x1b[?1049l").and_then(|()| out.flush());
        // SAFETY: it's what the console itself told us.
        unsafe {
            _ = SetConsoleMode(self.out.0, self.out.1);
            _ = SetConsoleOutputCP(self.letters);
            if let Some((keys, mode)) = self.keys {
                _ = SetConsoleMode(keys, mode);
            }
        }
    }
}
