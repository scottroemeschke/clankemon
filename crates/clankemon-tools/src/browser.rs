//! Has a browser without a window draw a page. It's for what only a browser does the way people see it: text, and a
//! page's layout.
//!
//! It takes the newest one that Playwright has downloaded, or a Chrome or Chromium that's installed. `CHROME=<file>`
//! names another one.

use std::{
    env, fs,
    path::{Path, PathBuf},
    process::{self, Command, Stdio},
    sync::atomic::{AtomicU32, Ordering},
};

use anyhow::{Context as _, Result, ensure};

/// A page with its files, in a folder of its own that's gone afterwards.
pub struct Page {
    folder: PathBuf,
    files: u32,
    pub width: u32,
    pub height: u32,
    /// Pixels for each unit of the page.
    pub scale: f32,
}

impl Page {
    pub fn new(width: u32, height: u32) -> Result<Self> {
        static PAGES: AtomicU32 = AtomicU32::new(0);
        let number = PAGES.fetch_add(1, Ordering::Relaxed);
        let folder = env::temp_dir().join(format!("clankemon-page-{}-{number}", process::id()));
        fs::create_dir_all(&folder)?;
        Ok(Self { folder, files: 0, width, height, scale: 1.0 })
    }

    /// Puts a drawing next to the page, and gives the name that the page can use.
    pub fn svg(&mut self, text: &str) -> Result<String> {
        self.file("svg", text.as_bytes())
    }

    pub fn file(&mut self, kind: &str, content: &[u8]) -> Result<String> {
        self.files += 1;
        let name = format!("{}.{kind}", self.files);
        fs::write(self.folder.join(&name), content)?;
        Ok(name)
    }

    /// The page as a PNG. What the page doesn't paint stays see-through.
    pub fn picture(&self, html: &str) -> Result<Vec<u8>> {
        let (page, out) = (self.folder.join("page.html"), self.folder.join("page.png"));
        fs::write(&page, format!("<!doctype html><meta charset=utf-8>{html}"))?;
        let output = Command::new(browser()?)
            .args(["--headless", "--disable-gpu", "--hide-scrollbars", "--allow-file-access-from-files"])
            .args(["--default-background-color=00000000", "--run-all-compositor-stages-before-draw"])
            // The page's own clock runs ahead by that much, so that everything is loaded.
            .arg("--virtual-time-budget=2000")
            .arg(format!("--user-data-dir={}", self.folder.join("profile").display()))
            .arg(format!("--window-size={},{}", self.width, self.height))
            .arg(format!("--force-device-scale-factor={}", self.scale))
            .arg(format!("--screenshot={}", out.display()))
            .arg(format!("file://{}", page.display()))
            .stdin(Stdio::null())
            .output()?;
        let said = String::from_utf8_lossy(&output.stderr);
        ensure!(output.status.success() && out.exists(), "the browser made no picture: {said}");
        Ok(fs::read(out)?)
    }
}

impl Drop for Page {
    fn drop(&mut self) {
        // It's in the folder for temporary files, so it does no harm if this fails.
        let _ = fs::remove_dir_all(&self.folder);
    }
}

fn browser() -> Result<PathBuf> {
    if let Some(named) = env::var_os("CHROME") {
        return Ok(named.into());
    }
    let cache = env::home_dir().context("there's no home folder")?.join(".cache/ms-playwright");
    let names = ["google-chrome", "chromium", "chromium-browser", "chrome"];
    let paths = env::var_os("PATH").unwrap_or_default();
    let installed = || env::split_paths(&paths).flat_map(|folder| names.map(|name| folder.join(name)));
    downloaded(&cache)
        .or_else(|| installed().find(|file| file.is_file()))
        .context("this needs Chrome or Chromium. If it isn't in the PATH, name its file with CHROME=<file>")
}

/// `chromium_headless_shell-<version>/<system>/chrome-headless-shell`, the newest one.
fn downloaded(cache: &Path) -> Option<PathBuf> {
    let version = |name: &str| name.strip_prefix("chromium_headless_shell-")?.parse::<u32>().ok();
    let folders = fs::read_dir(cache).ok()?.flatten();
    let mut all: Vec<_> =
        folders.filter_map(|it| Some((version(it.file_name().to_str()?)?, it.path()))).collect();
    all.sort();
    let shell = |folder: PathBuf| {
        let systems = fs::read_dir(folder).ok()?.flatten();
        systems.map(|system| system.path().join("chrome-headless-shell")).find(|file| file.is_file())
    };
    all.into_iter().rev().find_map(|(_, folder)| shell(folder))
}
