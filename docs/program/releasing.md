# Releasing

**The maintainer makes a version with `just release 1.2.0` and pushes its tag. GitHub builds it for each system and puts it online.** This page says what happens then, how the website gets online, and why nobody else can do either.

## What happens when

| When | What runs |
|---|---|
| **A push to `main`** | [The checks](#the-checks). If `site` changed, also [the website](#the-website), and if `server` changed, [the server for the counts](#the-server-for-the-counts) |
| **A pull request** | The checks. Then, if it changes what goes into the program, Linux, Windows and the Mac, **one after the other:** if one doesn't pass, the ones after it don't start. `scripts/what-changed.sh` says which of them it's about: a change in `docs`, `site` or `server` alone starts none, and one only in `linux.rs` starts no Mac. If it changes how a version is packed, also all three files for downloading. If it changes the flake or what that depends on, also the build with Nix |
| **A tag `v1.2.0-prealpha.1`,** or `-alpha.1`, `-beta.1`, `-rc.1` | [The release](#a-release), as a prerelease. *Latest* stays as it is |
| **A tag `v1.2.0`** | The release, as *Latest* |
| ***Run workflow*** on *Website* | The website, as it is on `main` |
| ***Run workflow*** on *Release* | Only the files for downloading, for trying them. Nothing is released |

### A release

**It goes through these steps, and stops at the first one that fails:**

1. **Is it a version?** It has to be on `main`, be the one in `Cargo.toml`, and have its text in `CHANGELOG.md`.
2. **The checks.**
3. **The files,** each built and tried on its own system, first Linux, then Windows, then the Mac, with [the licenses of others](#the-licenses-of-others):

   | System | File |
   |---|---|
   | **Windows** | `Clankemon-Setup-1.2.0.exe`, an installer |
   | **Linux,** x86-64 | `Clankemon-1.2.0-linux-x86_64.tar.gz`, with `install.sh` in it. It's built on Ubuntu 22.04, so that older systems can start it too |
   | **Mac,** Apple's chips | `Clankemon-1.2.0-mac-arm64.zip`, with `Clankemon.app` in it |

4. **The page of the version,** with the files, a proof that GitHub made them from this code, and the text. GitHub adds the source code by itself.

- **The website comes before the program.** If a version does something else than [the texts about privacy](analytics.md#what-changes-with-the-address) say, put the new texts online before you push the tag.
- **The website's buttons download this version.** `just release` writes it into `site/index.html`, so the website waits for a yes too. Say yes once the files are there, or the buttons lead nowhere.
- **If something fails,** fix it and make the next version. For a problem that isn't ours, such as a service that's down, press *Re-run failed jobs*.
- **The text comes from `cargo run -p clankemon-tools -- release --notes v1.2.0`:** how finished it is, which file is for whom, and what's new from `CHANGELOG.md`. Look at it before you push the tag.

### The website

**When something in `site` changed on `main`, `website.yml` puts it online, and waits until the maintainer says yes on the page of the run.** So a text about something new belongs on `main` when people can have it. If a newer change comes before the yes, only that one waits. *Run workflow* does the same without a change. Until [there's a key](#the-key-for-the-website), it does nothing. By hand, it's `just publish-website`.

**The files from before stay online for a while.** A page that somebody opened before still loads its drawings when they scroll. So `server/website/with-old-files.sh` adds what the last five changes had in `site/art/h`, `site/music` and `site/video`.

### The server for the counts

**The first time, the maintainer published it by hand** with `just publish-counts`, because a key for only this Worker can't create it. For about two minutes after that, some requests got Cloudflare's error 1104. That goes away by itself.

**From then on, `counts.yml` does the same as for the website:** when something in `server` changed on `main`, it waits for a yes, and publishes it. It needs three things, once:

- **A key of its own,** made like [the one for the website](#the-key-for-the-website), but only for the Worker `clankemon-counts`: `gh secret set CLOUDFLARE_API_TOKEN --env counts --repo scottroemeschke/clankemon`
- **The environment `counts`,** with the same rules as `production`.
- **The variable that turns it on:** `COUNTS_DATABASE`, the newest file in `server/migrations` that the database has. `just publish-counts` says the line for it at its end.

**The addresses only change by hand too,** with `just publish-website` or `just publish-counts`. GitHub's keys can't see a domain, so on GitHub `cloudflare.config.ts` doesn't name any, and Cloudflare keeps the ones that are there.

**The database only changes by hand.** If `server/migrations` has a newer file than that variable says, the workflow stops and says so. Then it's `just publish-counts`, and its line at the end.

### The dashboard and its login

**`stats.clankemon.dev` shows the numbers, the bug reports and the wishes, and only to people on a list.** They type in their email address and get a code. The list is only at Cloudflare, because this project is public.

**Without the login, nobody sees anything.** The server asks Cloudflare if somebody came through it, and if not, it says that there's no such page. So a mistake in the settings closes it, and doesn't open it. The switch *Fake data* shows made-up numbers.

**To set it up once,** in the dashboard of Cloudflare, under *Zero Trust*:

1. **The code by email:** *Integrations*, *Identity providers*, add *One-time PIN*.
2. **The application:** *Access controls*, *Applications*, a self-hosted one for `stats.clankemon.dev`, with that way to log in and nothing else.
3. **Its only policy:** *Allow*, *Emails*, and each address by itself. Never *Everyone*, and never a whole domain.

`counts.clankemon.dev` gets no login, because the program can't log in.

### What a flood can cost

**Anybody can send to the server, so it has to be cheap when somebody sends a lot:**

| What | Where | What it stops |
|---|---|---|
| **20,000 messages a day,** of them 500 crashes | `server/src/a-day.ts` | What's written and read in the database. After that, the program tries again later |
| **200 bug reports and wishes a day,** and 3 a minute from one network | The same two files | The same for what people write, up to 64 KB each |
| **30 messages a minute** from one network | `cloudflare.config.ts` | One computer that sends too much |
| **16 KB a message, and 100 ms** | `index.ts`, `cloudflare.config.ts` | Big or slow ones |
| **A rate limiting rule for `/send`** | The domain at Cloudflare, *Security* | The same, but before it gets to the server. The free plan has one such rule |
| **A [spending limit](https://developers.cloudflare.com/workers/platform/spend-management/) for Workers** | The account at Cloudflare, *Billing* | Everything else. **It's for the whole account:** when it's reached, all Workers there stop until the next month. The website stays, because it's only files |

A million requests more than the 10 million that are included cost [$0.30](https://developers.cloudflare.com/workers/platform/pricing/).

### The checks

**One job on Linux:** format, clippy, all tests, the server's tests, and whether both Workers could be published. It keeps what it built, so it should take a few minutes, and about 20 the first time. On your computer, that's `just check` and `just check-server`.

### Why nobody else gets in

- **There are two secrets, and each can do one thing:** update the website, or update the server for the counts. They can't touch another Worker, a domain or a database, and they end after 90 days.
- **Only `website.yml` and `counts.yml` get theirs,** only from `main`, and only after the maintainer said yes. A pull request never does.
- **Everything else can only read the project.** `permissions` says so in each file, and it's the default in the settings. Only the last job of a release may write, and it runs no code by others.
- **They start with `pull_request`,** never with `pull_request_target` or `workflow_run`, which would run a stranger's code with our rights.
- **Someone from outside waits for a yes** before their pull request runs anything.
- **Each action is pinned to one exact commit,** and GitHub refuses any that isn't. Only those by GitHub and `Swatinem/rust-cache` are allowed. Dependabot says once a month if there's a newer one.
- **No text from outside gets into a command,** such as the title of a pull request or the name of a branch.

**If you change a workflow, all of that has to stay true.**

### The licenses of others

**About 400 crates by others are in each program, and Rust's own library. Most of their licenses ask that their text comes along.** So `clankemon-tools licenses` writes `THIRD-PARTY-LICENSES.txt`, 400 KB, and it's in each file for downloading. *Open the licenses*, under *Settings*, *Program*, shows it.

- **It's made for each version** and never committed, so it always fits what's in the program.
- **It stops if a license isn't fine for a program under MIT,** such as the GPL, or if a crate doesn't say its license. The checks ask for that too. Which ones are fine is the list `FINE` in the script.
- **It takes everything from the sources of the crates,** also from comments in the code. Some only say MIT, Apache or MPL and forgot the text. Then it takes the one in `crates/clankemon-tools/licenses/`.
- **Nothing has the GPL.** GPUI and its parts are under Apache 2.0, in what they say, in their files and in their code.
- **On Linux, one crate has parts under the LGPL:** `wayland-protocols-plasma`, KDE's descriptions of what its desktop can do. GPUI needs it. The LGPL allows that as long as people can build the program again with another version of it, and everybody has our whole source.
- **`symphonia`, which plays the music, is under the MPL 2.0.** That's fine as long as we don't change it and say where its source is, which the file does.
- **The two fonts are in it too:** Lilita One and Figtree, both under the SIL Open Font License. They're in `crates/clankemon/fonts/`, unchanged. A changed Lilita One would need another name.
- **Each system has its own,** because each needs other crates. `licenses --check` looks at all three.

## Making a version

**First write what's new under *Unreleased* in `CHANGELOG.md`,** for people who use it. Then:

```sh
just release 1.2.0
```

It only works on `main`, with everything committed and nothing newer at GitHub. It changes the version in `Cargo.toml`, `Cargo.lock`, `CHANGELOG.md` and `site/index.html`, commits that, and makes the tag. **It doesn't push:** it prints the line that does, and one that takes it all back. 

**To try it early,** in this order: `1.2.0-prealpha.1`, `-alpha.1`, `-beta.1`, `-rc.1`, and then `1.2.0`. You can leave out any of them, but not go back. The text stays under *Unreleased*, for the real version later. The program tells everybody about these too, with their kind in front, such as *Beta*. **Up to 0.1.0-prealpha.3, it only tells about finished versions.**

## Versions

- **What must not break:** the files in `~/.clankemon`, and the format of the drawings.
- **Patch, 1.0.1:** something works again. Nothing new, and nothing is saved differently.
- **Minor, 1.1.0:** something new, such as creatures or an agent. Everything from before still opens. Going back to an older version may not work.
- **Major, 2.0.0:** something from before doesn't open anymore, or somebody has to do something by hand. We try to never need it.
- **`-prealpha`:** it starts, and much is untested. **`-alpha`:** things are missing. **`-beta`:** everything is there, and we look for what's broken. **`-rc`:** it becomes the version if nobody finds anything.

## Setting it up

**Only the maintainer needs this, once.** Every `just cf …` uses Cloudflare's own command in the version that's in the project, so there's nothing to install.

| | What | How |
|---|---|---|
| **1** | **Log in to Cloudflare** | `just cf auth login` |
| **2** | **Create the database for the counts, in the EU.** That can't be changed later | `just cf d1 create --name clankemon-counts --jurisdiction eu`. Put the `uuid` that it says into `server/cloudflare.config.ts`, as `id` |
| **3** | **The addresses** | [Below](#the-addresses) |
| **4** | **Turn on the counts, or leave them off** | [Analytics](analytics.md#turning-it-on) has the list |
| **5** | **Set up GitHub,** with a key for the website | [Below](#github) |
| **6** | **Try it with a prerelease** | `just release 0.1.0-prealpha.1`, then the line that it prints |
| **7** | **Sentry, for crashes** | The list is in `server/README.md`. It works after the first release, because the Worker has to be there |

### The addresses

| What | Where it's written |
|---|---|
| **The project on GitHub** | `PROJECT` in `crates/clankemon/src/updates.rs`. Without it, [looking for updates](privacy.md#looking-for-updates) and the link to GitHub on *Feedback* are off. Also in `README.md`, `installing.md`, `mac.md`, `linux.md` and `site/install.md`, and as `github` and `download` in `site/index.html` |
| **The website,** `clankemon.dev` | `server/website/cloudflare.config.ts`, and the address at the top of `site/index.html` for search engines and for the picture that people see when they share it |
| **The server for the counts,** `counts.clankemon.dev`, and its dashboard, `stats.clankemon.dev` | `server/cloudflare.config.ts`. The program only gets it [once the counts are turned on](analytics.md#turning-it-on) |

**Leave Cloudflare's *Bot Fight Mode* off once the counts are on:** it can stop programs that aren't a browser, which ours is, and it has no exception for one address.

**For search engines and AI:** `site/robots.txt` lets everybody read everything, and `site/llms.txt` says in short what Clankemon is. When the website says something new, change `llms.txt` too.

### GitHub

| Where, under *Settings* | What |
|---|---|
| ***Environments*** | `production` and `counts`: *Required reviewers* is the maintainer, administrators can't go around it, and only the branch `main` gets in |
| ***Rules*,** *Rulesets*, a new one for **tags** | Target `v*`. *Restrict creations*, *updates* and *deletions*, and only the role *Repository admin* may bypass it. So nobody else can make a version, and none ever changes |
| ***Rules*,** *Rulesets*, a new one for **branches** | Target the default branch. *Restrict deletions*, *Block force pushes*, *Require a pull request* and *Require status checks*: `checks`. The role *Repository admin* may bypass it, because `just release` commits to `main` |
| ***Actions*,** *General* | *Read repository contents* as the default for workflows, and they may not approve pull requests. Only actions by GitHub and `Swatinem/rust-cache@*`, and *Require actions to be pinned to a full-length commit SHA*. For pull requests from forks: *Require approval for all external contributors* |
| ***Advanced Security*** | *Private vulnerability reporting*, which `SECURITY.md` promises, and *Secret Protection* with *Push protection* |

### The key for the website

**In Cloudflare's dashboard, under *Manage account*, *Account API tokens*, create a token from scratch:**

| What | Choose |
|---|---|
| **Scope** | *Specified Workers*, and there only `clankemon` |
| **Role** | *Editor*. It can update this Worker, and not delete it |
| **Expiration** | 90 days |

Nothing else, and no zone: the domain is connected already. **Then give it to GitHub.** The first line asks for the key, and only `website.yml` can read it afterwards. The second is only the number of the account, which isn't secret, and it turns the workflow on:

```sh
gh secret set CLOUDFLARE_API_TOKEN --env production --repo scottroemeschke/clankemon
gh variable set CLOUDFLARE_ACCOUNT_ID --repo scottroemeschke/clankemon   # just cf accounts list
```

**When it ends, make a new one the same way.** Never use the login on your computer for this: it can do everything.

## Cloudflare's command

**It's `cf`, version 1.4.0, and not `wrangler`.** It does all that we need: [files](https://developers.cloudflare.com/cf/projects/#deploy-a-static-assets-directory), D1, secrets, and [a check without an account](https://developers.cloudflare.com/cf/ci/#check-pull-requests-with-a-dry-run). `cf` still uses `wrangler` to build the server, so both are in `server/package.json`, each with an exact version.

| What | Command |
|---|---|
| **Look at the website** | `just site`, then `localhost:8791` |
| **Look at the server** | `just server`, then `localhost:8790` |
| **Check both, and publish nothing** | `just check-server` |
| **Publish only the website,** as it is here | `just publish-website` |
| **Publish both** | `just publish`. It refuses anything that isn't a version with a tag, or isn't on `main` at GitHub |
| **Anything else** | `just cf …`, such as `just cf d1 list` |
