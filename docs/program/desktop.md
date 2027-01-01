# On your desktop

**There's only ever one on your desktop: your egg while it matures, or your clankemon.** The only exception are [two that you put together](breeding.md#two-on-your-desktop). It sits on top of all your windows, and you only see the creature. Clicks next to it go to whatever is behind it.

![A sheet with clankemon on light and dark: each has a "!" above it when an agent needs you, an "X" when one is stuck, "zzz" when it sleeps, and a star when something is done, in its own color](../images/program-signs.png)

| What | How it works | Status |
|---|---|---|
| **Its place** | At first, the lower right corner of your main screen. After that, where you put it, or [a corner that you choose](#a-corner-of-your-screen) | Works |
| **Moving it** | Hold it with the left button and drag it. There's never a frame around it, also if Windows is set to show only a frame while you drag | Works |
| **Its window** | You can't see it, and it's only as big as the creature with its movements. It gets bigger while there's a bubble or a sign, or for a big moment | Works |
| **Its size** | [Six sizes](#tiny-and-huge), in [its menu](menu-and-tray.md) and in the settings | Works |
| **One click** | You've seen that an agent needs you, and [it puts its hand down](movements.md#it-needs-you-or-its-stuck) | Works |
| **A double click** | Opens [the window](window.md) | Works |
| **A right click** | Opens [its menu](menu-and-tray.md) | Works |
| **The egg** | While an egg matures, you see the egg and not your clankemon. It hatches there when you click *Hatch*, and the baby stays for a moment. Then the next egg comes, or your clankemon | Works |
| **Always your clankemon** | In [its menu](menu-and-tray.md), you can choose to see your clankemon instead. The egg matures all the same, and only comes out to hatch | Works |
| **A bubble with a button** | *Hatch*, *Evolve* or *Breed*, when that's ready. Each button moves in its own way, without a sound, and stands still with [less motion](#less-motion). It stays until you click. One at a time, and an agent that needs you comes first | Works |
| **Signs above it** | "!" when an agent needs you, "X" when it's stuck, "zzz" when it sleeps, a star when something is done. All share the same drawings, in their own color. Eggs have them too | Works |
| **A background** | None, light or dark. It's a plain card without a title bar. You can drag and right-click it anywhere | Works |
| **On top** | Always on top of other windows. You can turn that off, and a huge one never is | Works |
| **Several screens** | It stays on the one where you put it, and starts there again. If that one is gone at the next start, it goes to the corner of the main one | Works. Not tested: screens with different zoom levels, and unplugging one while it runs |
| **Its eyes** | They [follow your mouse](movements.md#its-eyes) | Works |
| **Another form** | Right click, [*Evolution*](growing.md#its-appearance) | Works |
| **Two clankemon at once** | Only for [breeding](breeding.md#two-on-your-desktop) | Works |

## Tiny and huge

- **Tiny** is for whoever wants it out of the way. Its bubbles are as large as always, so you can read them.
- **Huge** fills the screen that it stands on, for a screen that you don't need right now. It's always behind your windows, like a picture on your desktop, and all of it stays on the screen. Move it to another screen, and it fits that one.
- **Huge costs more:** about two thirds of one processor core while it moves, instead of a tenth. We draw it with at most 760 pixels for a grown-up, and the graphics card makes it bigger, so it's a bit softer than the others.
- **Babies and eggs are smaller,** as in all sizes.
- **Linux has no *Huge*,** because we can't put it behind your windows there. We haven't tried it on a Mac.

## How it comes to your desktop

**An orb flies in, bounces once on a ground that you don't see, and breaks open.** Out comes a shape that glows in its own colors, and from its feet up, the shape turns into the real one. That takes two seconds.

**You see it** when Clankemon starts, when you choose another one or put a second one next to it, and when it comes back after it was hidden. While [an egg](eggs.md) is there instead, nobody comes.

**Now and then, one comes in another way:**

| Which | How often | What happens |
|---|---|---|
| **Normal** | 84% | The orb flies in, bounces, and opens in the air |
| **Heavy** | 5% | An iron ball rolls in on the ground, swings until it lies still, and blows its lid off |
| **Dud** | 5% | It lands, and nothing happens. It blinks, coughs and hops, and only then opens |
| **Comet** | 3% | It falls down in flames, and somebody gets up out of the fire |
| **Glitch** | 2% | The picture is broken. It comes in as big squares, and they get smaller |
| **Gold** | 1% | A golden orb floats in and shines. The shape is gold too, before it gets its colors |

It's only for show: which way it comes changes nothing about it. None of it is a drawing. The program works out every picture, in [`summon.rs`](../../crates/clankemon-art/src/summon.rs). To see one, start it with `--show ace --summon gold`.

**You hear it** when you choose somebody: a whoosh, a bounce and a sparkle, and then [its chirp](talking.md). At the start and when it comes back by itself, it's silent.

## A corner of your screen

**In [the settings](window.md#settings), under *Desktop and sound*, you choose where it stands:**

| | What |
|---|---|
| **Display** | Your screens as they stand next to each other. With your mouse on one, the real screen gets a green line and its number. With only one screen, this row isn't there |
| **Position** | *Top left*, *Top right*, *Bottom left*, *Bottom right*, or *Custom*: where you dragged it |
| **Corner margin** | *Small*, *Medium* or *Large*: 2%, 5% or 10% of the shorter side of that screen. So it looks the same on a small and on a large one |

- **It goes back into its corner** when it grows, when you change its size, and when your screens change. If its screen is gone, it goes to the same corner of your main one.
- **If you drag it somewhere else, it stays there,** and *Position* says *Custom* again.
- **In a corner, a bubble moves to the side,** and at the top it's below the feet. So you can always read it.
- **On Linux with Wayland, these rows aren't there,** because a program can't choose its place.

## When it hides

| When | What happens | Status |
|---|---|---|
| **Something is in full screen** | It's gone. Everything that would have happened waits | Works |
| **You share or record your screen, or take a screenshot** | It's there like everything else. If you don't want that, turn on *Hide in screenshots and screen sharing* in its menu. Then only you see it | Works |
| **[You want it to be quiet](menu-and-tray.md#quiet-for-a-while)** | It stays there and raises its hand, but without sounds and bubbles. Hatching, growing up, dreams and lights out wait. *Hatch*, *Evolve* and *Breed* in the window still work | Works. We tried it on Windows |
| **"Do not disturb" in Windows** | The same as when you want it to be quiet, for as long as it's on | Works. We only tried it with a pretend one, and nobody has turned on the real one yet |
| **[No agent is running](#while-no-agent-runs)** | It hides, and comes back with the next one | Works |
| **You hide it** | From the menu or the tray. After a restart, it's back | Works |

### While no agent runs

**It hides 5 minutes after your last agent has ended, and comes back when one starts.** The program stays in the tray. That's on at first, and you can turn it off during the first start or in the settings: *Only show while an agent is running*.

- **An agent counts as long as its program runs,** also while it waits for you. If it crashes, that counts as ended. Where we can't see the program, a session counts for 30 minutes after its last event.
- **To see it anyway,** click *Show or hide* in the tray, or start Clankemon again. Then it stays until the next agent has come and gone.
- **It never hides during the first start,** before your first agent has done something, or in the middle of a moment such as hatching.

## Less motion

**If Windows is set to show no animations, it stands still.** In Windows, that's under *Accessibility*, *Visual effects*. In [the settings](window.md#settings), you can choose *Always* or *Never* instead. A change counts at once. We tried *Always* on Windows, and it stands still. Nobody has turned off the animations of Windows itself yet.

| What | How it is then |
|---|---|
| **The six movements** | One pose for each, and it fades from one to the next. So you still see a raised hand, and if it's asleep or stuck |
| **Signs** | They fade in, and don't hop |
| **Its eyes, and when you drag it** | They don't follow your mouse, and it doesn't stretch |
| **An egg** | It doesn't rock, hop or shake |
| **Hatching** | The egg fades away, and the baby fades in |
| **[Growing up](growing.md)** | One form fades into the other |
| **[Coming to your desktop](#how-it-comes-to-your-desktop)** | It fades in, without an orb |
| **[A dream comes true](dreams.md)** | The colors of the rainbow fade in. The light of a holo doesn't move |
| **[Lights out](breeding.md#lights-out)** | It gets dark and slowly bright again, without the flicker. Both stand still |
| **In the window** | The large ones stand still too |

**Music, chirps and bubbles stay the same.**

## Good to know

- **What an egg does:** it rocks while an agent works, hops when one needs you, lies upside down when one is stuck, jumps when something is done, and leans over to sleep.
- **There are no marks for each session.** [Its menu](menu-and-tray.md) lists them.
- **It uses about 6% of one core and 60 MB of memory.** We measured that with the grown-up Lugger, at 20 pictures a second. While it sleeps, it's 10.
- **If you start the program twice,** the first one opens its window, and the second one ends.
- **To test a build next to yours,** start it with `--separate FOLDER`. It keeps its data in that folder, and its window says *Clankemon (test)*. Agents only talk to your real one.
