# Privacy, keys and cost

**With AI turned off, nothing about your work leaves your computer. With an AI model, it gets a few texts from some of your turns, and nobody else gets anything.** Usage statistics and crash reports are off by default. If you turn them on, we get [a short message once a week and after a crash](analytics.md).

## What's sent, and when

**Most of the time, nothing.** A turn is only sent when there's a question about it:

| When | What | To whom |
|---|---|---|
| **You found an egg** | Your last five messages, and the agent's last answer. Each has at most 2,000 characters. It's sent twice: for the category, and to find out if it's delicate | The AI model you chose |
| **The active one [dreams](dreams.md) of a certain kind of work** | The same, once after each turn, until the dream comes true. That's so for most dreams | The same |
| **If that answer is very short, or you stopped the agent** | Also its last 12 steps, with at most 200 characters each. These can be commands and errors | The same |

**With *AI summaries* turned on, there's one more question** for each level, new form, egg and dream. [What's in it](activity.md#what-the-ai-model-gets)

**Nothing else about you or your work,** unless you [write it to us](#bug-reports-and-feature-requests). Usage statistics and crash reports are [off unless you turn them on](analytics.md). It also [asks GitHub once a day](#looking-for-updates) which version is the newest.

- **With OpenRouter and Clef Flash,** your messages go to OpenRouter, and from there to Cloudflare or Prime Intellect. Those two run the model, and OpenRouter picks one each time. With Jev, it's TypeSafe.
- **Only services are used that keep nothing.** Both of them are on [OpenRouter's list of those](https://openrouter.ai/docs/guides/features/zdr). You can turn that off in [a file](setup.md), `ai.toml`.
- **With a model on your own computer,** no text leaves it.
- **OpenRouter's list of models** is public. It's loaded without your key, and says nothing about you.

### Bug reports and feature requests

**What you write on the page *Feedback* goes to our server when you press the button, and not before.** It has nothing to do with the statistics, and works when they're off.

| | |
|---|---|
| **What's sent** | Your text, the version, if it's a download or built from source, your system (`windows-11`), and a random number for this one report |
| **With a bug report** | Also your settings, your system and the last lines of [the logs](#whats-in-the-logs). *Show them* shows every line, and the switch leaves them out |
| **What isn't asked** | Your name and your email address. So we can't answer. For an answer, [open an issue](https://github.com/scottroemeschke/clankemon/issues) |
| **Who reads it** | Only the maintainers |
| **How long it's kept** | A year, with the day it came in. Your IP address is only used for a moment, to slow down whoever sends too much, and isn't saved |

**Your text is sent as you wrote it.** Nothing is taken out of it, so please leave out keys and names.

### Looking for updates

**While it runs, it asks GitHub once a day which version is the newest.** The question is the same for everybody:

| | |
|---|---|
| **What it sends** | The address of our project, and `clankemon` as the name of the program. No number for you, not your version, and not your system |
| **What GitHub sees anyway** | Your IP address and the time, as when you open its page. We don't get any of it |
| **What it takes from the answer** | Only the numbers of the newest versions, and if one is a beta |
| **When it never asks** | Before you've chosen your first clankemon, in the demo, and with `DO_NOT_TRACK` |
| **Turning it off** | *Settings*, *Program*, *Look for updates* |

**It downloads nothing.** [What you see](installing.md#how-you-hear-about-it)

## What's saved about your work

**For each egg: the day, the category, and the folder.** With them comes a ready-made line, such as "while planning how to build something". No AI writes it, and none of your messages are in it.

**With the [activity history](activity.md) turned on,** it also saves the names of your sessions, their folders and the times. If an agent has no names for its sessions, that's the start of your first message.

**If the work was delicate, the egg doesn't keep the folder.** That's also so when the AI model doesn't answer, and when AI is off.

**Delicate is work about certain people, something that would harm the company or a customer, and holes and attacks.** The model gets four short questions about that, and a weak yes to one of them is enough:

| 48 invented turns, half of them delicate | Missed | Careful for nothing |
|---|---|---|
| **Clef Flash** | 1 | 2 |
| **Jev** | 0 | 4 |

**It can still miss something.** The one it missed was about ratings of people, and called them "reports".

## What's in the logs

**[The logs](problems.md#the-logs) are safe to show to everybody.** They're files on your computer, and nobody sends them unless you do: [with a bug report](#bug-reports-and-feature-requests). *Copy diagnostic info* only puts them on your clipboard.

| In them | Never in them |
|---|---|
| That something happened: "claude-code: user.input" | Your messages, the agent's answers, code and commands |
| That a file is broken, and in which line | What's in that line |
| Our own files, and the settings of your agents, such as `~/.claude/settings.json` | Names and paths of any other file or folder |
| "An own address, with a key" | The address, the name of your model, and the key |
| The number of an error | What a service or your Linux says about it, if that could have your words in it |
| Your system, screens and graphics card | Your name. In paths, it's `~` |

- **The program only writes fixed words and numbers.** Before a line is written, [what looks like a key](#whats-taken-out-first), an address, a path, your name, and whatever is in quotes is taken out once more.
- **A test sends made-up private things the whole way:** through the hook, the connection, an AI service that repeats them, broken files, and a crash. None of it may be in a log.

## What's taken out first

**Anything that looks like a key, a password, an email address or a long card number.** That happens before a text is sent. It can miss something.

**Commands that touch a file with keys are never read,** such as `.env` or `id_rsa`.

**Not taken out:** names of people, customers and companies, and your code if it's in a message.

## Your keys

**A key that you type into the window is encrypted.** Windows does that with a secret that only it has, for the user who's signed in. You don't notice it, and there's no password to remember.

| | |
|---|---|
| **Where it is** | In `~/.clankemon/keys.toml` |
| **What it protects** | A backup, a synced folder, or a file that you share by accident. On another computer or for another user, the file is worthless |
| **What it can't protect** | A bad program that already runs as you. Nothing simple can |

- **You can still write a key into `~/.clankemon/.env` yourself.** It works, stays as it is, and isn't encrypted.
- **One that you type into the window wins,** and replaces the one in `.env`.
- **The window never shows a key again.** You can replace it there. To remove it, delete `keys.toml`.
- **On a new computer,** you enter your key once more.

> **Under the hood:** on Windows, it's the Data Protection API, DPAPI. On a Mac, it's [a secret in the Keychain](mac.md#your-key). On Linux, it's [a secret in your keyring](linux.md#your-key).

## What it costs

| What | Cost |
|---|---|
| An egg, with both requests | About 0.01 cents |
| All eggs of a year | About 4 cents |
| A month with a grown-up that dreams | About 7 cents |

**You see what it has cost, and you set a limit.** [More about that](ai-model.md#what-it-costs)
