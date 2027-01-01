# Working on Clankemon

Your work with an AI coding agent hatches creatures on your desktop, and you collect them. The program and its creatures have the same name: one clankemon, many clankemon, never with an "s".

## Before you start

| | Where |
|---|---|
| **What it is, and how to install it** | `README.md` |
| **Each part as it is today,** with what works and what nobody has tried | `docs/program/` |
| **The idea, and the rules that all parts share** | `docs/design.md` |
| **Why it's like this.** Read it before you change how something works | `docs/decisions.md` |
| **What's missing** | `docs/roadmap.md` |
| **How a creature is invented and drawn** | `docs/new-creatures.md` first, then the page for your step in `docs/drawing/` |
| **Chirps and music** | `docs/sound.md` |
| **What's welcome, and how to report a problem** | `CONTRIBUTING.md` |
| **Servers, workflows and versions** | `docs/program/releasing.md`. Read it before you change one |

## The code

| Part | What it is |
|---|---|
| `clankemon` | The program itself, with GPUI: `cargo run --release -p clankemon`, or with `-- --demo 40` to pretend |
| `clankemon-core` | The rules: eggs, experience, dreams, what's saved. No window, no network, no clock |
| `clankemon-art` | Their drawings, movements, eggs and traits, packed from `docs/clankemon/art/` |
| `clankemon-mind` | Everything that asks an AI model |
| `clankemon-sound` | Their chirps, which the code calls cries, made from recipes in `crates/clankemon-sound/recipes/` |
| `clankemon-tools` | What we need to make Clankemon, and what isn't in the program: the cries to listen to, checking and moving drawings, pictures, names and numbers, licenses, and releases. `cargo run -p clankemon-tools -- help` |
| `clankemon-hook` | What the harness runs on every event. Also `clankemon-hook show`, which shows yours in a terminal |
| `clankemon-counts` | Counts people and sends crashes, if they say yes. Everything that's ever sent is in its `message.rs`. What people write and send themselves is in its `report.rs` |
| `clankemon-events` | Events, the state of each session, the plugins for each harness, the logs, and the connection between hook and program. No window code |
| `clankemon-desktop` | What the windows need from the desktop: `windows.rs`, `mac.rs` and `linux.rs`, with the same functions |
| `clankemon-svg` | Plays an animated SVG. No window code |
| `clankemon-turns` | Collects what happened in one turn, from your message to the agent's last answer. No window code |
| `server/` | The server for `clankemon-counts`, and what's needed to publish both it and the website at Cloudflare |
| `site/` | The website. `build/site.mjs` makes everything in `art/` and `music/`, and `.assetsignore` keeps `build/` off the web |
| `anime/` | How the anime on the website was made: its story, prompts, credits, and code for the look. Nothing in the program needs it |
| `hub/` | A page for reading `docs/` and commenting on it. How you answer comments is in `hub/README.md`. Nothing in the program needs it |

**Real logic is in a crate, never in a script.** What's only for making Clankemon goes into `clankemon-tools`, one module for each job. A shell script is fine when it only starts other programs, such as `scripts/check-mac.sh`. Some older scripts are still in Python and JavaScript, and move there one after the other.

A harness is a coding agent's program, such as Claude Code. Each one has a plugin in `clankemon-events`.

## Rules

- **Nothing about your work leaves the computer unless AI is on.** There are two other things: a question to GitHub once a day, in `updates.rs`, and what's in `docs/program/analytics.md`, only if somebody turned it on. Every text that's sent goes through `secrets::remove`. What's sent, and when, is in `docs/program/privacy.md`: if you change one, change the other.
- **Never put a key into the project.** Yours is in `~/.clankemon`.
- **Everybody may read a log.** What goes wrong is written with `log` from `clankemon-events`, in fixed words and numbers, never with a text, a path or a name that comes from the user, an agent or a service. An error goes through `log::why`. What a log looks like is in `docs/program/problems.md`.
- **A hook must never disturb the agent.** `clankemon-hook hook` prints nothing, always succeeds, and gives up after a second.
- **`Sessions` in `clankemon-events` decides what each session is doing,** without AI. Hooks arrive in the wrong order and don't say when the user answered, so a change there needs a test.
- **It runs on Windows, Mac and Linux with X11.** After a change to a window or the system, look at all three files in `clankemon-desktop`, and run `scripts/check-mac.sh`. What's different is in `docs/program/mac.md` and `linux.md`.
- **Nothing is ever lost, and nothing is sold.** No creature starves, no egg goes bad, no streak breaks, and no dream needs work at night or on weekends.
- **Only the maintainer publishes.** A tag `vX.Y.Z` or `vX.Y.Z-prealpha.1` makes a version. A change in `site/` on `main` updates the website, after their yes. The same goes for `server/` and the server for the counts. Only `website.yml` and `counts.yml` have a key, each for its one Worker: no other workflow may ever need a secret.
- **The docs say how it is now,** in plain, short English. No history, and no "the app": name the part.

## Finishing a change

1. **`just check` passes.** After a change in `server/` or `site/`, also `just check-server`.
2. **For anything with a window, run it** and look: `cargo run --release -p clankemon -- --demo 40` pretends, and saves nothing. Say on which system you did, and on which you couldn't.
3. **A test** for what it changes.
4. **Its page in `docs/program/` is still true.** If it turned out differently, change the page too.
5. **If people notice it,** write a line under *Unreleased* in `CHANGELOG.md`, in their words.
6. **Say what a person can try,** and how.

**After drawing something, look at it.** How is in `docs/new-creatures.md`.
