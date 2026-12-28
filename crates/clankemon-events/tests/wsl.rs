//! Connects the harnesses in a real Linux inside of Windows. Everywhere else, there's nothing to test.
//! `cargo test -p clankemon-events --test wsl`

#![cfg(windows)]

use std::{path::Path, process::Command};

use clankemon_events::{
    CLANKEMON,
    plugins::{self, beside_prompt},
    wsl,
};

fn sh(script: &str) -> String {
    let answer = Command::new("wsl.exe").args(["--exec", "sh", "-c", script]).output().unwrap();
    assert!(answer.status.success(), "{script}: {}", String::from_utf8_lossy(&answer.stderr));
    String::from_utf8(answer.stdout).unwrap().trim_end().into()
}

#[test]
fn connects_in_linux_and_leaves_everything_as_it_was() {
    let Some(home) = Command::new("wsl.exe").args(["--exec", "mktemp", "-d"]).output().ok() else { return };
    if !home.status.success() {
        return;
    }
    let home = String::from_utf8(home.stdout).unwrap().trim().to_string();
    // SAFETY: it's the only test in this program, and nothing else runs yet.
    unsafe { std::env::set_var("CLANKEMON_LINUX_HOME", &home) };
    clankemon_events::we_are(CLANKEMON);
    // The settings are a link, and only you may read them.
    sh(&format!(
        r#"cd {home}; mkdir -p .claude .config/opencode .gemini/config dotfiles; umask 077
        printf '{{"lint":{{ }}}}' > .gemini/config/hooks.json
        printf '{{\n  "zebra": "ü"\n}}\n' > dotfiles/settings.json; ln -s ../dotfiles/settings.json .claude/settings.json"#
    ));
    let before = sh(&format!("cat {home}/dotfiles/settings.json"));

    let all = wsl::running(Path::new(r"C:\Program Files\Clankemon\clankemon-hook.exe"));
    let linux = all.first().expect("it runs, because it just answered");
    let [claude, codex, opencode] = ["claude-code", "codex", "opencode"].map(|id| plugins::find(id).unwrap());
    assert!(
        claude.is_installed_in(linux) && opencode.is_installed_in(linux) && !codex.is_installed_in(linux)
    );
    for harness in plugins::all() {
        assert!(!harness.is_connected_in(linux));
        harness.connect_in(linux).unwrap();
        assert!(harness.is_connected_in(linux), "{}", harness.name);
    }
    let settings = sh(&format!("cat {home}/dotfiles/settings.json"));
    assert!(settings.contains("/mnt/c/Program Files/Clankemon/clankemon-hook.exe"), "{settings}");
    assert_eq!(sh(&format!("stat -c %a {home}/dotfiles/settings.json")), "600");
    assert_eq!(sh(&format!("test -L {home}/.claude/settings.json && echo link")), "link");
    assert_eq!(sh(&format!("cat {home}/.claude/settings.json.before-clankemon")), before);
    let codex_line = sh(&format!("grep -m1 -o \"'/mnt.*codex\" {home}/.codex/hooks.json"));
    assert_eq!(codex_line, "'/mnt/c/Program Files/Clankemon/clankemon-hook.exe' hook codex");
    let line = sh(&format!("grep -m1 -o \"'/mnt.*antigravity\" {home}/.gemini/config/hooks.json"));
    assert_eq!(line, "'/mnt/c/Program Files/Clankemon/clankemon-hook.exe' hook antigravity");
    let copilots = sh(&format!("cat {home}/.copilot/hooks/clankemon.json"));
    assert!(copilots.contains("\"/mnt/c/Program Files/Clankemon/clankemon-hook.exe\""), "{copilots}");

    for harness in plugins::all() {
        harness.disconnect_in(linux).unwrap();
        assert!(!harness.is_connected_in(linux), "{}", harness.name);
    }
    assert_eq!(sh(&format!("cat {home}/dotfiles/settings.json")), before);
    assert_eq!(sh(&format!("ls {home}/.config/opencode/plugins")), "");
    assert_eq!(sh(&format!("cat {home}/.gemini/config/hooks.json")), r#"{"lint":{ }}"#);
    assert_eq!(sh(&format!("find {home}/.copilot {home}/.pi {home}/.qwen {home}/.codex -type f")), "");
    println!("{:?}", claude.too_old_in(linux));

    // Your clankemon beside its prompt has a folder of its own there, next to yours.
    sh(&format!("mkdir -p {home}/.claude/skills/yours"));
    assert!(!beside_prompt::is_on(Some(linux)));
    if beside_prompt::turn_on(Some(linux)).unwrap().is_none() {
        assert!(beside_prompt::is_on(Some(linux)));
        sh(&format!("test -s {home}/.claude/skills/clankemon/hooks/clankemon.tsx"));
        beside_prompt::update(Some(linux)).unwrap();
    }
    beside_prompt::turn_off(Some(linux)).unwrap();
    assert_eq!(sh(&format!("ls {home}/.claude/skills")), "yours");
    sh(&format!("rm -r {home}"));
}
