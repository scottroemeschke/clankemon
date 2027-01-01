# On Linux

**Clankemon can run on Linux: most of it is the same program, and the rest is one part that talks to the desktop.** This page says what works on which desktop, what can't work, and what only a real Linux desktop can show.

**Every Linux desktop is different, so we chose one way that works on nearly all of them: the creature is an X11 window.** On a desktop with Wayland, it goes through XWayland, which GNOME, KDE Plasma, Sway and Hyprland all start by themselves. Why not Wayland itself: [see below](#why-x11).

**It builds, installs, starts, updates and removes itself on Ubuntu 24.04 at GitHub,** and all tests pass there. That computer has X11 without a desktop and without a graphics card. With the window open, it took 251 MB of memory.

![The window with Home, and an egg on the desktop behind it](../images/linux-home.png)

**On a real Linux desktop, only the demo was started:** on NixOS 25.11 with Hyprland 0.52. The creature stood above the other windows, but in [a blurred box](#good-to-know) until Hyprland got a rule for it. Nobody has gone through [the whole list](#what-only-a-real-linux-desktop-can-show). We develop in WSL, which shows Linux windows on Windows. That's not GNOME and not KDE. [What we saw there](#what-we-saw-ourselves) is in a table of its own. Everything else is only *Built*: it's written, it compiles, and its tests pass.

## What works where

*Yes* means that it's built for it, not that somebody saw it there.

| | GNOME 46 to 50 | KDE Plasma 6 | Sway, Hyprland | A desktop with X11: Xfce, Cinnamon, MATE, i3 |
|---|---|---|---|---|
| **How it gets on your screen** | XWayland | XWayland | XWayland, if it's on. It is unless you turned it off | X11 |
| **See-through, without a frame** | Yes | Yes | Yes. If Hyprland blurs, it may need [a rule](#good-to-know) | Yes. i3 and other bare ones need a compositor such as picom, or it stands in a black box |
| **Above all windows** | Yes | Yes | Yes | Yes |
| **Clicks only on the creature** | Yes | Yes | Yes | Yes |
| **Dragging, and it remembers where** | Yes | Yes | Yes | Yes |
| **On every workspace** | Yes | Yes | Yes | Yes |
| **Several screens** | Yes | Yes | Yes | Yes |
| **A sharp picture when your screen is scaled** | With 100% and 200%. In between, GNOME [makes X11 programs blurry or small](#what-linux-cant-do) | Yes, with *Apply scaling themselves*, which is the default | Blurry above 100%, unless your X11 programs scale themselves (Hyprland: `xwayland { force_zero_scaling = true }`) | Yes, from `Xft.dpi` |
| **Hides while something is in full screen** | Only if that's an X11 program. Otherwise use *Hide* | The same | The same | Yes |
| **Its eyes follow your mouse** | Only while the mouse is over it or another X11 program | The same | The same | Yes |
| **The icon in the tray** | Only with the extension *AppIndicator*. Ubuntu has it, Fedora and Debian don't | Yes | If your bar has a tray, such as Waybar | If your panel has one that speaks StatusNotifierItem. Xfce, Cinnamon and MATE do |
| **Its menu, with a right click** | Yes | Yes | Yes | Yes |
| **Opening an agent's terminal** | Only if the terminal is an X11 program. Otherwise it says that it can't find the window | The same | The same | Yes |
| **Less motion, like your desktop** | Yes | Yes, when animations are off | If you have a portal with that setting | The same |
| **Start with your computer** | Yes | Yes | Only if you run something that reads `~/.config/autostart`, such as `dex` | Yes. With i3, the same as for Sway |
| **Your key, encrypted** | Yes, with GNOME Keyring | Yes, with KWallet | Only if a keyring runs. [Otherwise](#your-key) | The same |
| **Sound** | Yes | Yes | Yes | Yes |

**Not in 1.0:**

- **A desktop with Wayland and without XWayland.** Clankemon starts there, and its window with your collection works. But the creature is an ordinary window, which isn't on top and has no place of its own. niri is such a desktop, unless `xwayland-satellite` is installed.
- **COSMIC, Budgie, LXQt, Pantheon.** They probably work like the row that fits them, and nobody looked.
- **Other computers than those with Intel's or AMD's 64 bits,** such as a Raspberry Pi. They probably work.

### Why X11

**Wayland has no way for a program to put its window somewhere, or above the others.** That's on purpose. What we need exists in three forms:

| Way | Where it exists | What's missing |
|---|---|---|
| **X11, through XWayland** | Everywhere, as long as XWayland runs | [What Wayland hides from X11 programs](#what-linux-cant-do) |
| **Layer shell,** an addition to Wayland for panels and docks | KDE Plasma, Sway, Hyprland, niri, COSMIC. **Not GNOME,** which says it never will | GNOME. And GPUI can't move such a window after it's open, so no dragging |
| **An ordinary Wayland window** | Everywhere | Its place, and being on top. So it's not a creature on your desktop |

**So X11 is the only one that covers GNOME, and with it all others too.** One way that's done well is better than three that are each half done. GPUI has both X11 and layer shell built in (`gpui_platform_linux`), so the second one can come later for those who have it.

**How it's done:** GPUI opens the window as one that the desktop doesn't manage (`override_redirect`). Such a window has no frame, is above everything, on every workspace, and exactly where we put it. No desktop can tile it or move it. Menus and tooltips of X11 programs are such windows, so every desktop knows them.

### What Linux can't do

- **Know where your mouse is, on a desktop with Wayland.** An X11 program only hears about the mouse while it's over an X11 window. So the eyes stop following when your mouse is over a Wayland program. Clicks aren't affected: the window has the exact shape of the creature, so the desktop itself knows where a click belongs.
- **Know that a Wayland program is in full screen.** For the same reason. The creature would stand on your film. *Hide*, in its menu and in the tray, takes it away.
- **Bring a Wayland window to the front.** No program may do that to another one's window, on purpose. When an agent needs you and its terminal is a Wayland program, the creature says "I can't find that window." Most terminals on GNOME and KDE Plasma are Wayland programs by now.
- **Be sharp with 125% or 150% on GNOME.** GNOME draws X11 programs smaller and stretches them, and GNOME 50 changed how. It's a [known bother](https://discourse.gnome.org/t/xwayland-fractional-scaling-like-in-kde/17617) for every X11 program.
- **Hide from screenshots and screen sharing.** Linux has no such switch for a window, so the setting isn't shown.
- **"Do not disturb".** Each desktop has its own, and there's no common way to ask. [Quiet for an hour](menu-and-tray.md#quiet-for-a-while) works.
- **Not always on top.** A window that the desktop doesn't manage is always above the others. So that setting isn't shown either.

## What's the same

**These need nothing for Linux:** the rules, the eggs, the drawings, breeding, the collection, the AI model, the chirps themselves, and everything that's saved in `~/.clankemon`.

- **Your agents** have the same files as always: `~/.claude/settings.json`, `~/.codex/hooks.json` and OpenCode's folder of plugins. The hook is `clankemon-hook`, next to the program in `~/.local/bin`.
- **The connection to the hook** is a socket in `~/.clankemon`.
- **WSL stays as it is.** If Clankemon runs on Windows and your agents in WSL, the hook in WSL talks to Windows. You don't need the Linux program for that.

## What's different

| Part | How it is on Windows | How it is on Linux | Status |
|---|---|---|---|
| **See-through, without a frame** | GPUI and Windows | GPUI opens it as a window that the desktop doesn't manage | Seen in WSL |
| **Clicks only on the creature** | The window lets clicks through, switched as your mouse moves | The window gets the shape of the creature, four times a second | Seen in WSL: the shape. Nobody clicked |
| **Your keyboard** | A click on it takes it away from your editor | It stays in your editor | Built |
| **On top** | Above all windows, or not | Always above all windows. On a simple desktop, it goes up again when another window was put above it | Built |
| **Dragging** | Windows moves it | We move it along with your mouse | Built |
| **Its place and size** | Exact, in real pixels | The same | Seen in WSL |
| **Full screen** | It hides | It hides if that's an X11 program | Built |
| **Its first corner** | Above the taskbar | In the lower right corner, 64 pixels above the edge | Built |
| **The icon** | Next to the clock | In the tray, over D-Bus (StatusNotifierItem). A click opens the window, and a right click its menu | Seen in WSL, with a pretend tray |
| **Without a tray** | | Everything is in the menu of the creature. If you hid it, start Clankemon again: it comes back | Built |
| **Its menu** | Our own | Our own. It closes with a click next to it. On a desktop with Wayland, also when your mouse was away for 2.5 seconds, because we can't see a click on a Wayland program. No keyboard | Seen in WSL: it opens at the right place. Nobody clicked |
| **Opening it again** | The window opens | The same, from the menu of programs | Built |
| **Start with your computer** | *Start with Windows* | *Start with your computer*: a file in `~/.config/autostart` | Built |
| **Less motion** | *System setting* | *System setting*: the portal's `reduced-motion`, or else GNOME's switch for animations, or KDE's speed of 0 | Built |
| **The bar at the top of our window** | Always dark | We ask the desktop for a dark one. Some don't listen | Built |
| **[Your key](#your-key)** | Encrypted by Windows | Encrypted with a secret in your keyring (Secret Service) | Built. Seen in WSL: without a keyring, it doesn't wait |
| **Sound** | `waveOut` | PulseAudio's library, which PipeWire also answers. Without it, ALSA | Seen in WSL: two at once, in time. Nobody listened |
| **The hook** | A pipe of Windows | A socket in `~/.clankemon` | Seen in WSL |
| **Opening an agent** | Its window comes to the front | The same for X11 terminals | Built |
| **When an agent is closed or crashes** | Looks at the running programs | The same, from `/proc` | Built |
| **The time zone** | From Windows | From the system, as on a Mac | Works |
| **The entry in the menu of programs** | Made at the first start | Made by [the script](#getting-it), with the icon | Seen in WSL: the files |
| **Always on top, as a setting** | In the menu and the settings | Not shown: [it always is](#what-linux-cant-do) | Seen in WSL |
| **Hidden in screenshots** | Works | Not shown: [it can't work](#what-linux-cant-do) | Seen in WSL |
| **"Do not disturb"** | Yes | [Can't work](#what-linux-cant-do) | |

### Your key

**A key that you type into the window is encrypted, as on Windows.** The secret for that is in your keyring, under the name *Clankemon*. GNOME Keyring and KWallet both answer to the same question (the Secret Service). What's in `~/.clankemon/keys.toml` is worthless without it.

- **If no keyring runs,** or you don't unlock it, the key goes into `~/.clankemon/.env`, which only you can read, but which isn't encrypted. That's common with Sway and Hyprland.
- **You can also write it into `~/.clankemon/.env` yourself,** as `OPENROUTER_API_KEY=…`. A key that's only in your environment isn't used.

## Getting it

**You [download it](#downloading-it), or you build it. One script does everything, and says in plain words what's missing.**

```bash
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
git clone https://github.com/scottroemeschke/clankemon clankemon && cd clankemon
scripts/linux-install.sh
```

**The script never asks for your password.** If packages are missing, it prints the one line that installs them, and stops.

| It puts | Where |
|---|---|
| The program and the hook | `~/.local/bin/clankemon` and `clankemon-hook` |
| The icon | `~/.local/share/icons/hicolor` |
| The entry in the menu of programs | `~/.local/share/applications/clankemon.desktop` |

- **To remove it,** run `scripts/linux-install.sh --remove`. It disconnects your agents first, so that they don't call a program that's gone. Your clankemon stay in `~/.clankemon`.

### Downloading it

**[Each version at GitHub](https://github.com/scottroemeschke/clankemon/releases) has a `.tar.gz` for x86-64.** It needs a Linux that's about as new as Ubuntu 22.04 or Debian 12. Nobody has tried it on a real desktop yet.

```bash
version=0.1.0-beta.1   # the one that you downloaded
tar -xzf Clankemon-$version-linux-x86_64.tar.gz
cd Clankemon-$version-linux-x86_64
./install.sh
```

It puts everything into the same places, and says which library is missing, if one is. **To remove it,** run `./install.sh --remove`.

### With Nix

**NixOS needs its own way, so there's a flake.** It brings the right Rust and all libraries:

```bash
nix run github:scottroemeschke/clankemon -- --demo 40   # try it: it pretends, and saves nothing
nix profile install github:scottroemeschke/clankemon    # install it
```

- **In your own flake,** it's `packages.x86_64-linux.default`.
- **Install it before you connect an agent.** The agent then gets the link in your profile, which stays the same after an update. With `nix run` alone, it gets a path that Nix deletes one day.
- **To remove it,** run `clankemon --leave` first. It disconnects your agents.

### Updating it

**If you downloaded it,** [download the new one](https://github.com/scottroemeschke/clankemon/releases), and run its `./install.sh` [as the first time](#downloading-it).

**If you built it,** run this in the folder `clankemon`:

```bash
git pull
scripts/linux-install.sh
```

Both quit the one that runs, and start the new one. With `--no-open`, they start nothing.

### What it needs for building

**Rust, a compiler for C, and the development files of five libraries.** Building takes about 10 minutes and 5 GB.

| System | The line |
|---|---|
| **Debian, Ubuntu** | `sudo apt install build-essential pkg-config libxkbcommon-dev libxkbcommon-x11-dev libxcb1-dev libfontconfig-dev libfreetype-dev` |
| **Fedora** | `sudo dnf install gcc gcc-c++ pkgconf-pkg-config libxkbcommon-devel libxkbcommon-x11-devel libxcb-devel fontconfig-devel freetype-devel` |
| **Arch** | `sudo pacman -S --needed base-devel libxkbcommon libxkbcommon-x11 libxcb fontconfig freetype2` |

**What it needs for running** is on every desktop already: a graphics driver with Vulkan (Mesa has one), `libpulse` or ALSA for sound, and D-Bus.

## Good to know

- **A desktop that tiles** leaves the creature alone, because it doesn't manage such windows.
- **On Hyprland, a blurred box around the creature** comes from `decoration:blur` with `ignore_opacity = true`. This line in `hyprland.conf` takes it away: `windowrule = noblur, class:^$, title:^$, xwayland:1, floating:1`. It means every floating X11 window without a name, because the creature's has none. We tried it with Hyprland 0.52, and other versions may write rules differently. If the box is still there, start Clankemon again.
- **If the creature is in the way,** *Show or hide* is in its menu and in the tray. Without a tray, start Clankemon again to get it back.
- **`CLANKEMON_WAYLAND=1`** makes it use Wayland even where X11 is there. That's for trying, and for whoever wants a sharp window more than a creature on the desktop.
- **A new sound device** is found when the next sound starts.

### In WSL

**It runs in WSL too, as a guest on your Windows desktop. But there, the Windows program is the better one.**

- **The creature is only there while the window of Clankemon is open.** WSL doesn't show a window that no desktop manages if it's the only one.
- **It isn't above the windows of Windows.**
- **There's no tray,** so the icon has nowhere to go.
- **It draws about 15 pictures a second,** because WSL has no graphics card for X11 programs.

## How it's built

| What | Where |
|---|---|
| **GPUI with X11 and Wayland.** Before, Linux had a part that draws nothing | `crates/clankemon/Cargo.toml`, and `platform()` in `main.rs`, which takes X11 where there is one |
| **What the window needs,** with the same functions as `windows.rs` and `mac.rs` | `linux.rs` in `clankemon-desktop`. It talks to the X server over a connection of its own, in `linux_x11.rs` |
| **The tray** | `linux_tray.rs`, with `ksni`, which speaks StatusNotifierItem and its menus |
| **Less motion** | `linux_settings.rs`, which asks the portal every 3 seconds |
| **Start with your computer** | `autostart_linux.rs` |
| **The keyring** | `vault.rs` in `clankemon-mind`, with `oo7`, which GPUI has too |
| **Sound** | `play.rs` in `clankemon-sound`. It opens the libraries while it runs, so building needs none of them |
| **The running programs** | `processes.rs` in `clankemon-events` |
| **The script, the icon and the entry** | `scripts/linux-install.sh` |
| **GitHub** | `.github/workflows/checks.yml` checks and tests it on Ubuntu, and `linux.yml` runs the script there, [with each pull request](releasing.md#what-happens-when). It installs what the script asks for, with the line that the script prints. Then it takes pictures on an X11 screen without a monitor. `nix.yml` builds the flake |

**New parts from others:** `ksni` for the tray, `x11rb` for X11, `zbus` for D-Bus, `oo7` for the keyring, `libloading` for the sound libraries. GPUI already brought all of them except `ksni`.

## What we saw ourselves

**In WSL, on December 26, 2026, with Ubuntu 24.04.** Its X server is XWayland, so this is the same way that GNOME and KDE Plasma take. But the desktop behind it is Windows.

| What | How we looked | What we saw |
|---|---|---|
| **The creature with X11** | A picture of that part of the screen | See-through, without a frame, at the place from `window.json`, with its bubble |
| **Its size and place when it changes** | Asked the X server | An egg is 280 by 282, a grown-up 280 by 437, and the feet stay where they were |
| **The shape for clicks** | Asked the X server | It follows the egg and the creature. A bubble with a button belongs to it, one that only tells something doesn't |
| **The menu** | A picture from the X server | It opens at the creature, above it, with its submenu. *Start with your computer* is there, *Always on top* isn't |
| **The window with your collection** | A picture of the screen | It has the frame of the desktop, and everything is in it |
| **The tray icon** | A pretend tray of 60 lines, in Python | It registers, has a picture of 32 by 32 and the six lines of its menu. A click opens the window |
| **The hook** | Sent two events as Claude Code does | The creature works, then raises its hand with "Claude Code needs you" and *Open* |
| **Sound** | The test plays silence | Two streams at once through PulseAudio, each as long as it should be |
| **Without a keyring** | A test | It notices within a moment, and the key goes into `.env` |
| **With Wayland** (`CLANKEMON_WAYLAND=1`) | A picture of the screen | An ordinary see-through window, where the desktop puts it. As expected |
| **The script** | Into another folder than `~/.local` | It names the missing package, with the line for Ubuntu. It builds and puts the program, the hook, four icons and the entry there. Run again, it quits the one that runs and replaces it. `--remove` takes all of it away, also the file that starts it with the computer |
| **Without a desktop** | Started with an empty `DISPLAY` | It says that it needs one, and ends |

**What nobody saw anywhere:** a click, dragging, full screen, another window above it, the tray of a real desktop, a real keyring, the portal's settings, bringing a terminal to the front, starting with the computer, and how sharp it is on a scaled screen.

## What only a real Linux desktop can show

**15 minutes, in this order. GNOME first, because most people have it, then KDE Plasma.** Write down the number if something is wrong.

1. **Build it** with the three lines above. Does the script name every missing package, and does its line install them?
2. **Open the menu of programs:** is Clankemon there, with its egg as the icon? Start it.
3. **The first start:** is the window sharp, does it have the right icon in the dock or the taskbar, and does choosing a starter work?
4. **On your desktop:** is it in the lower right corner, see-through, without a frame or a shadow around it?
5. **Clicks:** click right next to its ear. Does the window behind get it? Then type something: is your editor still active after you clicked on the creature?
6. **Drag it,** also to another screen. Does it follow without lagging? Quit, start again: is it there?
7. **Other windows:** click on a few. Is it still above them? Switch to another workspace: is it there?
8. **A right click:** does the menu open at your mouse? Do submenus open? Does it close when you click next to it, and when you click on another program?
9. **The tray:** is the egg with two eyes there? On GNOME, only with the extension *AppIndicator*. Does a click open the window, and a right click the menu?
10. ***Show or hide* in the menu.** Then start Clankemon again from the menu of programs: is it back?
11. **Full screen:** a film in a browser. Is it gone? If not, [that's the known gap](#what-linux-cant-do), and the browser is a Wayland program.
12. **Its eyes:** do they follow your mouse over the creature? Over other windows, [only over X11 programs](#what-linux-cant-do).
13. **Sound:** the speaker on its page. Is the start or the end cut off?
14. **Connect Claude Code,** and ask it something. Does the creature work along? Click *Open* when it needs you: does your terminal come to the front, or does it say that it can't find the window?
15. **The key:** enter one, quit, start. Does *Test it* work, and did your keyring ask for something? Is `~/.clankemon/.env` without the key?
16. ***Start with your computer*:** turn it on, then log out and in.
17. **Less motion:** turn off animations in the settings of your desktop. Does it stand still after a few seconds?
18. **A screen with 150% or 200%:** is it sharp, as big as it should be, and does the menu open at the mouse?
19. **Run the script again,** then with `--remove`. Is everything gone, and is your agent disconnected?
