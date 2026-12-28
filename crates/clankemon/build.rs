//! Puts our icon and name into the program for Windows. GPUI also takes its windows' icon from there. And it looks
//! for the music, which somebody makes with another program: without a file, there's just none.

use std::{env, fs, path::Path, process::Command};

fn main() {
    // For the log. Whoever builds without Git can say the commit in this variable.
    println!("cargo::rerun-if-env-changed=CLANKEMON_COMMIT");
    let git = |args: &[&str]| {
        let answer = Command::new("git").args(args).output().ok().filter(|answer| answer.status.success())?;
        Some(String::from_utf8(answer.stdout).ok()?.trim().to_string()).filter(|text| !text.is_empty())
    };
    if let Some(file) = git(&["rev-parse", "--git-path", "logs/HEAD"]).filter(|file| Path::new(file).exists())
    {
        println!("cargo::rerun-if-changed={file}");
    }
    let commit = env::var("CLANKEMON_COMMIT").ok().filter(|commit| !commit.is_empty());
    let commit = commit.or_else(|| git(&["describe", "--always", "--dirty", "--exclude=*"]));
    println!("cargo::rustc-env=CLANKEMON_COMMIT={}", commit.unwrap_or("unknown commit".into()));

    println!("cargo::rerun-if-changed=music");
    let folder = Path::new(&env::var("CARGO_MANIFEST_DIR").unwrap()).join("music");
    let files = ["mp3", "wav", "ogg"].map(|kind| (kind, folder.join(format!("breeding.{kind}"))));
    let music = match files.iter().find(|(_, file)| file.exists()) {
        Some((kind, file)) => format!("Some(({kind:?}, include_bytes!({file:?})))"),
        None => "None".into(),
    };
    fs::write(Path::new(&env::var("OUT_DIR").unwrap()).join("breeding.rs"), music).unwrap();

    println!("cargo::rerun-if-changed=icon/icon.ico");
    #[cfg(windows)]
    winresource::WindowsResource::new()
        .set_icon("icon/icon.ico")
        .set("ProductName", "Clankemon")
        .set("FileDescription", "Clankemon")
        .compile()
        .expect("the Windows SDK has a tool for this");
}
