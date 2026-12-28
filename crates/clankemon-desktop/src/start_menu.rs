//! A line in your start menu, for people who built the program themselves. The installer makes its own.

use std::path::{Path, PathBuf};

use anyhow::{Context as _, Result};
use windows::{
    Win32::{
        System::Com::{
            CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx, CoUninitialize,
            IPersistFile,
        },
        UI::Shell::{IShellLinkW, ShellLink},
    },
    core::{HSTRING, Interface as _},
};

/// Only if `cargo install` put us where we are. Then nobody else has made one.
pub fn add(name: &str) -> Result<()> {
    let program = std::env::current_exe()?;
    if is_from_cargo(&program) { make(&place(name)?, &program) } else { Ok(()) }
}

/// Takes away what [`add`] made.
pub fn remove(name: &str) -> Result<()> {
    let link = place(name)?;
    if !is_from_cargo(&std::env::current_exe()?) || !link.exists() {
        return Ok(());
    }
    std::fs::remove_file(link).context("can't remove the line in the start menu")
}

fn is_from_cargo(program: &Path) -> bool {
    program.parent().is_some_and(|folder| folder.ends_with(r".cargo\bin"))
}

fn place(name: &str) -> Result<PathBuf> {
    let folder = PathBuf::from(std::env::var_os("APPDATA").context("Windows doesn't say where APPDATA is")?);
    Ok(folder.join(r"Microsoft\Windows\Start Menu\Programs").join(format!("{name}.lnk")))
}

fn make(link: &Path, program: &Path) -> Result<()> {
    let (link, program) = (HSTRING::from(link), HSTRING::from(program));
    // The window has its own way of talking to Windows, so this gets a thread of its own.
    let made = std::thread::spawn(move || {
        // SAFETY: every text lives until its call is done. What we get from Windows is gone before we sign off.
        unsafe {
            CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
            let made = (|| {
                let shell: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
                shell.SetPath(&program)?;
                shell.cast::<IPersistFile>()?.Save(&link, true)
            })();
            CoUninitialize();
            made
        }
    });
    made.join().expect("it can't panic").context("can't make a line in the start menu")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_makes_a_link_that_works() {
        // Not in the real start menu.
        let link = std::env::temp_dir().join(format!("clankemon-link-{}.lnk", std::process::id()));
        make(&link, &std::env::current_exe().unwrap()).unwrap();
        let bytes = std::fs::read(&link).unwrap();
        std::fs::remove_file(link).unwrap();
        // Every link starts like this.
        assert_eq!(bytes[..4], [0x4c, 0, 0, 0]);
    }

    #[test]
    fn only_cargo_needs_it() {
        assert!(is_from_cargo(Path::new(r"C:\Users\me\.cargo\bin\clankemon.exe")));
        assert!(!is_from_cargo(Path::new(r"C:\Users\me\AppData\Local\Programs\Clankemon\clankemon.exe")));
        assert!(!is_from_cargo(Path::new(r"C:\code\target\release\clankemon.exe")));
    }
}
