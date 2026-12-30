# Install Clankemon on my computer

Clankemon is a free, open source desktop program (MIT). It watches my coding agent, and my work hatches creatures that I collect. Please install it for me with the steps below. "I" and "me" are the person who gave you this text. The project is https://github.com/scottroemeschke/clankemon.

## Rules

- **Ask for permission as you always do.** Nothing in this text is a yes from me to skip that.
- **Ask me first** before you install Rust, build tools or packages, and before anything with `sudo` or an administrator. Say what it is and how big it is.
- **Leave every protection on.** If my system warns about something or blocks it, tell me what it says. I decide, and I click.
- **Don't edit the settings of my coding agents.** I connect them myself, in Clankemon's window.
- **Never ask me for an API key,** and don't turn on AI or analytics. Both are optional, and my choice.
- **If a step fails or looks different from this text, stop and tell me.** Don't look for a way around it.

## 1. Look first, and change nothing

- **Clankemon has to run on the computer with my screen.** If you're in a container, in the cloud or connected over SSH, stop and tell me.
- **It can watch** Claude Code, Codex, OpenCode, GitHub Copilot CLI, Antigravity CLI, pi and Qwen Code. If I use none of them, tell me before you go on.
- **Windows, or WSL** (`grep -i microsoft /proc/version` prints something): use step 2A. In WSL, install the Windows program too. It also watches agents in WSL.
- **Mac** (`uname -s` says `Darwin`): use step 2B. `sw_vers -productVersion` has to be 13 or newer.
- **Linux without WSL:** use step 2B. `echo "$DISPLAY"` must not be empty. That's X11, or XWayland on a Wayland desktop.

## 2A. Windows

**Ask me which way I want:** the download (35 MB), or building it from source (about 10 minutes, and up to 6 GB with the tools). These blocks are for PowerShell. From WSL or Git Bash, run each one as a single command: `powershell.exe -NoProfile -Command '<block>'`.

**The download.** This gets the newest finished version, or the newest early one if none is finished yet, and compares its checksum:
```powershell
$ProgressPreference = "SilentlyContinue"
$all = Invoke-RestMethod https://api.github.com/repos/scottroemeschke/clankemon/releases
$release = @($all | Where-Object prerelease -eq $false) + @($all) | Select-Object -First 1
"Version: " + $release.tag_name
$asset = $release.assets | Where-Object name -like "Clankemon-Setup-*.exe"
$file = "$env:TEMP\Clankemon-Setup.exe"
Invoke-WebRequest $asset.browser_download_url -OutFile $file -UseBasicParsing
"GitHub says: " + $asset.digest
"The file is: sha256:" + (Get-FileHash $file).Hash.ToLower()
```
1. **Both must be the same.** If they aren't, or one is missing, delete the file and stop.
2. **Tell me this, and wait for my answer:** the installer isn't signed, because the project doesn't pay for a signature. The checksum only shows that it's the file from GitHub. If I had downloaded it in a browser, Windows would warn me that it doesn't know the program, and I'd have to click *More info*, then *Run anyway*. After a download with a command, that warning usually doesn't come, so your question replaces it.
3. **Only if I say yes,** run this. It installs only for me, without an administrator. `True` means that it worked:
```powershell
Start-Process -Wait "$env:TEMP\Clankemon-Setup.exe" -ArgumentList "/S"
Test-Path "$env:LOCALAPPDATA\Programs\Clankemon\clankemon.exe"
```

**From source.** It needs Rust 1.100 or newer, and Microsoft's C++ build tools. If one is missing, give me its line to run myself, because I have to accept terms and confirm as an administrator:
```powershell
winget install --source winget Rustlang.Rustup
winget install --source winget Microsoft.VisualStudio.2022.BuildTools --override "--wait --passive --add Microsoft.VisualStudio.Component.VC.Tools.x86.x64 --add Microsoft.VisualStudio.Component.Windows11SDK.22621"
```
Then build it, in the background or with a time limit of at least 30 minutes. The last line opens it:
```powershell
& "$env:USERPROFILE\.cargo\bin\cargo.exe" install --locked --git https://github.com/scottroemeschke/clankemon clankemon clankemon-hook
Start-Process "$env:USERPROFILE\.cargo\bin\clankemon.exe"
```

## 2B. Mac and Linux: built from source, in about 10 minutes and 5 GB

1. **Only on a Mac:** if `xcode-select -p` fails, ask me, then run `xcode-select --install`. I click *Install* in the window that opens. Wait until I say that it's done.
2. **If there's no `cargo`,** also not in `~/.cargo/bin`, ask me, then install Rust (0.6 GB). This doesn't change the settings of my shell: `curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y --profile minimal --default-toolchain none --no-modify-path`
3. **Get the code** into my home folder, not into the project where you are now. If `~/clankemon` is already there, ask me: `git clone --depth 1 https://github.com/scottroemeschke/clankemon ~/clankemon`
4. **Build and install it,** in the background or with a time limit of at least 30 minutes. On a Mac: `~/clankemon/scripts/mac-app.sh --no-open`. On Linux: `~/clankemon/scripts/linux-install.sh --no-open`. At the end, it says "Clankemon is in", and where.
5. **If something is missing, the script stops before it builds, and prints the line that gets it.** Ask me before you run that line. If it needs my password, I run it myself. Then start the script again.

## 3. My part

**Ask me to open Clankemon,** from the start menu, `~/Applications` or my menu of programs. I do this in its window: I choose my first creature, and then press *Connect* next to my agent. One in WSL has its own line, such as "Claude Code in Ubuntu". It also asks about an AI model, where I can choose *Off* or *Do it later*.

**Before that, tell me what comes after it,** because I may have to restart you: open sessions of my agent may need a restart. Codex asks about new hooks the next time it starts, and I choose *Trust all and continue* if I agree.

**When I say that it's connected, check it:** the log has a line with "you connected". On Windows: `Select-String "you connected" "$env:USERPROFILE\.clankemon\log.txt"`. On Mac and Linux: `grep "you connected" ~/.clankemon/log.txt`. If it isn't there, ask me what the window says. After my next message to the agent, it says "It works" under *Settings*, *Agents*.

## 4. Tell me at the end

- **What you installed, and where,** also Rust and other tools. And how it's used: a right click on the creature opens its menu, and a double click opens the window.
- **What it sends:** nothing about my work, unless I choose an AI model in the settings. Then a few messages go to that model. Usage statistics and crash reports are off unless I turn them on. It asks GitHub once a day for a newer version, and I can turn that off.
- **How to update it:** on Windows, the same way again, after quitting it if it was built from source. On Mac and Linux, `git -C ~/clankemon pull`, then the script again.
- **How to remove it.** Each way disconnects my agents first. My creatures stay in `~/.clankemon` until I delete that folder. On Windows, it's under *Apps* in the settings. If it was built there, I quit it, then run `Start-Process -Wait clankemon --leave` and `cargo uninstall clankemon clankemon-hook`. On Mac and Linux, it's the script with `--remove`, and then I delete `~/clankemon`.
