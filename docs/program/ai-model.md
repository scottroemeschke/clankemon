# The AI model

**An AI model finds out what you worked on, and that decides which eggs you find.** It only answers questions. The one thing that it can write is a sentence for your [activity history](activity.md), if you turn that on. You bring your own, or turn AI off. Then it guesses.

![The settings for the AI model: four ways to choose from, a key, one model, what it has cost, and a limit](../images/program-ai.png)

| Way | What you enter | Status |
|---|---|---|
| **OpenRouter** | Your key. The model is already filled in | Works |
| **On this computer** | The model. The address is already filled in, with the one of Ollama: `http://localhost:11434/v1` | Works. We haven't tried it with a model on a real computer yet |
| **A different URL** | Address, model, and a key if it needs one | Works |
| **Off** | Nothing. A few lines say [what you miss, and what still works](#with-ai-turned-off) | Works |

**OpenRouter is chosen at first, but nothing is sent before there's a key.** *Test it* asks a small question, and says if it worked or what's wrong. Your key is [encrypted](privacy.md#your-keys).

***Paste* takes the key from your clipboard,** and tests it right away with OpenRouter. If there's something else in the clipboard, it says so and sends nothing.

## When it's asked

**For most eggs, that's two questions.** While nobody needs an answer, nothing is sent.

| When | What it's asked |
|---|---|
| **You found an egg** | Which of the 49 categories was this turn about, and did something get done? If nothing got done, it asks again after the next turn |
| **The egg is there** | Is this work delicate? Then the folder isn't saved |
| **The active one dreams of a certain kind of work** | Which category was this turn about? After each turn, until [the dream](dreams.md) comes true |
| **It levels up, evolves, hatches or finds an egg, and you chose *AI summaries*** | [What did you get done?](activity.md#what-the-ai-model-gets) In one sentence |

**The last one is the biggest part.** 382 of the 386 dreams need the category. A baby has no dream yet, and one whose dream came true doesn't need it anymore.

## With AI turned off

**When you choose *Off*, the window says what that means,** in the settings and at the first start:

- **What you miss:** eggs that fit your work, some of the progress of dreams about a kind of work, and where an egg is from.
- **What still works:** everything else.

| | AI off | AI on |
|---|---|---|
| It moves, and shows when an agent needs you | Yes | Yes |
| Experience, levels and growing up | The same | The same |
| **How many eggs you find** | The same | The same |
| **Which eggs you find** | A guess | The ones that fit your work |
| What an egg says about where it's from | The day | Also the kind of work, and the folder if it isn't delicate |
| Dreams about a kind of work | By the guess | Yes |

**It guesses by looking for words.** "Docker" means containers, and `.test.ts` means testing. What you wrote counts twice as much as what the agent answered. It also looks at the files and commands. If no word fits, or two kinds of work are nearly as likely, any kind of egg can turn up.

**It's right about 6 times out of 10.** Of 230 invented turns that nobody had tuned it with, 143 were right, 45 wrong and 42 unknown. That's why such an egg never says what you found it with.

**It also guesses when the AI model doesn't answer,** or when you've reached your limit. So you never go without eggs for a week because of a wrong key.

**When it's off, it stays off.** It doesn't ask you again to turn it on.

## Which model

**Ours is Clef Flash by Cloudflare, and there's only one.** It's open source. With OpenRouter, you can choose another one from a list. You type a few letters, and it shows what fits:

- **The list only has models that decide.** You can also enter one that writes in [a file](setup.md), `ai.toml`. It's asked in another way then.
- **Each one shows its price.** Next to the list, you see what a month would cost with your choice.
- **It only lists services that keep nothing.** You can change that in the same file.
- ***Use the default*** goes back to Clef Flash.
- **When ours changes, you keep the one you have** until you click that.

**Jev by TypeSafe is right more often,** and it's in the list too. We asked both the same questions about invented turns, on December 26, 2026:

| Model | 120 turns that we knew well | 120 that chose between three versions | 60 that nobody had tuned with | Ten agents, 40 hours a week, for a year |
|---|---|---|---|---|
| **Clef Flash** | 115 | 96 | 52 | Less than $9 |
| **Jev 1.16** | 119 | 105 | 59 | Less than $10, from January 1, 2027 |

- **The first number looks better than it is,** because the questions were written with these turns. The other two are closer to real work: right in about 8 of 10 with Clef Flash, and 9 of 10 with Jev.
- **Clef Flash mixes up the topic and the work.** A question about OAuth counts as logins, not as learning. A bug in a game counts as a bug.
- **It gets the turn as plain text,** and not as JSON. It's much surer then if something got done.
- **Longer meanings for the categories didn't help.** They were better with the turns we tuned with, and not with new ones.

## What it costs

**A few cents a year for the eggs, and about 7 cents a month while a grown-up dreams.** We measured about 1,800 tokens for each question, and [a million costs $0.038](https://openrouter.ai/cloudflare/clef-flash) with Clef Flash.

| Who's on your desktop | One agent, 40 hours a week | Five at once | Twenty at once |
|---|---|---|---|
| **A baby, or a holo** | About 1 cent a month | The same | The same |
| **A grown-up that still dreams** | About 7 cents a month | About 36 cents | About $1.40. The first limit is $1, so it guesses for the rest of the month |

That's with six finished turns an hour for each agent, and short messages. With very long ones, it can be up to three times as much. More agents don't find more eggs, because [there's a limit for a day and a week](eggs.md#finding-one).

- **Ten agents at once, 40 hours a week, for a whole year: less than $9.** That's about 125,000 questions, and only if a grown-up dreams all year.
- **Subagents cost nothing.** It only asks about your own turns, however many subagents work on them.
- **You see what it has cost** today, this week, this month and this year. That's only in the settings, not in the first start.
- **You set a limit,** per day, week, month or year. It's $1 a month at first. After that, it guesses until the next one starts. *What happens if I hit the limit?* says so.
- **Not every service says what a request cost.** OpenRouter does. With others, it may count nothing, and then the limit is never reached. The answer to *What happens if I hit the limit?* says so.

## When it doesn't answer

**It's asked one question at a time,** and nobody waits long for a service that doesn't work:

| What | How it works |
|---|---|
| **No answer** | It's asked again after 5, 15 and 45 seconds. Then there's a pause |
| **It's too busy, the key is wrong, or there's no money left** | There's a pause right away |
| **The pause** | A minute at first, then 2, 4, 8 and 16, and at most 30. If the service says how long it wants to be left alone, that counts. Until it's over, it guesses right away, [as with AI turned off](#with-ai-turned-off) |
| **After the pause** | One question tests if it works again. If it doesn't, the next pause is twice as long |
| **You change the service or the key, or *Test it* works** | The pause ends at once |

**At most eight questions wait,** and none for more than 5 minutes. One for an egg goes before one for a dream. A turn that's left out still counts, but not for a dream about a kind of work.

- **An egg is never lost, and never given twice.** It waits until one of the turns says what's inside. Only when no other turn in line can do that, it's guessed.
- **It doesn't ask what nobody needs anymore.** If five turns end at once and the first one opens the egg, the others are only asked about for a dream.
- **Your limit is checked right before each question,** also for those that already wait.
- **At most 20 questions a minute and 300 an hour,** so a script that starts hundreds of agents doesn't cost much. Twenty agents need about 120 an hour. [The log](problems.md#the-logs) says when that's reached.
