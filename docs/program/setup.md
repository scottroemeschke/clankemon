# Window: Settings

**Your agents, the AI model, the desktop, and the program, in four tabs.** Everything counts at once, so there's no *Save*. [What's on them](window.md#settings)

[Agents](agents.md) and [the AI model](ai-model.md) have their own pages.

![The tab for the desktop: display, position, size, what you see while an egg matures, background, less motion, the tray icon, and switches for when it's shown](../images/program-desktop.png)

## The tab *Program*

| Line | What it does |
|---|---|
| **Start with Windows** | On or off. The first start turns it on, unless you say no |
| **Version** | Says which one you have |
| **Look for updates** | On at first. [What it asks, and whom](privacy.md#looking-for-updates). With `DO_NOT_TRACK`, it's off, and says why. |
| **Activity history** | *Off*, *Basic* or *AI summaries*. Off at first. [What each one saves and sends](activity.md) |
| **Share anonymous statistics and crash reports** | Off at first. [What's sent, and when](analytics.md#everything-thats-sent). *Show what was sent* opens the file with every message. With `DO_NOT_TRACK`, it's off, and says why. |
| **Your clankemon and your settings** | *Open the folder* shows [your files](saving.md) |
| **Something's wrong?** | *Copy diagnostic info* puts [everything that helps us](problems.md#the-logs) on your clipboard, without anything about your work. *Open log folder* shows the files. *Report a bug* opens the page *Feedback* |
| **Write more into the logs** | [To find a problem](problems.md#to-see-more) that happens again and again |
| **Start again with your first one** | *Start over* asks once, and then [puts your clankemon aside](saving.md#starting-over) |

[The command that shows it in your terminal](terminal.md#how-you-see-it) is under *Desktop and sound*, to copy.

[Music and chirps](talking.md#what-you-can-turn-off) are under *Desktop and sound*, each with a switch and a volume.

## Only in a file

**These work, but you'd have to know about them.** They're in `~/.clankemon`:

| What | File |
|---|---|
| Allowing services that keep what you send. Normally, only those that keep nothing are used | `ai.toml` |
| Tools, commands and files that it never reads | `config.toml` |

**The folder blacklist** is in the window, under *Agents*. Nothing in those folders is read.
