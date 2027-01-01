# On a Mac

**Clankemon can run on a Mac: most of it is the same program, and the rest is one part that talks to macOS.** This page says what's the same, what's different, and what only a real Mac can show.

**It starts and works on a Mac, but nobody has used one yet.** GitHub built it on a Mac with Apple's chip on December 26, all tests passed there, and it took these pictures. What *Built* means on this page: it's written and it compiles. Whether it feels right, only [somebody with a real Mac](#what-only-a-real-mac-can-show) can say.

![Clankemon on a Mac: the window with a Luggernaut, its icon in the menu bar and in the Dock, and an egg on the desktop](../images/mac-home.png)

![The menu of an egg on a Mac, above the Dock](../images/mac-menu.png)

- **What it showed:** the window, the menu, both icons, no frame around the egg, its place above the Dock, installing, updating and removing. Together with the window, it takes about 145 MB of memory.
- **What it couldn't show:** clicks, dragging, sound, several screens, full screen, an agent, and the Keychain.
- **What we changed afterwards:** the bar at the top of the window was white, because that Mac is set to light. Now it's always dark, like the window. And the head in the menu bar was too narrow and too pale to recognize. The pictures still show both as they were.

## What's the same

**These need nothing for the Mac:** the rules, the eggs, the drawings, breeding, the collection, the AI model, the chirps themselves, and everything that's saved in `~/.clankemon`.

- **Your agents** have the same files as on Linux: `~/.claude/settings.json`, `~/.codex/hooks.json` and OpenCode's folder of plugins. The hook is `clankemon-hook`, which is inside of `Clankemon.app`.
- **The connection to the hook** is a socket in `~/.clankemon`, as on Linux.
- **See-through windows, on all Spaces,** and the eyes that follow your mouse: GPUI does the first two, and the last one needs no permission.
- **It never asks for a permission** to record your screen, to control your Mac, or to read your files.

## What's different

| Part | How it is on Windows | How it is on a Mac | Status |
|---|---|---|---|
| **Clicks only on the creature** | The window lets clicks through, and that's switched as your mouse moves | The same, with `ignoresMouseEvents` | Built |
| **Your keyboard** | A click on it takes it away from your editor | It stays in your editor | Built |
| **On top** | Above all windows | Above all windows and the Dock, below menus. On every Space | Built |
| **Full screen** | It hides, and everything waits | It isn't on that Space, and everything waits. Also while your screen is locked | Built |
| **The bar at the top of the window** | Always dark | Always dark | Built |
| **Its first corner** | Above the taskbar | Above the Dock | Built |
| **Several screens** | One number for all | GPUI counts from the corner of each screen, so it remembers which one it was. If that one is gone, it goes to the corner of the main one | Built |
| **The icon** | Next to the clock | In the menu bar, in color | Built |
| **Its menu** | Our own. The gray one with high contrast | The same. The one of macOS with *Increase contrast* | Built |
| **The Dock** | A button in the taskbar while the window is open | An icon while the window is open, with a small menu. Otherwise only the icon in the menu bar | Built |
| **Opening it again** | The window opens | The same, from the Finder, Spotlight or the Dock | Built |
| **Start with the computer** | *Start with Windows* | *Start with your Mac*. It's also in the system's settings, under *Login Items* | Built |
| **Less motion** | *System setting* | *System setting*, which is *Reduce motion* | Built |
| **Bigger text** | Follows Windows | macOS has no such setting for all programs | |
| **[Your key](#your-key)** | Encrypted by Windows | Encrypted with a secret in the Keychain | Built |
| **Sound** | `waveOut` | An audio queue of Apple, which also follows you to other headphones | Built |
| **Opening an agent** | Its window comes to the front | Its program comes to the front. With several windows, macOS shows the last one. Choosing the right one needs a permission that we don't ask for | Built |
| **When an agent is closed or crashes** | Looks at the running programs | The same | Built |
| **Hidden in screenshots** | Works | [Only for old programs](#what-a-mac-cant-do) | Built, but it doesn't help much |
| **"Do not disturb"** | Yes | [We can't know it](#what-a-mac-cant-do) | |
| **A picture to share** | With the font of Windows | With the font of macOS | Built |
| **Copy, paste, quit** | Ctrl | Cmd, and Cmd+W closes the window | Built |

### Your key

**A key that you type into the window is encrypted, as on Windows.** The secret for that is in your Keychain, under the name *Clankemon*. What's in `~/.clankemon/keys.toml` is worthless without it.

- **After each update, macOS asks for your password once,** because we have no signature. Click *Always allow*.
- **If you say no,** Clankemon asks for your key again. A new one then goes into `~/.clankemon/.env`, which only you can read, but which isn't encrypted.

### What a Mac can't do

- **Hiding from screenshots.** Since macOS 15.4, new programs that record the screen see such windows anyway. Apple says that [nothing public can prevent it](https://developer.apple.com/forums/thread/792152). So on a Mac, the switch says *Hide from older screen recorders*.
- **"Do not disturb".** macOS only tells programs with a signature, and only after you've allowed it. [Quiet for an hour](menu-and-tray.md#quiet-for-a-while) works.

## Building it

**One script does everything.** It needs a Mac with macOS 13 or newer, Apple's command line tools and Rust, but not Xcode. This gets it and runs it:

```bash
git clone https://github.com/scottroemeschke/clankemon clankemon
cd clankemon
scripts/mac-app.sh
```

**If something is missing, it stops and says what to type:** Apple's tools, Rust, a newer Rust, a newer macOS, or room on your disk. Then you run it again.

| | |
|---|---|
| **What it does** | Builds both programs, makes `Clankemon.app` with its icon, puts it into `~/Applications`, and opens it |
| **To remove** | `scripts/mac-app.sh --remove`. It disconnects your agents first. Your clankemon stay in `~/.clankemon` |
| **Room on your disk** | About 5 GB while it builds. Afterwards, you can delete the folder `target`, but then an update takes as long as the first time |
| **Does the Mac warn you?** | It shouldn't, because nothing was downloaded as a program |

**`cargo install` also works,** [as on Windows](installing.md#build-it-yourself). But then it has no icon, and you start it in the terminal.

### Downloading it

**[Each version at GitHub](https://github.com/scottroemeschke/clankemon/releases) has a `.zip` for Macs with Apple's chip,** M1 or newer. Nobody has tried it on a real Mac yet. With an Intel chip, build it.

1. **Open the `.zip`, and move `Clankemon.app` into *Applications*,** before you start it. Otherwise macOS runs it from a hidden place that changes each time, and your agents wouldn't find it anymore.
2. **Open it.** macOS says that it can't check it, because we don't pay Apple for a signature. Click *Done*.
3. **Allow it:** in the system's settings, under *Privacy & Security*, scroll down and click *Open Anyway*.

**To remove it,** disconnect your agents under *Settings*, *Agents*, quit it, and put it into the trash.

### Updating it

**If you downloaded it,** quit it, and put [the new one](https://github.com/scottroemeschke/clankemon/releases) in its place. You have to [allow it](#downloading-it) again.

**If you built it,** run this in the folder `clankemon`:

```bash
git pull
scripts/mac-app.sh
```

It ends the old one, and opens the new one. If something goes wrong while it builds, the old one is still there.

## Good to know

- **If you turn it off in *Login Items*,** our own switch doesn't notice.
- **With a certificate of your own,** macOS doesn't ask for your password after an update. If you use Xcode, you have a free one: `SIGN_WITH="Apple Development: you@example.com" scripts/mac-app.sh`. We haven't tried that.
- **On a Mac with an Intel chip,** the same script should work. We've only checked the code for Apple's own chips.

## What we could check without a Mac

| What | How |
|---|---|
| **All of the program fits Apple's functions** | `scripts/check-mac.sh` checks every crate for a Mac with Apple's chip, with GPUI and all its parts. It has no compiler for C and none for Apple's graphics, so it puts empty files in their place. Nothing is linked, so nothing can start |
| **What doesn't need a Mac** | Tests on Linux: encrypting the key, the file for the login, the places on several screens, the time zone, all texts |
| **The script** | Tried on Linux, with stand-ins for Apple's programs: each thing that can be missing, a new installation, an update, and removing it |

**The rest happens on a Mac at GitHub,** with each pull request. `.github/workflows/mac.yml` checks and tests everything there, also sound, the Keychain and the running programs. Then it runs the script, starts Clankemon, and keeps two pictures of it.

## What only a real Mac can show

**First the tools. You only wait, and it takes about half an hour.** All times here are guesses, except that building took 8 minutes on a Windows computer with 8 cores.

| | What you type | How long |
|---|---|---|
| **A** | `xcode-select --install`, then click *Install* | 5 to 15 minutes |
| **B** | `curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs \| sh`, then press Enter | 1 minute |
| **C** | `git clone https://github.com/scottroemeschke/clankemon clankemon`, then `cd clankemon` | 1 minute |
| **D** | `scripts/mac-app.sh`. It gets the right Rust first, then all the parts, and builds | 5 to 15 minutes |

**Then the list, in about 15 minutes.** Write down the number if something is wrong.

1. **At the end of D,** Clankemon opens. Is there really no warning?
2. **The first start:** is the window sharp, and does choosing a starter work?
3. **On your desktop:** does it stand above the Dock, without a frame or a shadow around it?
4. **Clicks:** click right next to its ear. Does the window behind get it? Then click on the creature, and type something: is your editor still active?
5. **Drag it,** also to another screen. Quit, start again: is it there?
6. **A right click,** also with two fingers and with Ctrl. Do submenus open, and does the menu close when you click elsewhere?
7. **The menu bar:** is the egg with two eyes there and sharp, and does its menu open?
8. **Swipe to another Space:** is it there? Put a program in full screen: is it gone, and does it come back?
9. **A double click on it:** does the window come to the front, with an icon in the Dock? Close it with Cmd+W: is that icon gone, and the creature still there?
10. **Open Clankemon again** in Spotlight: does the window come?
11. **Sound:** the speaker on its page. Is the start or the end cut off? Then try it with other headphones.
12. **Connect Claude Code,** and ask it something. Does the creature work along? Click *Open* when it needs you: does your terminal come to the front?
13. **The key:** enter one, quit, start. Does *Test it* work, and does macOS ask for something?
14. ***Start with your Mac*:** turn it on, then log out and in.
15. **Reduce motion** in the system's settings, under *Accessibility*: does it stand still after a second?
16. **At the end:** run the script once more. Is it quick, and is your clankemon still there? Then try `scripts/mac-app.sh --remove`.

**If it doesn't start,** open it in the terminal, and send us what it says: `~/Applications/Clankemon.app/Contents/MacOS/clankemon`
