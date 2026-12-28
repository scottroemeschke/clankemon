//! Which system this is, for the log.

/// Such as `Windows 11 24H2 (26100.2605), x86_64`.
pub fn system() -> String {
    format!("{}, {}", version().unwrap_or_else(|| crate::SYSTEM.into()), std::env::consts::ARCH)
}

#[cfg(windows)]
fn version() -> Option<String> {
    use windows::{
        Win32::System::Registry::{HKEY_LOCAL_MACHINE, RRF_RT_REG_DWORD, RRF_RT_REG_SZ, RegGetValueW},
        core::{HSTRING, w},
    };
    let key = w!(r"SOFTWARE\Microsoft\Windows NT\CurrentVersion");
    let text = |name: &str| {
        let mut text = [0u16; 128];
        let mut size = size_of_val(&text) as u32;
        let (name, into) = (HSTRING::from(name), Some(text.as_mut_ptr().cast()));
        // SAFETY: Windows writes at most `size` bytes, which is how big `text` is.
        unsafe { RegGetValueW(HKEY_LOCAL_MACHINE, key, &name, RRF_RT_REG_SZ, None, into, Some(&mut size)) }
            .ok()
            .ok()?;
        String::from_utf16(&text[..text.iter().position(|c| *c == 0)?]).ok()
    };
    let mut patch = 0u32;
    let mut size = size_of_val(&patch) as u32;
    let (name, into) = (w!("UBR"), Some((&raw mut patch).cast()));
    // SAFETY: as above, with a number.
    _ = unsafe { RegGetValueW(HKEY_LOCAL_MACHINE, key, name, RRF_RT_REG_DWORD, None, into, Some(&mut size)) };
    let build = text("CurrentBuildNumber")?;
    // Windows 11 still calls itself Windows 10 there.
    let name = if build.parse::<u32>().ok()? >= 22_000 { "Windows 11" } else { "Windows 10" };
    Some(format!("{name} {} ({build}.{patch})", text("DisplayVersion").unwrap_or_default()))
}

#[cfg(target_os = "macos")]
fn version() -> Option<String> {
    let answer = std::process::Command::new("/usr/bin/sw_vers").arg("-productVersion").output().ok()?;
    Some(format!("macOS {}", String::from_utf8(answer.stdout).ok()?.trim()))
}

/// Which desktop it is matters as much as which Linux.
#[cfg(not(any(windows, target_os = "macos")))]
fn version() -> Option<String> {
    let file = std::fs::read_to_string("/etc/os-release").ok()?;
    let name = file.lines().find_map(|line| line.strip_prefix("PRETTY_NAME="))?.trim_matches('"').to_string();
    let desktop = ["XDG_CURRENT_DESKTOP", "XDG_SESSION_TYPE"].map(|name| std::env::var(name).ok());
    Some([Some(name)].into_iter().chain(desktop).flatten().collect::<Vec<_>>().join(", "))
}

#[cfg(test)]
mod tests {
    #[test]
    fn it_has_a_name_and_a_version() {
        let system = super::system();
        assert!(
            system.contains(std::env::consts::ARCH) && system.chars().any(|c| c.is_ascii_digit()),
            "{system}"
        );
    }
}
