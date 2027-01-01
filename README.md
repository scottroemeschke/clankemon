# Clankemon

![Seven creatures in a row: a dog made of tennis balls, a small rhino, a panther in spider webs, a small cat, a folded paper fox, a small dog and a stitched platypus](docs/images/readme.png)

**Clankemon hatches small animated creatures on your desktop while your coding agent works, and you collect them.** It was a random idea, slopped together by one person and a pile of AI agents: more than 1,100 creatures that nobody asked for. See them move at [clankemon.dev](https://clankemon.dev).

## What it does

- **One of them stands on your desktop, and tells you when you're needed.** It works along while an agent is busy, and holds a paw up when one waits for you. One click opens that agent.
- **What you work on decides what you find.** Fix a bug, and it's an egg from somebody who lives with bugs.
- **They grow up with what gets done,** never with tokens or hours. Two grown-ups can have an egg.

It's free, and it only watches: it can't change what your agent does, and uses none of its tokens.

## How it's made

The code, the drawings, the movements and the chirps come from AI agents. One person said what to make, sent a lot of it back, and made the seven tunes with Suno. So it's slop, but small-batch slop: each creature has its own idea, three forms, a chirp, an egg and a dream. Some of them are even good.

## Install it

**Download it** for Windows, a Mac with Apple's chip, or Linux: [all versions](https://github.com/scottroemeschke/clankemon/releases). They're early ones, and [your system warns you](docs/program/installing.md#download-it), because we don't pay for a signature.

**Or build it yourself. Windows,** with [Rust and Microsoft's build tools](docs/program/installing.md#build-it-yourself):

```powershell
cargo install --locked --git https://github.com/scottroemeschke/clankemon clankemon clankemon-hook
clankemon
```

**Mac, from macOS 13.** One script builds it and puts it into `~/Applications`. It needs [Rust](https://rustup.rs) and Apple's command line tools (`xcode-select --install`):

```bash
git clone https://github.com/scottroemeschke/clankemon clankemon && cd clankemon
scripts/mac-app.sh
```

**Linux, with X11 or XWayland.** The same, with [Rust](https://rustup.rs). If a package is missing, the script says which line installs it:

```bash
git clone https://github.com/scottroemeschke/clankemon clankemon && cd clankemon
scripts/linux-install.sh
```

**Then connect your agent** in the first start, or later under *Settings*, *Agents*. It works with Claude Code from 2.1.139, Codex from 0.164, OpenCode from 1.16, GitHub Copilot CLI from 1.0.67, Antigravity CLI from 1.5.4, pi from 0.80.4 and Qwen Code from 0.29.2. On Windows, also with those in WSL.

[How to update and remove it](docs/program/installing.md)

## What's new and barely tried

If one of these goes wrong, please open an issue:

- **[Mac](docs/program/mac.md) and [Linux](docs/program/linux.md) are new,** and few people have tried them.
- **GitHub Copilot CLI, Antigravity, pi and Qwen Code are new,** and [few people have tried them](docs/program/agents.md#what-nobody-has-tried-yet).
- **The desktop apps** of ChatGPT (for Codex), OpenCode, Antigravity and Qwen Code [should work too](docs/program/agents.md#in-the-terminal-and-on-the-desktop), but we haven't tried them. The one of Claude works: we use it every day, on Windows.

## Privacy

- **With AI turned off, nothing about your work leaves your computer.** It then guesses which egg fits.
- **With an AI model that you choose, some of your messages and your agent's answers go to that model,** when you find an egg and while a grown-up dreams. With *AI summaries*, which are off at first, also when one hatches, levels up or evolves. It can run on your own computer. Keys, passwords and email addresses are taken out first, but that can miss something.
- **Usage statistics and crash reports are off by default.** Nothing of that is sent unless you turn it on.
- **It asks GitHub once a day if there's a newer version.** That says nothing about you, and you can turn it off.

[Exactly what's sent, and when](docs/program/privacy.md)

## Work on it

It's Rust, with [GPUI](https://www.gpui.rs) for its windows. You need [Rust](https://rustup.rs), [just](https://just.systems), and on Linux [a few packages](docs/program/linux.md#what-it-needs-for-building).

```bash
just check                                     # what has to pass
cargo run --release -p clankemon -- --demo 40  # pretends 40 days, and saves nothing
```

- **[CONTRIBUTING.md](CONTRIBUTING.md):** what helps most, and how to report a problem. Security problems: [SECURITY.md](SECURITY.md).
- **[AGENTS.md](AGENTS.md):** what's where and which rules count.
- **[A new creature](docs/new-creatures.md),** if more than 1,100 aren't enough.
- **[The docs](docs/program/README.md):** how each part works, [what we decided](docs/decisions.md), and [what's missing](docs/roadmap.md).
- **[anime/](anime/README.md):** a short anime about five of them, and how we made it, with the prompts.
- **[hub/](hub/README.md):** a page on your own computer for reading the docs and commenting on them, so that your agent changes them.

**Spoilers:** the drawings are all in the project. Whoever looks into `docs/clankemon/art/`, spoils it for themselves.

## License

[MIT](LICENSE), for the code, the drawings and the chirps. The two fonts in `crates/clankemon/fonts/` are under the SIL Open Font License. [The sounds of the orb](crates/clankemon/sounds/README.md) are under CC0. [The seven tunes](crates/clankemon/music/README.md) are only for Clankemon, and [the anime has its own page](anime/credits.md) about what's from where.
