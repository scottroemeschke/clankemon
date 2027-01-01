# Eggs

**You find eggs while you work, and they mature while you work.** When one is ready, you click *Hatch*.

![Three eggs that start out pale. Colors and patterns fade in, spikes grow, and in the end they shake and crack](../images/clankemon-egg-grows.svg)

| What | How it works | Status |
|---|---|---|
| **Finding one** | Each message that you send to an agent has a small chance. What you worked on decides which egg it is | Works. With [AI turned off](ai-model.md#with-ai-turned-off), it's a guess |
| **Your first one** | At the first start, you choose one of three babies. [More about that](first-start.md) | Works |
| **The other two of those three** | Their eggs can turn up later, very rarely: with the first finished turn of a day | Works |
| **Maturing** | Each message that you send to an agent brings your egg one step further. One egg at a time | Works |
| **Waiting** | If you find another egg while one is maturing, it waits. It only starts when it's its turn. Three can wait, and in [the window](window.md), you choose which one is next | Works |
| **Its own egg** | Each kind that isn't a child has one, so 204 in all. It hints at who's inside, and never gives it away. A child's egg is mixed from those of its parents | Works |
| **Its look comes out** | It starts pale, and gets its colors and pattern | Works |
| **Three hints** | At 25%, 50% and 75%, in a bubble and in the window | Works |
| **Hatching** | Somebody knocks from inside, it rocks, trembles and opens, and the baby cheers and chirps. All of it follows its jingle | Works |
| **An egg from two of yours** | It looks like both, needs 25 messages, and is always the next one. It doesn't take one of the three places. [More about that](breeding.md) | Works |
| **A special egg** | Once you have all of a category, one in four eggs that you find with it is from a category you haven't completed | Partly |

## Finding one

**Each message to your agent rolls the dice once.** It doesn't matter if it's a big task or a small one.

| | |
|---|---|
| **The chance** | 1 in 90 for each message |
| **For your first six eggs** | 1 in 20 |
| **No endless bad luck** | After 160 messages without an egg, the next one brings one |
| **At most** | 60 messages a day count, and you find at most 2 eggs a day and 8 in seven days |

1. **You send a message,** and the dice say yes. You don't see that yet.
2. **Your agent finishes that turn.** Now the AI model says what it was about.
3. **The egg is there,** from that category. Two of three are a common one. Those that already have [the better drawings](../new-creatures.md#refined-ones) come three times as often as the others. **You only get one again once you have all of its category.** If nothing got done, such as with "thanks", it waits for the next turn.

**What that means in a year,** in our simulation with 230 working days:

| Messages a day | The first baby grows up after | Eggs | Different kinds |
|---|---|---|---|
| 15 | About 7 working days | About 52 | About 50 |
| 50 | About 3 working days | About 151 | About 115 |
| 150 | About 1.5 working days | About 175 | About 125 |

**So working three times as much hardly helps.** And with 50 messages a day, an egg is on your desktop for about a quarter of the time. In your first days, it's a bit more often.

- **There's no limit for a month,** because the one for seven days is enough.
- **If all three places are full,** you don't find any. It doesn't tell you that yet.
- **What your agent does by itself doesn't count,** such as messages between subagents.

## How long it takes

**An egg needs 15, 25 or 40 messages,** depending on how rare its kind is. **At most 60 messages count per day,** for all eggs together.

| Your day | What happens |
|---|---|
| 15 messages | A common egg hatches |
| 40 messages | A starter's egg hatches, the slowest one |
| 60 messages | The day is full |
| 200 messages | The same as with 60 |

**When the day is full,** the window says: "That's all for today. It goes on tomorrow." The egg on your desktop doesn't say it.

## Hatching

**It takes five seconds until the baby is there, and then the baby stays for twelve.** Then it goes to [your collection](window.md).

| Second | What you see |
|---|---|
| **0.2 to 1.7** | Four knocks from inside. The egg jolts at each one, and gets its first crack |
| **1.7 to 2.6** | It rocks without a pause |
| **2.6 to 3.7** | It trembles, and light shines through the shell |
| **3.7** | **The shell breaks open,** on the big note of the jingle |
| **5** | The shell is gone, and the baby cheers |
| **7.6** | The baby chirps, where the band is nearly silent |
| **8.5** | It cheers once more, with the last chords |

- **The jingle decides these moments.**
- **Without music, it's the same scene.**
- **It waits for your click,** so that you don't miss it. A bubble with the button *Hatch* stays above the egg until you click, also after a restart. The button wobbles and hops, as if something inside wants out.
- **The bubble isn't there** while an agent needs you, something is in full screen, Windows is on "do not disturb", or you want it to be [quiet](menu-and-tray.md#quiet-for-a-while). It comes back after that.
- **The same button is in [the window](window.md#an-egg-is-ready-and-something-is-wrong),** always. It hatches on your desktop, also if an agent needs you.
- **The next egg only matures once this one has hatched.**
- **If you missed it,** [the window](window.md#a-new-one-arrived) shows you who's new, until you've looked.
- **To watch it now,** run `just clankemon --demo 40`, open the page *Demo*, click *An egg is ready to hatch*, and then *Hatch*.

## Special eggs

**What's inside comes from another category,** and always from one that you haven't completed. You notice it without a word: **it floats above a golden light.**

![Home with a special egg: it floats above a golden light, and one line says that somebody from another category is inside](../images/program-special-egg.png)

- **It's the same on your desktop and in the window,** from the first message on, and also while it waits. It goes up and down very slowly, and nothing blinks. With [less motion](desktop.md#less-motion), it stands still in the air.
- **One sentence in the window explains it:** "It's special: somebody from another category is inside." It doesn't say which category, or anything about how they look.
- **When it hatches,** it comes down to the ground, and the light that breaks out is golden. It stays around the baby for a moment.
- **After that, nothing is left of it,** because [gold only means complete](window.md#collection). An egg can only be special if you have a complete category, so gold fits here too.
- **To see one,** run `just clankemon --demo 40 --special`.
