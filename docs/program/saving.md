# Saving your clankemon

**Everything is in one folder on your computer: `~/.clankemon`.** There's no account, and nothing is in a cloud.

| File | What's in it |
|---|---|
| `clankemon.json` | Your clankemon, your eggs, your experience |
| `clankemon-<day>.json` | Copies from the last three days on which you used it |
| `clankemon-broken.json` | A file that it couldn't read. If there's already one, the next one gets a number |
| `before-<time>` | A folder with your old clankemon, if you [started over](#starting-over) |
| `window.json` | Where your clankemon stands, its size, what else you chose in its menu, the sounds, and where the window was |
| `ai.toml` | Your AI model and your limit |
| `config.toml` | Folders that it never looks at, if it [writes more into the logs](problems.md#to-see-more), and [what else it never reads](setup.md#only-in-a-file) |
| `keys.toml` | [Your keys](privacy.md#your-keys), encrypted |
| `.env` | Only if you wrote a key there yourself |
| `spent.json` | What the AI model has cost |
| `terminal/now.json` | [Who's on your desktop right now](terminal.md#the-file-for-whoever-shows-it), for your terminal. It's made again each time |
| `log.txt`, `hook.txt` | [What didn't work](problems.md#the-logs), in the program and in what your agents run. The ones before are `log-before.txt` and `hook-before.txt` |

| What | How it works | Status |
|---|---|---|
| **Saving** | A few seconds after each change, and when you quit | Works |
| **Backups** | One for each of the last three days that you used it | Works |
| **A broken file** | It takes the newest copy that works, keeps the broken one, and [says so](#when-it-had-to-take-a-copy) | Works |
| **No copy works either** | [A small window says so](#when-no-copy-works). Nothing is changed | Works |
| **It can't save,** for example because the disk is full | It goes on, [says so](#when-it-cant-save), and keeps trying | Works |
| **A second computer** | You can copy the folder by hand, and enter your key again. If you use both, you have two different collections | Not planned |
| **Taking them along,** or a backup of your own | | Missing |
| **From before it had this name** | At the first start, your folder, the hooks in your agents and the start with your system move over to the new name. It's all in `moved.rs`, which can go once nobody needs it | Tested on Linux. Nobody has done it with a real collection |
| **[Starting over](#starting-over)** | A button in the settings, under *Program* | Works |

**What's saved about your work** is on [the page about privacy](privacy.md#whats-saved-about-your-work). Your messages never are.

## When it can't save

**A bubble says so once,** and [an orange line on *Home*](window.md#on-the-first-day) stays until it works again.

- **The line says why, and what you can do:** the disk is full, Windows doesn't allow it, or another program is using the file. For anything else, it has the words of Windows. The button opens the folder.
- **It tries again every few seconds.** Once it works, the line goes away, and nothing is lost. If you quit before that, what's new is gone.
- **It only counts after two tries in a row,** because a virus scanner often holds a file for a moment.
- **The old file stays complete** the whole time.

## When it had to take a copy

**A bubble and a line on *Home* say which day the copy is from,** and that the file was broken or gone. *Show it* opens the folder at the broken file. After that, the line is gone. Until then, it's also there after a restart.

## When no copy works

**A small window says what's wrong,** with *Open the folder*, *Copy details for a report* and *Quit*. It never starts a new collection by itself, and it doesn't change, move or delete anything.

- **If you have an older `clankemon.json`,** put it into the folder and start Clankemon again.
- **To begin a new collection,** move all files that start with `clankemon` out of the folder.
- **It's the same window** when your clankemon are from a newer version, or when it can't open the folder.

## Starting over

**You choose your first one again, and nothing is deleted.** *Start over* asks once. Then your clankemon and their copies move into a folder next to them, `before-<time>`.

- **Your agents, your AI model and your key stay** as they are.
- **To get the old ones back,** quit the program and move `clankemon.json` out of that folder again.

## Why JSON

- **You can read it,** repair it by hand and copy it. Every tool opens it.
- **It's small.** In our simulation, a year with 230 eggs takes about 160 KB, and five years take about 800 KB.
- **It's written as a whole,** next to the old one, so there's never half a file. For something this small, a database would only be harder to look into.
