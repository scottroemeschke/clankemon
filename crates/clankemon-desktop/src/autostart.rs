//! "Start with Windows": one value in your own part of the registry, where Windows looks when you sign in.
//! Task Manager shows it too, and can turn it off.

use anyhow::{Context as _, Result};
use windows::{
    Win32::{Foundation::ERROR_FILE_NOT_FOUND, System::Registry::*},
    core::{HSTRING, PCWSTR, w},
};

const KEY: PCWSTR = w!(r"Software\Microsoft\Windows\CurrentVersion\Run");

pub fn is_on(name: &str) -> bool {
    // Before the program could tell who started it, there was only its path.
    let ours =
        |now: String| program().is_ok_and(|program| now == program || Ok(now) == command().map_err(|_| ()));
    read(name).is_some_and(ours)
}

/// Whether there's one with this name, for whatever program. For `moved.rs`.
pub fn is_there(name: &str) -> bool {
    read(name).is_some()
}

pub fn turn(name: &str, on: bool) -> Result<()> {
    set(name, if on { Some(command()?) } else { None })
}

/// One that starts this program, from before there was [`crate::AT_LOGIN`], gets it. Any other stays as it is.
pub fn renew(name: &str) -> Result<()> {
    if read(name) == Some(program()?) { turn(name, true) } else { Ok(()) }
}

/// In quotes, because the path can have spaces.
fn program() -> Result<String> {
    Ok(format!("\"{}\"", std::env::current_exe()?.display()))
}

fn command() -> Result<String> {
    Ok(format!("{} {}", program()?, crate::AT_LOGIN))
}

fn read(name: &str) -> Option<String> {
    let mut text = [0u16; 1024];
    let mut size = size_of_val(&text) as u32;
    let (name, into) = (HSTRING::from(name), Some(text.as_mut_ptr().cast()));
    // SAFETY: Windows writes at most `size` bytes, which is how big `text` is.
    let result =
        unsafe { RegGetValueW(HKEY_CURRENT_USER, KEY, &name, RRF_RT_REG_SZ, None, into, Some(&mut size)) };
    result.ok().ok()?;
    let length = text.iter().position(|c| *c == 0)?;
    String::from_utf16(&text[..length]).ok()
}

/// Without a command, it takes the value out.
fn set(name: &str, command: Option<String>) -> Result<()> {
    let name = HSTRING::from(name);
    let result = match command {
        Some(command) => {
            let text: Vec<u16> = command.encode_utf16().chain([0]).collect();
            let size = size_of_val(text.as_slice()) as u32;
            // SAFETY: `text` lives until the call is done, and `size` is how big it is.
            unsafe {
                RegSetKeyValueW(HKEY_CURRENT_USER, KEY, &name, REG_SZ.0, Some(text.as_ptr().cast()), size)
            }
        }
        // SAFETY: only names, which live until the call is done.
        None => match unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, KEY, &name) } {
            ERROR_FILE_NOT_FOUND => return Ok(()),
            result => result,
        },
    };
    result.ok().context("Windows didn't allow it")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_can_be_turned_on_and_off() {
        // Another name, so that it never touches the real one.
        let name = "Clankemon test";
        set(name, Some("\"C:\\a b\\x.exe\"".into())).unwrap();
        assert_eq!(read(name).as_deref(), Some("\"C:\\a b\\x.exe\""));
        set(name, None).unwrap();
        assert_eq!(read(name), None);
        set(name, None).unwrap();
    }

    #[test]
    fn only_an_old_one_of_ours_is_renewed() {
        let name = "Clankemon test of an old one";
        let renewed = |before: Option<String>| {
            set(name, before).unwrap();
            renew(name).unwrap();
            read(name)
        };
        let ours = Some(command().unwrap());
        assert_eq!(renewed(Some(program().unwrap())), ours);
        assert_eq!(renewed(ours.clone()), ours);
        let other = Some("\"C:\\a b\\x.exe\"".to_string());
        assert_eq!(renewed(other.clone()), other);
        assert_eq!(renewed(None), None, "you turned it off");
        set(name, None).unwrap();
    }
}
