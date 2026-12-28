# Releasing

**GitHub only checks. It publishes nothing, and has no secrets.** There's no version to download yet. This page says what the checks do, how the maintainer makes a version and publishes the website, and how both are kept safe.

## What happens when

| When | What runs |
|---|---|
| **A push to `main`** | [The checks](#the-checks) |
| **A pull request** | The checks, and the builds on a Mac and on Linux, with pictures. If it changes the flake or what that depends on, also the build with Nix |
| **A tag** | Nothing yet |

### The checks

**One job on Linux:** format, clippy, all tests, the server's tests, and whether both Workers could be published. It keeps what it built, so it should take a few minutes, and about 20 the first time. On your computer, that's `just check` and `just check-server`.

### Why nobody gets in through them

- **There's nothing to steal.** The project has no secret at GitHub, above all no token for Cloudflare. Whoever takes over a workflow only gets a computer that's deleted afterwards.
- **A workflow can only read the project,** and only what everybody can read anyway. `permissions` says so in each file, and it's the default in the settings.
- **They start with `pull_request`,** never with `pull_request_target` or `workflow_run`, which would run a stranger's code with our rights.
- **Someone from outside waits for a yes** before their pull request runs anything.
- **Each action is pinned to one exact commit,** and GitHub refuses any that isn't. Only those by GitHub and `Swatinem/rust-cache` are allowed. Dependabot says once a month if there's a newer one.
- **No text from outside gets into a command,** such as the title of a pull request or the name of a branch.

**If you change a workflow, all of that has to stay true.** Anything that needs a secret doesn't belong into it.

### The licenses of others

**About 400 crates by others are in the program for Windows, and Rust's own library. Most of their licenses ask that their text comes along.** So `clankemon-tools licenses` writes `THIRD-PARTY-LICENSES.txt`, 400 KB, and the installer puts it beside the program. *Open the licenses*, under *Settings*, *Program*, shows it.

- **It's made for each version** and never committed, so it always fits what's in the program.
- **It stops if a license isn't fine for a program under MIT,** such as the GPL, or if a crate doesn't say its license. The checks ask for that too. Which ones are fine is the list `FINE` in the script.
- **It takes everything from the sources of the crates,** also from comments in the code. Some only say MIT, Apache or MPL and forgot the text. Then it takes the one in `crates/clankemon-tools/licenses/`.
- **Nothing has the GPL.** GPUI and its parts are under Apache 2.0, in what they say, in their files and in their code.
- **`symphonia`, which plays the music, is under the MPL 2.0.** That's fine as long as we don't change it and say where its source is, which the file does.
- **It's only about Windows.** On a Mac and on Linux, people build the program themselves. If we offer a download there one day, it needs its own file.

## Making a version

**First write what's new under *Unreleased* in `CHANGELOG.md`,** for people who use it. Then:

```sh
just release 1.2.0
```

It only works on `main`, with everything committed and nothing newer at GitHub. It changes the version in `Cargo.toml`, `Cargo.lock` and `CHANGELOG.md`, commits that, and makes the tag. **It doesn't push:** it prints the line that does, and one that takes it all back. Then `just publish` puts the server and the website online.

**With `-rc.1`,** the text stays under *Unreleased*, for the real version later.

## Versions

- **What must not break:** the files in `~/.clankemon`, and the format of the drawings.
- **Patch, 1.0.1:** something works again. Nothing new, and nothing is saved differently.
- **Minor, 1.1.0:** something new, such as creatures or an agent. Everything from before still opens. Going back to an older version may not work.
- **Major, 2.0.0:** something from before doesn't open anymore, or somebody has to do something by hand. We try to never need it.
- **`-rc.1`:** to try the next version before everybody gets it.

## Setting it up

**Only the maintainer needs this, once.** Every `just cf …` uses Cloudflare's own command in the version that's in the project, so there's nothing to install.

| | What | How |
|---|---|---|
| **1** | **Log in to Cloudflare** | `just cf auth login` |
| **2** | **Create the database for the counts, in the EU.** That can't be changed later | `just cf d1 create --name clankemon-counts --jurisdiction eu`. Put the `uuid` that it says into `server/cloudflare.config.ts`, as `id` |
| **3** | **The addresses** | [Below](#the-addresses) |
| **4** | **Turn on the counts, or leave them off** | [Analytics](analytics.md#turning-it-on) has the list |
| **5** | **Set up GitHub** | [Below](#github) |
| **6** | **Try it with a prerelease** | `just release 1.0.0-rc.1`, then the line that it prints |
| **7** | **Sentry, for crashes** | The list is in `server/README.md`. It works after the first release, because the Worker has to be there |

### The addresses

| What | Where it's written |
|---|---|
| **The project on GitHub** | `PROJECT` in `crates/clankemon/src/updates.rs`. Without it, [looking for updates](privacy.md#looking-for-updates) and *Report a problem* are off. Also in `README.md`, `installing.md`, `mac.md`, `linux.md` and `site/install.md`, and as `github` and `download` in `site/index.html` |
| **The website,** `clankemon.dev` | `server/website/cloudflare.config.ts`, and the address at the top of `site/index.html` for search engines and for the picture that people see when they share it |
| **The server for the counts,** `counts.clankemon.dev` | `server/cloudflare.config.ts`. The program only gets it [once the counts are turned on](analytics.md#turning-it-on) |

**Leave Cloudflare's *Bot Fight Mode* off once the counts are on:** it can stop programs that aren't a browser, which ours is, and it has no exception for one address.

**For search engines and AI:** `site/robots.txt` lets everybody read everything, and `site/llms.txt` says in short what Clankemon is. When the website says something new, change `llms.txt` too.

### GitHub

| Where, under *Settings* | What |
|---|---|
| ***Rules*,** *Rulesets*, a new one for **tags** | Target `v*`. *Restrict creations*, *updates* and *deletions*, and only the role *Repository admin* may bypass it. So nobody else can make a version, and none ever changes |
| ***Rules*,** *Rulesets*, a new one for **branches** | Target the default branch. *Restrict deletions*, *Block force pushes*, *Require a pull request* and *Require status checks*: `checks`. The role *Repository admin* may bypass it, because `just release` commits to `main` |
| ***Actions*,** *General* | *Read repository contents* as the default for workflows, and they may not approve pull requests. Only actions by GitHub and `Swatinem/rust-cache@*`, and *Require actions to be pinned to a full-length commit SHA*. For pull requests from forks: *Require approval for all external contributors* |
| ***Advanced Security*** | *Private vulnerability reporting*, which `SECURITY.md` promises, and *Secret Protection* with *Push protection* |

### No token for Cloudflare

**The maintainer publishes from their own computer, with `just publish`,** after `just cf auth login`. So the login never leaves it. A token at GitHub would save one command, but then everything that runs in a release could reach the Cloudflare account.

## Cloudflare's command

**It's `cf`, version 1.4.0, and not `wrangler`.** It does all that we need: [files](https://developers.cloudflare.com/cf/projects/#deploy-a-static-assets-directory), D1, secrets, and [a check without an account](https://developers.cloudflare.com/cf/ci/#check-pull-requests-with-a-dry-run). `cf` still uses `wrangler` to build the server, so both are in `server/package.json`, each with an exact version.

| What | Command |
|---|---|
| **Look at the website** | `just site`, then `localhost:8791` |
| **Look at the server** | `just server`, then `localhost:8790` |
| **Check both, and publish nothing** | `just check-server` |
| **Publish both** | `just publish`. It refuses anything that isn't a version with a tag, or isn't on `main` at GitHub |
| **Anything else** | `just cf …`, such as `just cf d1 list` |
