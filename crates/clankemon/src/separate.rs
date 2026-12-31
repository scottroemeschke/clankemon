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
    let folder = std::path::absolute(folder).context("can't find the folder")?;
    let connection = connection(&folder)?;
    std::fs::create_dir_all(&folder).context("can't make the folder")?;
    // SAFETY: nothing else runs yet that could read them at the same time.
    unsafe {
        std::env::set_var("CLANKEMON_PIPE", connection);
        std::env::set_var("CLANKEMON_HOME", &folder);
    }
    IS_SEPARATE.store(true, Ordering::Relaxed);
    Ok(())
}

/// The same folder always has the same one, so a second start with it finds the first.
fn connection(folder: &Path) -> Result<PathBuf> {
    #[cfg(unix)]
    {
        let socket = folder.join("runtime.sock");
        std::os::unix::net::SocketAddr::from_pathname(&socket)
            .context("the path of the folder is too long. It can have about 90 letters")?;
        Ok(socket)
    }
    #[cfg(not(unix))]
    {
        let letters = folder.to_string_lossy().to_lowercase();
        // A name can't have a backslash. The others keep their number, so that `a-b` isn't `a\b`.
        let letters = letters.chars().map(|c| match c {
            '\\' => "-".into(),
            c if c.is_alphanumeric() => c.to_string(),
            c => format!("_{:x}_", u32::from(c)),
        });
        Ok(format!("clankemon-separate{}", letters.collect::<String>()).into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_folder_has_its_own_connection() {
        let connection = |folder: &str| connection(Path::new(folder)).unwrap();
        assert_ne!(connection("/tests/a"), connection("/tests/b"));
        assert_ne!(connection(r"C:\tests\a-b"), connection(r"C:\tests\a\b"));
        assert_eq!(connection("/tests/a"), connection("/tests/a"));
    }

    #[cfg(unix)]
    #[test]
    fn a_socket_cant_have_a_long_path() {
        assert!(connection(&Path::new("/tests").join("a".repeat(100))).is_err());
    }
}
