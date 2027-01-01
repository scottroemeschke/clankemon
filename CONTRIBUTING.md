# Helping with Clankemon

**Thank you for even opening this page.** It's a silly project, and one person looks after it in spare time. So answers can take a few days, and small things get in faster than big ones.

## What helps most

1. **Try it on a Mac or on Linux, and say what happened.** Both are new. The Mac version started and passed its tests on a Mac at GitHub, but nobody has used it. The Linux version was only seen in WSL, never on a real desktop. [The Mac page](docs/program/mac.md#what-only-a-real-mac-can-show) and [the Linux page](docs/program/linux.md#what-only-a-real-linux-desktop-can-show) each have a list of what nobody could check. "All of it works" is a useful report too.
2. **Try it with an agent that few have tried:** GitHub Copilot CLI, Antigravity, pi, Qwen Code, or one of the desktop apps other than Claude's. [What nobody has tried yet](docs/program/agents.md#what-nobody-has-tried-yet)
3. **Report bugs.** A creature that points at the wrong agent, sleeps while an agent waits, or has its leg in the wrong place when it falls over. With more than 1,150 of them, there are legs in wrong places.
4. **Build something that's missing.** [What isn't finished, and what we'd like to have](docs/roadmap.md)

## What's welcome

- **Fixes,** with a test that fails without them.
- **Support for a newer version of an agent,** when its hooks changed.
- **Better drawings, movements and chirps** for creatures that are there. Say which one, and show before and after.
- **A new creature.** It's more work than it looks: [the guide](docs/new-creatures.md) says what it takes.
- **Corrections to the docs,** above all where they say that something works, and it doesn't.

**For something bigger, open an issue first,** so that you don't build it for nothing. Maybe we [already decided against it](docs/decisions.md).

## What probably won't get in

| What | Why |
|---|---|
| **Anything that sends more from your computer** | With AI off, nothing about your work leaves it. That stays so |
| **Anything that lets a hook print, wait or fail** | The agent would read it, or get slower. A hook must never disturb the agent |
| **Streaks, timers, or creatures that suffer when you're away** | Nothing is ever lost here, and nobody should work more for a pet |
| **Anything to buy:** eggs, odds, faster hatching | That would be gambling |
| **Known characters, or creatures that look like them** | They belong to somebody else |
| **A plain Wayland window** | Wayland lets no program say where its window is, so it goes through XWayland. [Why, and what could come later](docs/program/linux.md#why-x11) |
| **A big rewrite that nobody talked about** | One person has to read it |

## Made with an agent? Of course

**This whole project was made with agents, so yours are welcome.** Three things, though:

- **A person tried it.** You ran it and saw the change work, on a real system. Say which one.
- **You read what you send.** If you can't say what a change does, it isn't ready.
- **Your agent reads [AGENTS.md](AGENTS.md)** before it starts. The rules that matter are in there.

## How to check

You need [Rust](https://rustup.rs) and [just](https://just.systems), and on Linux [a few packages](docs/program/linux.md#what-it-needs-for-building).

```bash
just check                                     # format, clippy and tests: all of it has to pass
just check-server                              # also, after a change in server/ or site/
cargo run --release -p clankemon -- --demo 40  # look at it. It pretends 40 days, and saves nothing
```

**A pull request needs:**

- **A test for what it changes,** if it changes what the program does.
- **A line in [CHANGELOG.md](CHANGELOG.md)** under *Unreleased*, if people notice it. In their words, not in ours.
- **The systems you tried it on.** If it's about a window, the tray or the system, the other two matter too: say that you couldn't try them, and somebody else will.

**Only the maintainer makes versions and publishes the website.** [How that works](docs/program/releasing.md)

## Reporting a problem, without private things

**The quickest way is *Feedback* in the program.** It needs no account, but we can't answer there. If you want an answer:

1. **Open *Settings*, *Program*, and click *Copy diagnostic info*.** It puts the version, your system and the last lines of the logs on your clipboard. Nothing is sent.
2. **Paste that into an issue,** and say what you did, what you expected, and what happened.
3. **Read it once before you send it.** [The logs are made to be shown to everybody](docs/program/privacy.md#whats-in-the-logs): fixed words and numbers, no messages, no code, no paths of your work, no keys. But a test can miss something, and you know better than we do what's private for you.

**Please don't paste** your messages to an agent, its answers, a key, or a file from `~/.clankemon` other than a log. If a bug only happens with a certain message, describe it, or make one up that does the same.

**If you find private text in a log, or anything else about security,** don't open an issue: [SECURITY.md](SECURITY.md) says how to report it privately.

## License

What you contribute is under the [MIT license](LICENSE), like the code, the drawings and the chirps. [The seven tunes](crates/clankemon/music/README.md) aren't.
