//! The terminal on Linux and on a Mac.

use std::{
    io::Write as _,
    sync::atomic::{AtomicBool, Ordering},
    time::Duration,
};

/// Somebody wants us to stop: Ctrl+C, `kill`, or the terminal was closed.
static IS_OVER: AtomicBool = AtomicBool::new(false);

extern "C" fn stop(_: libc::c_int) {
    IS_OVER.store(true, Ordering::Relaxed);
}

/// Columns and rows.
pub fn size() -> (usize, usize) {
    // SAFETY: it only fills in the struct.
    let size = unsafe {
        let mut size: libc::winsize = std::mem::zeroed();
        libc::ioctl(libc::STDOUT_FILENO, libc::TIOCGWINSZ, &raw mut size);
        size
    };
    // Some don't know it.
    if size.ws_col == 0 || size.ws_row == 0 { (80, 24) } else { (size.ws_col.into(), size.ws_row.into()) }
}

pub struct Terminal {
    /// How it was before, if we could change it.
    before: Option<libc::termios>,
    /// Without keys, waiting for one would come back at once.
    has_keys: bool,
}

impl Terminal {
    pub fn open() -> Option<Self> {
        for signal in [libc::SIGINT, libc::SIGTERM, libc::SIGHUP, libc::SIGQUIT] {
            // SAFETY: the handler only sets a flag.
            unsafe { libc::signal(signal, stop as *const () as libc::sighandler_t) };
        }
        // SAFETY: zeros are fine for this plain struct, and it's only used if it was filled in.
        let before = unsafe {
            let mut now: libc::termios = std::mem::zeroed();
            (libc::tcgetattr(libc::STDIN_FILENO, &raw mut now) == 0).then_some(now)
        };
        if let Some(mut new) = before {
            // Each key arrives at once and isn't shown. Ctrl+C still ends us, and Ctrl+Z does nothing, because it would
            // leave a terminal without a cursor.
            new.c_lflag &= !(libc::ICANON | libc::ECHO);
            new.c_cc[libc::VSUSP] = libc::_POSIX_VDISABLE;
            // SAFETY: it's the struct from above.
            unsafe { libc::tcsetattr(libc::STDIN_FILENO, libc::TCSANOW, &raw const new) };
        }
        let terminal = Self { before, has_keys: before.is_some() };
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
        if !self.has_keys {
            return std::thread::sleep(long);
        }
        let mut keys = libc::pollfd { fd: libc::STDIN_FILENO, events: libc::POLLIN, revents: 0 };
        let mut read = [0u8; 64];
        // SAFETY: there's one struct, and it reads at most that many bytes.
        let count = unsafe {
            if libc::poll(&raw mut keys, 1, long.as_millis().try_into().unwrap_or(i32::MAX)) <= 0 {
                return;
            }
            libc::read(libc::STDIN_FILENO, read.as_mut_ptr().cast(), read.len())
        };
        match usize::try_from(count) {
            Ok(1..) if matches!(read[0], b'q' | b'Q') => IS_OVER.store(true, Ordering::Relaxed),
            Ok(1..) => {}
            // The terminal is gone, or a signal came while it read.
            _ => self.has_keys = false,
        }
    }
}

impl Drop for Terminal {
    fn drop(&mut self) {
        let mut out = std::io::stdout();
        _ = out.write_all(b"\x1b[0m\x1b[?25h\x1b[?1049l").and_then(|()| out.flush());
        if let Some(before) = &self.before {
            // SAFETY: it's what the terminal itself told us.
            unsafe { libc::tcsetattr(libc::STDIN_FILENO, libc::TCSANOW, before) };
        }
    }
}
