# Analytics and crash reports

**Usage statistics and crash reports are off by default. If you turn them on, Clankemon sends one short message a week, and one after each crash.** They go to a small server of our own, which counts them, and hands crashes on to Sentry. It never says who you are.

**The server is online since December 29, 2026.** A version without its address asks nobody, counts nothing, and has no switch. [What turning it on took](#turning-it-on) is below.

**What you write on the page *Feedback* is something else:** a bug report or a feature request, which only goes out when you press the button. [What's in it](privacy.md#bug-reports-and-feature-requests)

## What we want to know

**Eight questions. What answers none of them isn't sent.**

| Question | What answers it |
|---|---|
| **How many people use it each week?** | `started` and `week`, counted |
| **How many still do after a week, and after a month?** | `week`, by the week they started in |
| **Do they get going after the first start?** | `started` says if an agent is connected. `first-egg` says that it works |
| **Which agents, and which systems?** | `week` |
| **How often does it crash, and where?** | `crash`, and `week` for crashes that left no trace |
| **Do eggs come at the right speed?** The numbers are ours, and nobody has tested them | `week` |
| **Who uses an AI model, and which way?** | `week` |
| **Do updates reach people, and who builds it themselves?** | `week` |

**What we still won't know:** how many people close the window before that step, and how many said no. GitHub counts the downloads, so the dashboard shows both next to each other. That's only a hint, because an update is a download too. And we never learn who turned it off later, because not even that is sent. All our numbers are too low.

## Everything that's sent

**Four messages, and this is the whole list:**

| Message | When | What's in it |
|---|---|---|
| **`started`** | Once, right after you turned it on | If an agent is connected, and the way you use AI |
| **`first-egg`** | Once, when your first egg hatches | Nothing more |
| **`week`** | Once in each later week, when your agent first works | The week you started in. Since the last message: which agents worked, how many eggs hatched (0, 1–2, 3–5, or more), and how often it was gone without a goodbye. The way you use AI |
| **`crash`** | At the next start, at most three a day | [The crash report](#crash-reports) |
| **Every message** | | Which message it is, the version, if it's a download or built from source, the system (`windows-11`, `macos-26`, `linux-gnome`), and a random number for this one message, so that it isn't counted twice |

*The way you use AI* is one of four words: OpenRouter, your own computer, another address, or off. The address and the model aren't sent.

This is a whole message:

```json
{"message": "week", "once": "c81d4e2ef0a94b6e8a7f3d5b1c60e29a", "version": "1.0.0", "build": "source", "system": "linux-gnome",
 "started_in": "2026-W52", "agents": ["claude-code", "codex"], "eggs": "3-5", "ended_badly": 0, "ai": "off"}
```

**Never sent:**

- Your messages, your code, and what your agent says
- Names of files, folders, projects, branches and commands
- Keys, and which AI model you use
- Names of people, your computer's name, your user name, your email address
- What you work on: no category of an egg, no dream, and not which clankemon you have

**Nothing else can get in, because it's checked twice.** Almost every value is a word from a fixed list or a number. The program checks each message right before it goes out, and the server refuses any field that it doesn't know. A test sends made-up keys, paths, names and prompts through the whole program, and looks at every byte that comes out.

**What our server keeps:** the message and the week it came in. It looks at your IP address for a moment, to slow down whoever sends too much, and doesn't save it. It also counts how many messages came today from everybody together, and stops when it's far too many. After three months at the latest, single messages are deleted, and only the sums stay. Cloudflare can [restore an older state of the database](https://developers.cloudflare.com/d1/reference/time-travel/) for 30 more days, and that can't be turned off.

### Why nobody gets a number

**The program itself knows when you started, and says so once a week.** That's enough to see who stays. So we can't connect two of your messages, even if we wanted to.

**What it costs us:** we can't delete *your* messages if you ask, because we don't know which ones they are.

## The step in the first start

**In the fourth step, *Preferences*, below the two switches for your desktop:**

![The step Preferences: two switches for your desktop, the activity history, and below them "Share anonymous statistics and crash reports" with a switch that's off, what is shared, what is never shared, and a link that shows the exact data](../images/program-counting.png)

- **The switch is off, and nothing is sent before you turn it on and press *Next*.** Closing the window means no.
- ***Show the exact data*** shows every message, with your values.
- **Whoever has never seen the step is asked once,** with one quiet line on *Home*. That's so if you close the first start earlier. Once you've opened it, nobody asks again.
- **Later,** there's a switch in [the settings](setup.md#the-tab-program), under *Program*. *Show what was sent* shows `~/.clankemon/sent.jsonl`. Each message is written there **before** it's sent. If that doesn't work, it isn't sent.
- **Turning it off counts at once,** and deletes what's still waiting. Not even "turned off" is sent.
- **If a message gets a new field later,** it asks again. Until you turn that on, the new field stays at home, and the old message goes on.

![The settings: "Share anonymous statistics and crash reports" with a switch that's off, and a link that shows the exact data](../images/program-counting-settings.png)

### When it never sends

| When | What happens |
|---|---|
| **`DO_NOT_TRACK=1`** or `true` | It's off, the first start doesn't ask, and the switch says why. A program from the start menu doesn't see what's only set in a terminal. So `clankemon-hook` tells it, and it remembers that for a week after your agent last worked there |
| **`--demo`,** a debug build, tests | Never, and there's no switch |
| **Built with `--no-default-features`** | The code isn't in there. The question and the switch are gone |
| **No address for the server** | The same as in the demo. That's so in every version from before the server was online |
| **No internet, or our server is gone** | You notice nothing. It waits at least 10 minutes, then 20, and so on up to 12 hours. After that, it tries again when your agent works or an egg hatches, and always at the next start. A week that's over isn't sent later |

## Crash reports

**It sends what [the log](problems.md#the-logs) already has:** the place, such as `crates/clankemon/src/game.rs:308`, the part of the program, the reason, and up to 30 functions that led there, with their lines.

- **All of these are names from our code and our libraries.** They're the same for everybody.
- **The reason is only there if it's always the same text.** Any other could have a part of your message in it.
- **Folders are cut off,** so nobody sees your user name.
- **A download knows the names,** because `clankemon.pdb` is next to it. So does whatever you build yourself on a Mac, on Linux, and in the project's folder on Windows. With `cargo install` on Windows, there's only the place.

**A crash outside of our code,** such as in the graphics driver, leaves no such list. We only know that it was gone without a goodbye, and `week` counts that. An update isn't one. Turning off the computer or signing out shouldn't be one either, because Windows tells the program before. That's only read in GPUI's code, and nobody has tried it.

**To see more, we'd need a memory dump, and there's none.** [Sentry says itself](https://docs.sentry.io/platforms/rust/native-crash-reporting/) that dumps can have paths and passwords in them. Here, they could have your messages.

### How a crash gets to Sentry

**The program only knows our server, and our server writes the event for Sentry itself.** So there's no code of Sentry in the program, its address isn't in the open code, and Sentry never sees an IP address.

- **Without Sentry, crashes wait on our server,** for up to three months. Once it has the address of a project, they're handed over within a few hours. The same goes for a day when Sentry can't be reached.
- **The same crash is one issue,** also when its line moves in the next version: Sentry compares the functions. Without functions, it's the place and the reason.
- **Each version is a release there.** So a crash that you've resolved is opened again if a newer version still has it.
- **At most 100 of the same place in a week go to Sentry.** All of them are counted. The free plan takes 5,000 a month.

## Cloudflare's features

**A Worker, a database, and a clock. That's enough.** From [Cloudflare's docs](https://developers.cloudflare.com/workers/), on December 26, 2026:

| Feature | Used? | Why |
|---|---|---|
| **[D1](https://developers.cloudflare.com/d1/)** | Yes | Keeps the messages and the sums. The data [stays in the EU](https://developers.cloudflare.com/d1/configuration/data-location/) because we say so when we create it |
| **[Rate Limiting](https://developers.cloudflare.com/workers/runtime-apis/bindings/rate-limit/)** | Yes | Slows down whoever sends more than about 30 messages a minute. Cloudflare counts on each of its machines and with a delay, so more get through. It's a line in the settings, and saves no address |
| **[Access](https://developers.cloudflare.com/cloudflare-one/access-controls/)** | Yes, for the dashboard | Only the maintainers see it, after a code by email. Sending needs no login |
| **[Cron triggers](https://developers.cloudflare.com/workers/configuration/cron-triggers/)** | Yes, every hour | Counts the sums, tries Sentry again, and deletes what's too old |
| **[Workers Logs](https://developers.cloudflare.com/workers/observability/logs/workers-logs/)** | Only our own lines | They say if something breaks. The ones about each request are off, because they'd have IP addresses |
| **[Analytics Engine](https://developers.cloudflare.com/analytics/analytics-engine/limits/)** | No | It forgets everything after three months, and we want the sums for longer. It can't tell if a message comes twice, and we'd still need D1 for the crashes |
| **[Queues](https://developers.cloudflare.com/queues/platform/pricing/)** | No | It would try Sentry again for us. But a crash is in the database anyway, and the clock does that with a few lines |
| **[Flagship](https://developers.cloudflare.com/flagship/)** | No | It turns features on and off without a new version, and is still [a public beta](https://developers.cloudflare.com/changelog/post/2026-05-26-public-beta/) without a price. We have nothing to turn on slowly. To stop a message, we delete it from the server's list. To slow down sending, we change the limit. Both take seconds, and no new version of the program |

**What it costs:** nothing on top of Cloudflare's paid plan. With 100,000 people a week, it would be about 500,000 requests a month, and [10 million are included](https://developers.cloudflare.com/workers/platform/pricing/).

**Anybody can send us false numbers,** because the address is in the open code. That's so with every tool here. We can only make it slow, and [keep it from costing much](releasing.md#what-a-flood-can-cost).

## Turning it on

**The maintainer does this, in this order.** The exact commands are in [Releasing](releasing.md#setting-it-up) and `server/README.md`. Until step 3, nothing changes for anybody.

| | Step | What to know |
|---|---|---|
| **1** | **Say who's responsible,** with a name and a way to reach them | [The law wants it](#what-the-law-says), on a page of the website |
| **2** | **Create the database** | One command. It has to be in the EU from the start. `just publish` brings the Worker |
| **3** | **Write the address into the program** | `ADDRESS` in `crates/clankemon-counts/src/lib.rs`. A test then fails until [the texts below](#what-changes-with-the-address) are changed |
| **4** | **Publish the website with the new texts, then the release** | In this order. The other way around, the page would say something wrong for a while |
| **5** | **Sentry, for crashes** | Create a project in the EU, and give its address to the Worker. One command |

**To stop everything again:** two commands, also in `server/README.md`. The programs out there notice nothing.

## What changes with the address

**With a server, *Preferences* in the first start also asks about statistics, and the settings have one more switch.** They appear by themselves. *Preferences* is there either way.

**These texts were changed by hand, together with the address.** If the address is ever taken out again, they have to go back:

| Where | Without a server | With one |
|---|---|---|
| **`site/index.html`** | **We have no server.** The program doesn't count users or report crashes. | **Usage statistics and crash reports:** anonymous, and off by default. *With a link to `site/privacy.html`* |
| **`site/index.html`** | This page loads nothing from other servers, and counts nobody. | **This website:** no cookies, no tracking. *The sentence about GitHub stays* |
| **`site/llms.txt`** | **We have no server.** The program doesn't count users or report crashes. | **Usage statistics and crash reports are off by default.** *With the address of the page about privacy* |
| **[Privacy](privacy.md),** at the top | We don't have a server, so we never see anything. | Usage statistics and crash reports are off by default. If you turn them on, we get [a short message once a week and after a crash](analytics.md). |
| **[Privacy](privacy.md),** *Nothing else* | It doesn't count users, doesn't report crashes, and only asks GitHub […] | Usage statistics and crash reports are [off unless you turn them on](analytics.md). It asks GitHub […] |
| **`AGENTS.md`** | The only other thing is a question to GitHub once a day | *Also what's in `docs/program/analytics.md`* |

**[The first start](first-start.md) and [the window](window.md#the-first-start)** ask in *Preferences*, their fourth step, and [the settings](setup.md#the-tab-program) have a switch.

## Why not somebody else's server for the counts

**PostHog would have been the best of the others.** It's free up to 1 million events a month and has charts. But it's another company, its package adds about 5 MB, and we'd have to say all of that in the first start. Our own is about 400 lines that everybody can read.

**Sentry only gets crashes,** because that part is hard: grouping, assigning, resolving, and noticing when one comes back.

## What the law says

**In the EU, a switch that's already on isn't consent.** That's no legal advice, but these are clear:

- **[The GDPR](https://gdpr-info.eu/recitals/no-32/):** "Silence, pre-ticked boxes or inactivity should not therefore constitute consent." [The highest court](https://curia.europa.eu/jcms/upload/docs/application/pdf/2019-10/cp190125en.pdf) said the same about cookies in 2019.
- **It also counts without a name or a number.** The rule about cookies [covers software that sends something from your computer](https://www.edpb.europa.eu/system/files/2024-10/edpb_guidelines_202302_technical_scope_art_53_eprivacydirective_v2_en_0.pdf) (point 33).
- **France makes an exception** for [simple counting](https://www.cnil.fr/en/sheet-ndeg16-use-analytics-your-websites-and-applications), if you say so, people can turn it off, and a few more conditions are met. Other countries can see it differently.
- **It may get easier.** In October 2026, the EU's governments [agreed that they want such an exception for everybody](https://arktis.so/learning-hub/eu-digital-omnibus-cookies). The Parliament hasn't decided yet, so it isn't a law.

**That's why the switch is off at first.** We do the same everywhere, because then nobody has to find out where somebody lives.

**The website needs a page that says who's responsible,** with a name and a way to reach them. That's `site/privacy.html`. It names Sentry, because Sentry gets the crashes.

## What developers say

| Who | What they did | What happened |
|---|---|---|
| **[Go](https://research.swtch.com/telemetry-opt-in)** | Planned it on, in 2023 | Hundreds of answers against it. Now [it's off until you turn it on](https://telemetry.go.dev/privacy), and the numbers are public |
| **[Audacity](https://techradar.com/news/audacity-reverses-opt-in-telemetry-plans-following-user-revolt)** | Planned it off at first, but through Google and Yandex, in 2021 | Thousands against it. They dropped it |
| **[GitHub's command line](https://www.theregister.com/2026/04/22/github_opts_all_cli_users/)** | On, since April 2026 | Criticized for being on, for saying it quietly, and for an unclear list |
| **[Homebrew](https://docs.brew.sh/Analytics)** | On. It says so before it sends anything | Still there. In 2023, it [moved from Google to a server in the EU](https://brew.sh/2023/07/20/homebrew-4.1.0) |
| **[Next.js](https://nextjs.org/telemetry), [.NET](https://learn.microsoft.com/en-us/dotnet/core/tools/telemetry)** | On, with a variable that turns it off | Still there |
| **[VS Code](https://code.visualstudio.com/docs/configure/telemetry)** | On, and it shows you every event | Still there. [VSCodium](https://github.com/VSCodium/vscodium) exists to build it without that |

**What we take from it:** big companies get away with it, and small projects have to be careful. What made people angry was finding out later, a company in between, and a list that wasn't clear. This avoids all three. But Clankemon reads along with somebody's agent, so expect a few loud comments anyway.
