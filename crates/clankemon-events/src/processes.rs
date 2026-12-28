//! Which programs started us. One of them owns the window that the agent runs in.

use std::collections::HashMap;

/// All programs that run now, each with the one that started it. `None` if we can't know.
#[cfg(not(any(windows, target_os = "macos", target_os = "linux")))]
pub fn running() -> Option<HashMap<u32, u32>> {
    None
}

/// Linux has a folder for each one in `/proc`, named by its number.
#[cfg(target_os = "linux")]
pub fn running() -> Option<HashMap<u32, u32>> {
    let one = |folder: std::fs::DirEntry| {
        let id: u32 = folder.file_name().to_str()?.parse().ok()?;
        // One that ends right now has no file anymore.
        Some((id, parent(&std::fs::read_to_string(folder.path().join("stat")).ok()?)?))
    };
    let all: HashMap<_, _> = std::fs::read_dir("/proc").ok()?.flatten().filter_map(one).collect();
    // At least we are running.
    Some(all).filter(|p| !p.is_empty())
}

/// From a line such as `42 (my program) S 7 ...`. The name can have spaces and brackets of its own, so we count from
/// the last bracket.
#[cfg(target_os = "linux")]
fn parent(stat: &str) -> Option<u32> {
    stat.rsplit_once(')')?.1.split_whitespace().nth(1)?.parse().ok()
}

#[cfg(target_os = "macos")]
pub fn running() -> Option<HashMap<u32, u32>> {
    // More start in the meantime, so there's some room.
    let size = |count: usize| i32::try_from(count * size_of::<libc::pid_t>()).ok();
    // SAFETY: without a place to write, it only says how many there are.
    let count = usize::try_from(unsafe { libc::proc_listallpids(std::ptr::null_mut(), 0) }).ok()? + 64;
    let mut all: Vec<libc::pid_t> = vec![0; count];
    // SAFETY: it writes at most that many bytes.
    let count = unsafe { libc::proc_listallpids(all.as_mut_ptr().cast(), size(count)?) };
    all.truncate(usize::try_from(count).ok()?);
    let parent = |id: &libc::pid_t| {
        const SIZE: i32 = size_of::<libc::proc_bsdshortinfo>() as i32;
        // The long form is only for your own programs, and the one that signs you in to a terminal isn't.
        // SAFETY: zeros are fine for this plain struct, and it writes at most `SIZE` bytes.
        let (written, info) = unsafe {
            let mut info: libc::proc_bsdshortinfo = std::mem::zeroed();
            let into = (&raw mut info).cast();
            (libc::proc_pidinfo(*id, libc::PROC_PIDT_SHORTBSDINFO, 0, into, SIZE), info)
        };
        (written == SIZE).then_some((info.pbsi_pid, info.pbsi_ppid))
    };
    // At least we are running.
    Some(all.iter().filter_map(parent).collect()).filter(|p: &HashMap<_, _>| !p.is_empty())
}

#[cfg(windows)]
pub fn running() -> Option<HashMap<u32, u32>> {
    use windows::Win32::{
        Foundation::CloseHandle,
        System::Diagnostics::ToolHelp::{
            CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS,
        },
    };

    let mut parents = HashMap::new();
    // SAFETY: the entry has its size set, and the snapshot is closed once.
    unsafe {
        let snapshot = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0).ok()?;
        let mut entry = PROCESSENTRY32W { dwSize: size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        let mut more = Process32FirstW(snapshot, &mut entry).is_ok();
        while more {
            parents.insert(entry.th32ProcessID, entry.th32ParentProcessID);
            more = Process32NextW(snapshot, &mut entry).is_ok();
        }
        _ = CloseHandle(snapshot);
    }
    // At least we are running.
    Some(parents).filter(|p| !p.is_empty())
}

pub fn above_us() -> Vec<u32> {
    let parents = running().unwrap_or_default();
    let mut above = Vec::new();
    let mut id = std::process::id();
    // Windows uses numbers again, so a circle is possible. And on a Mac, 1 is the system itself.
    while let Some(parent) = parents.get(&id).copied().filter(|p| *p > 1 && !above.contains(p)) {
        above.push(parent);
        id = parent;
    }
    above
}

#[cfg(all(test, any(windows, target_os = "macos", target_os = "linux")))]
mod tests {
    use super::*;

    #[cfg(target_os = "linux")]
    #[test]
    fn a_name_with_brackets_doesnt_hide_who_started_it() {
        assert_eq!(parent("42 (tmux: server) S 1 42 42 0 -1"), Some(1));
        assert_eq!(parent("43 (a) b) (c) R 42 43 42"), Some(42));
        assert_eq!(parent("gone"), None);
    }

    #[test]
    fn it_sees_when_a_program_ends() {
        let (name, args) = if cfg!(windows) {
            ("ping", ["-n", "30", "127.0.0.1"].as_slice())
        } else {
            ("sleep", ["30"].as_slice())
        };
        let mut other = std::process::Command::new(name).args(args).spawn().unwrap();
        let before = running().unwrap();
        assert!(before.contains_key(&std::process::id()));
        assert_eq!(before.get(&other.id()), Some(&std::process::id()));
        other.kill().unwrap();
        other.wait().unwrap();
        let id = other.id();
        drop(other);
        assert!(!running().unwrap().contains_key(&id));
    }
}
