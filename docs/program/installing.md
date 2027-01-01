# Installing, updating, removing

**You build Clankemon yourself, with a few commands. If you don't want to, you download it from GitHub.** Both are free, and the code is open. This page is about Windows. On [a Mac](mac.md#building-it) and on [Linux](linux.md#getting-it), it's one script or a download.

## Build it yourself

**Type these into PowerShell, not into WSL.** It takes about 8 minutes on a computer with 8 cores that was busy with other things too, plus the downloads.

1. **Get Rust and Microsoft's build tools.** You only do this once, and you skip what you have. The second command asks for an administrator:

   ```powershell
   winget install --source winget Rustlang.Rustup
   winget install --source winget Microsoft.VisualStudio.2022.BuildTools --override "--wait --passive --add Microsoft.VisualStudio.Component.VC.Tools.x86.x64 --add Microsoft.VisualStudio.Component.Windows11SDK.22621"
   ```

2. **Open a new PowerShell, and build it:**

   ```powershell
   cargo install --locked --git https://github.com/scottroemeschke/clankemon clankemon clankemon-hook
   ```

3. **Start it,** and choose your first clankemon:

   ```powershell
   clankemon
   ```

| What it needs | How much |
|---|---|
| **Rust** 1.100 or newer. If yours is older, run `rustup update` | 0.6 GB |
| **From the build tools,** only the C++ compiler and the Windows SDK | About 3 GB |
| **Room while it builds.** Cargo deletes it afterwards | About 2 GB |

- **Windows doesn't warn you,** because the program wasn't downloaded.
- **Both programs land in `%USERPROFILE%\.cargo\bin`,** next to each other. `clankemon-hook` is the one that your agent runs, and Clankemon looks for it there. So always name both.
- **It puts itself into the start menu** the first time you start it. Before that, type `clankemon`.

## Download it

**[Each version on GitHub](https://github.com/scottroemeschke/clankemon/releases) has one file for Windows,** `Clankemon-Setup-….exe`, with about 35 MB. It installs in a few seconds, without an administrator, and adds a line to the start menu.

**Windows warns you that it doesn't know the program, because we don't pay for a signature:** click *More info*, then *Run anyway*.

**To check your download,** compare this with the SHA-256 that GitHub shows next to the file. If they're the same, you have exactly the file from that page:

```powershell
Get-FileHash .\Clankemon-Setup-*.exe
```

**To check that GitHub built it from this code,** if you have [GitHub's command](https://cli.github.com): `gh attestation verify <file> --repo scottroemeschke/clankemon`

**If *Smart App Control* is on, Windows blocks the file completely.** [Microsoft allows no exceptions](https://support.microsoft.com/en-us/windows/smart-app-control-frequently-asked-questions-285ea03d-fa88-4d56-882e-6698afdb7003), so you'd have to turn that off. It could block a program that you built yourself too. We haven't tried that.

## What works

| What | If you built it | If you downloaded it | Status |
|---|---|---|---|
| **Installing** | The commands above | Run the file | The installer works. Nobody has built it from GitHub yet |
| **Starting with Windows** | A switch in the settings and the menu. It's off at first | The same | Works |
| **[Updating](#updating)** | Quit Clankemon, then run the `cargo install` line again | Run the new file. It ends the old one | Works with the installer. Your clankemon stay |
| **[Hearing about an update](#how-you-hear-about-it)** | A quiet line on *Home* | The same | Built. We tried it on Windows with a server on this computer |
| **Seeing which version you have** | `cargo install --list` | In the settings of Windows | Works. It's also in the program, under *Settings*, *Program* |
| **Removing it** | [Two commands](#removing-it) | Like any program | Works with the installer |
| **[Mac](mac.md#building-it)** | One script | [A `.zip`](mac.md#downloading-it), for Apple's chips | Built. It starts on a Mac at GitHub, but nobody has used it yet |
| **[Linux](linux.md#getting-it)** | One script | [A `.tar.gz`](linux.md#downloading-it), for x86-64 | Built. Seen in WSL, and the demo on one real desktop |
| **A website** | [clankemon.dev](https://clankemon.dev) | The same | Works |

## Updating

**Your clankemon and your settings stay.**

### If you downloaded it

**Get the new file from the page of the release, and run it.** It ends the old one, and starts the new one.

### If you built it

**Quit Clankemon first,** because Windows can't replace a program that runs. Then run the same line as at the beginning:

```powershell
cargo install --locked --git https://github.com/scottroemeschke/clankemon clankemon clankemon-hook
```

[On a Mac](mac.md#updating-it) and [on Linux](linux.md#updating-it), it's the script again.

### How you hear about it

![Home with two quiet lines at the top: Stable: Clankemon 1.1.0 is available, and Beta: Clankemon 1.2.0-beta.1 is available. Next to each are What's new, How to update, and a cross](../images/program-update.png)

**If there's a newer version, *Home* has one line about it.** Nothing pops up, and nothing is downloaded.

- **You hear of every newer version,** finished or not. One that isn't finished says so, such as *Beta*. If there's a finished one and a newer beta, there are two lines.
- ***What's new*** opens the page of that version at GitHub. ***How to update*** opens the part of these instructions for the way you installed it.
- **The cross hides the line** until the version after that. Each line has its own.
- **It asks GitHub once a day,** while it runs. [What GitHub sees](privacy.md#looking-for-updates)
- **You can turn that off** in the settings, under *Program*. `DO_NOT_TRACK` turns it off too.

## Removing it

**If you downloaded it,** remove it in the settings of Windows. It disconnects all agents first, also those in WSL. Then it asks if your clankemon should go too.

**If you built it,** quit it, then run both lines. The first one disconnects your agents. Without it, they'd keep calling a program that's gone:

```powershell
Start-Process -Wait clankemon --leave
cargo uninstall clankemon clankemon-hook
```

- **Your clankemon stay in `~/.clankemon`,** unless you delete them. Your keys are in there too.
- **If the installer's version can't disconnect an agent,** it tells you. The command above says nothing.
