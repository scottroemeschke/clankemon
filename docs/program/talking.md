# Sounds

**Clankemon don't talk. Each one has a short chirp of its own instead, like in the old handheld games.** Three moments also have music.

## When they chirp

| When you hear it | Status |
|---|---|
| **It hatches** | Works |
| **It grows up.** You only hear its new form, once it has landed and has its colors | Works |
| **You put it on your desktop.** Also your first one. Before that, you hear [the orb](desktop.md#how-it-comes-to-your-desktop) | Works |
| **You click on a speaker,** in the window | Works |
| **Two are together,** and one answers the other | [Works](breeding.md#two-on-your-desktop) |

- **It's never for what your agent does.** So it doesn't disturb you while you work, and you don't have to listen for anything.
- **Each form has its own version:** a baby is higher, shorter and simpler, and the last form is lower, slower and richer.
- **A holo sounds different,** and you hear the form that it shows.
- **If it has no chirp yet,** nothing plays, and it has no button.

## So that it doesn't disturb you

- **You choose what you hear,** and [how loud](#what-you-can-turn-off).
- **It's silent for the first ten seconds** after the program starts, because it may have started with Windows.
- **Never two chirps at once.** If one is playing, nobody else calls. If you click on a speaker, that one replaces it. Only music goes on next to a chirp.
- **You can have [a break from all of it](menu-and-tray.md#quiet-for-a-while),** for an hour or until tomorrow.
- **It's silent while you can't see it,** such as when you've hidden it or something is in full screen.

## What you can turn off

**It's all in [the settings](window.md#settings), under *Desktop and sound*.** At first, everything is on, and both volumes are at 40%.

| Setting | What it does |
|---|---|
| **All sounds** | Off means that nothing makes a sound. The rest keeps its values for later. *Mute all sounds* in [the menu and the tray](menu-and-tray.md) is the same setting |
| **Music** | A switch, and a volume. It plays when an egg hatches, when one grows up, and when two make an egg |
| **Chirps** | A switch, and a volume. The switch is for those that come by themselves. The orb belongs to them too |

- **The speaker in a profile also plays when chirps are off,** because you clicked on it. The one in the settings is greyed out then.
- **If all sounds are off,** the button says *Turn on sounds and play*, and does both.
- **The speaker next to each volume** plays a chirp of yours, or four seconds of music. You also hear it while you move the slider.
- **Both are equally loud at the same number.** Music is made 2 dB quieter for that. We compared the loudest second of all seven tunes with the one of ten chirps.
- **A new volume counts at once,** also for what's playing right now.

> **Under the hood:** the crate `clankemon-sound` opens one stream of Windows for chirps and one for music, with the old function `waveOutOpen`. Windows mixes them, converts their formats, and moves them to other headphones. A stream is only open while something plays, so it never keeps the computer awake. We change the volume ourselves, in small parts of 0.03 seconds, because Windows has only one for the whole program. The crates `cpal` and `rodio` would be more code to ship, and we'd still have to open and close the speakers ourselves. Not tested: plugging headphones in or out while something plays.

## What you still read

**The bubble only tells you facts.** They're all ready-made, and no AI writes them:

| When | For example |
|---|---|
| **An agent needs you or is stuck** | "Claude Code needs you", with [a button](movements.md#it-needs-you-or-its-stuck) |
| **You found an egg** | "You found an egg!" |
| **An egg gives a hint** | "Something in there is crackling." |
| **One hatched** | "It's Gilly! You found it with: CI pipelines." |
| **You have all of a category** | "You have all of Testing!" |
| **It reaches [a new level](growing.md#a-new-level)** | "Level 7!" |
| **One grows up** | "Lugg is growing!", and then "This is Lugger now!" |
| **A dream comes true** | "Its dream came true!" |

**It stays for 3 seconds, and a bit longer for each letter.** The one with the button stays until you've looked. While you want it to be [quiet](menu-and-tray.md#quiet-for-a-while), none of these come.
