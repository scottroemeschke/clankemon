# Activity history

**It shows what you were working on when you found an egg, leveled up or evolved.** It's off until you turn it on, in the last step of the first start or in *Settings*, *Program*.

| Choice | What you see | What leaves your computer |
|---|---|---|
| **Off** | Nothing, and nothing is saved | Nothing |
| **Basic** | The name of the session, its folder, the day and the time | Nothing |
| **AI summaries** | The same, and one sentence from an AI model: "Fixed the login redirect and added tests for expired sessions." | [A short part of those turns](#what-the-ai-model-gets) |

**You find it on [the page of a clankemon](creature-page.md), under *Activity*,** with the newest first. You can select and copy all of it.

## What's in an entry

| Entry | What it's about |
|---|---|
| **Egg found**, **Hatched**, **Dream completed** | The last turn before it |
| **Level 12** | Every session since level 11. *Details* lists them, with the number of turns in each |
| **Evolved**, **Final form** | Every session since it hatched, or since the last form |

- **It only knows what happened while it was on.** Older levels have no entry.
- **An entry keeps at most 8 sessions,** the ones with the most turns.
- **An egg has its entry from the day that you found it.** You see it once it has hatched.

## Where the names are from

| Agent | The name of a session |
|---|---|
| **Claude Code**, also in the desktop app | The one that you gave it with `/rename`. Without that, the one that Claude Code made up |
| **All others** | The first 60 characters of your first message, without anything that looks like a key |

**After a restart of Clankemon,** that's the first message since then.

## What the AI model gets

**One question for each entry, and only with *AI summaries*:**

- **For a level:** up to 12 turns since the last one. From each, your last two messages with at most 300 characters each, and the agent's answer with at most 400.
- **For an egg, a hatching or a dream:** only the last turn.
- **For a new form:** the sentences of the levels before it, and none of your messages.
- **Keys, passwords and email addresses are taken out first,** as [everywhere](privacy.md#whats-taken-out-first).

**With OpenRouter, that's DeepSeek V4.1 Flash,** because Clef Flash can't write. You can choose another one in `ai.toml`, with `writes = "..."` under `[openrouter]`. Only services that keep nothing are used, unless you allowed others there. With a model on your own computer, it's that one.

**It counts toward your limit.** Without a model, over the limit, or if it doesn't answer, the entry stays without a sentence. The eggs don't notice that.

## What's saved

**The entries are in `clankemon.json`, with your clankemon.** The turns themselves are only kept in memory, and only the last 40, until you quit.

- **Turning it off** stops new entries. The old ones stay.
- ***Delete history*** removes all of them. The copies of the last three days still have them until they're replaced.
- **Folders on the blacklist** never show up.
- **It isn't on the card** that you copy, not in the logs, and not in [the statistics](analytics.md).
