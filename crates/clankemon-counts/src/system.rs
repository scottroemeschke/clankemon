//! Which system it is, in one word.

use std::sync::LazyLock;

const DESKTOPS: [&str; 8] = ["gnome", "kde", "xfce", "cinnamon", "mate", "cosmic", "sway", "hyprland"];

/// `windows-11`, `macos-26` or `linux-gnome`. Nothing more exact, and `other` for whatever we don't know.
pub fn name() -> String {
    static NAME: LazyLock<String> =
        LazyLock::new(|| Some(find()).filter(|n| is_known(n)).unwrap_or("other".into()));
    NAME.clone()
}

pub fn is_known(name: &str) -> bool {
    if ["windows-10", "windows-11", "linux-other", "other"].contains(&name) {
        return true;
    }
    if let Some(version) = name.strip_prefix("macos-") {
        return version.len() == 2
            && version.chars().all(|c| c.is_ascii_digit())
            && !version.starts_with('0');
    }
    name.strip_prefix("linux-").is_some_and(|desktop| DESKTOPS.contains(&desktop))
}

/// Windows 11 still calls itself Windows 10, and only its build says the truth.
#[cfg(windows)]
fn find() -> String {
    let is_11 = windows_version::OsVersion::current().build >= 22_000;
    if is_11 { "windows-11" } else { "windows-10" }.into()
}

#[cfg(target_os = "macos")]
fn find() -> String {
    let answer = std::process::Command::new("/usr/bin/sw_vers").arg("-productVersion").output();
    let version =
        answer.map(|answer| String::from_utf8_lossy(&answer.stdout).into_owned()).unwrap_or_default();
    format!("macos-{}", version.trim().split('.').next().unwrap_or_default())
}

#[cfg(not(any(windows, target_os = "macos")))]
fn find() -> String {
    of_desktop(&std::env::var("XDG_CURRENT_DESKTOP").unwrap_or_default())
}

/// It can have several names, such as `ubuntu:GNOME`. Anybody can write anything there, so only those we know count.
#[cfg(not(any(windows, target_os = "macos")))]
fn of_desktop(names: &str) -> String {
    let names = names.to_lowercase();
    let known =
        names.split(':').map(|name| name.trim_start_matches("x-")).find(|name| DESKTOPS.contains(name));
    format!("linux-{}", known.unwrap_or("other"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_has_a_name() {
        assert!(is_known(&name()) && is_known("macos-26"));
        for name in ["windows-of-ada", "macos-1", "linux-ada", "linux-"] {
            assert!(!is_known(name), "{name}");
        }
    }

    #[cfg(not(any(windows, target_os = "macos")))]
    #[test]
    fn only_desktops_that_we_know_have_a_name() {
        assert_eq!(of_desktop("ubuntu:GNOME"), "linux-gnome");
        assert_eq!(of_desktop("X-Cinnamon"), "linux-cinnamon");
        assert_eq!(of_desktop("ada's own"), "linux-other");
        assert_eq!(of_desktop(""), "linux-other");
    }
}
