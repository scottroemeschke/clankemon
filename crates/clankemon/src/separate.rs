//! `--separate FOLDER`: a second Clankemon next to yours, to test a build or to take pictures. It has its own data in
//! that folder and its own connection, so the two never meet. Without it, there's only ever one.

use std::{
    path::{Path, PathBuf},
    sync::atomic::{AtomicBool, Ordering},
};

use anyhow::{Context as _, Result};

static IS_SEPARATE: AtomicBool = AtomicBool::new(false);

/// This one isn't the real one.
pub fn is_separate() -> bool {
    IS_SEPARATE.load(Ordering::Relaxed)
}

/// Call it before anything reads or connects, and before there's a second thread.
pub fn set_up(folder: &Path) -> Result<()> {
    std::fs::create_dir_all(folder).context("can't make the folder")?;
    let folder = std::path::absolute(folder).context("can't find the folder")?;
    // SAFETY: nothing else runs yet that could read them at the same time.
    unsafe {
        std::env::set_var("CLANKEMON_PIPE", connection(&folder));
        std::env::set_var("CLANKEMON_HOME", &folder);
    }
    IS_SEPARATE.store(true, Ordering::Relaxed);
    Ok(())
}

/// The same folder always has the same one, so a second start with it finds the first.
fn connection(folder: &Path) -> PathBuf {
    if !cfg!(windows) {
        return folder.join("runtime.sock");
    }
    let letters = folder.to_string_lossy().to_lowercase();
    let letters: String = letters.chars().map(|c| if c.is_alphanumeric() { c } else { '-' }).collect();
    format!("clankemon-separate{letters}").into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_folder_has_its_own_connection() {
        let [a, b] = ["/tests/a", "/tests/b"].map(|folder| connection(Path::new(folder)));
        assert_ne!(a, b);
        assert_eq!(a, connection(Path::new("/tests/a")));
    }
}
