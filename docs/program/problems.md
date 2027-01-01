# When something goes wrong

**A problem with your agent or the AI model is shown in the window:** [an orange line on *Home*](window.md#on-the-first-day), a dot on *Settings*, and the reason right at the field. [A problem with your clankemon](#with-the-program) is shown there too, and in a bubble on your desktop.

## With the AI model

***Home* says that something is wrong, and [the settings](window.md#settings) say what.** *Test it* says it right away:

| Problem | What happens |
|---|---|
| **No internet, too slow, or too busy** | It asks again, four times in about a minute. Then it guesses |
| **No key, or a wrong one** | It says so, and guesses until you change it |
| **No money left** | It says so, and guesses until then |
| **Wrong address, or no such model** | It says so |
| **A strange answer** | It guesses |
| **You've reached your limit** | It says so, and guesses until the next day, week, month or year |

**In all cases, you still find eggs,** but [often the wrong ones](ai-model.md#with-ai-turned-off). Everything else works.

**On your desktop, you don't notice it.** You only find eggs that don't fit, until you open the window.

## With your agent

| Problem | What happens | Status |
|---|---|---|
| **It isn't installed** | It isn't in the list | Works |
| **It's too old** | *Connect* says which version you have, and which command updates it | Works |
| **Its settings file is broken** | It doesn't touch the file, and says so | Works |
| **There's already a plugin or a file with our name,** and it isn't from us | It doesn't touch it, and says so | Works |
| **Clankemon isn't running** | Your agent goes on as usual. What happens isn't counted | Works |
| **Connecting fails** | It says why, right at that agent, and changes nothing | Works |
| **Your company blocks hooks** | "It works" never appears [below the agent](agents.md#what-you-see-when-you-connect) | Partly |
| **You close a terminal while its agent waits for you** | It notices after a few seconds | Works |

## With the program

| Problem | What happens | Status |
|---|---|---|
| **It's already running** | The first one opens its window, and the second one ends | Works |
| **It can't start** | [A small window](saving.md#when-no-copy-works) says why, with buttons for the folder and the log | Works |
| **Your clankemon can't be read** | [It takes a copy](saving.md#when-it-had-to-take-a-copy) and says so. Without one, it doesn't start | Works |
| **It can't save your clankemon** | [A bubble and an orange line](saving.md#when-it-cant-save) say so, and it keeps trying | Works |
| **It can't save something smaller,** such as its place, or what the AI model has cost | Only the log says so | Partly |
| **Another Clankemon is running, but doesn't answer** | The second one doesn't start, and says so. Otherwise, both would save into the same file | Works |
| **It crashes** | It's gone, and doesn't start again. [The log](#the-logs) says where in the program it happened | Partly |
| **Somebody ends it,** or the computer goes off | At the next start, the log says that it didn't end properly, and since when | Works |
| ***Start with Windows* can't be changed** | The settings say so, and the log too. In the menu, only the check mark stays as it was | Works |

**We tried these on Windows:** a broken file with and without a copy, one from a newer version, a folder that it may not write to, and starting it twice. A full disk and a file that another program holds are only tested in their logic.

## The logs

**To report a problem, open *Feedback* in the window.** It [sends what you write](privacy.md#bug-reports-and-feature-requests) and, if you leave the switch on, your version, your system, and the last lines of both logs. To report it somewhere else, press *Copy diagnostic info* in [the settings](setup.md#the-tab-program), under *Program*. That button is also in the small window that says why it can't start.

| File in `~/.clankemon` | Who writes it |
|---|---|
| `log.txt` | The program |
| `hook.txt` | `clankemon-hook`, which your agent runs on every event |

**Everybody may read them.** [What's never in them](privacy.md#whats-in-the-logs) is a rule of its own, and a test checks it.

### What's in them

- **At each start:** the version and its commit, your system, screens and scaling, the graphics card, which agents are connected, and which settings you've changed.
- **When it stops,** and why. If that line is missing, the next start says so.
- **What didn't work,** with the number that your system has for it: the AI model, the sound, the windows, a drawing, saving, or an agent's settings.
- **A crash,** in whatever part it happens, with the list of functions that led there. Their names are in `clankemon.pdb`, 25 MB that the installer puts next to the program. If you've built it yourself with `cargo install`, that file is missing, and the list has only numbers. We need the same commit to read them.
- **When nothing moved for more than 10 seconds:** it was stuck, or the computer slept.

**Each line has the time, how bad it is, and the part of the program:**

```text
2026-12-26 18:02:11.482  WARN   ai        it said 401: the key is wrong
```

- **What happens again and again is counted.** In `log.txt`, it's there the first time, the 10th, the 100th, and at least once an hour. In `hook.txt`, the last line gets a number, such as `(×43, until 18:20:07)`.
- **They stay small.** At 1 MB, `log.txt` becomes `log-before.txt`, and a new one starts. The same goes for `hook.txt`.
- **They never slow anything down.** A thread of its own writes `log.txt`. The hook still gives up after a second, and prints nothing.

### To see more

**Turn on *Write more into the logs*,** do what goes wrong, and copy the details again. Then each event and each answer of the AI model has a line too, still without what's in it. It counts at once, and stays on until you turn it off.

**If it doesn't even start,** set `CLANKEMON_LOG=debug` and start it from a terminal. On a Mac and Linux, the lines are also in the terminal.
