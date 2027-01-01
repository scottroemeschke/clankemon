# Breeding

**You put two grown-ups on your desktop, and after enough time together, there's an egg.**

![The lights go out, a saxophone plays, and when they're back on, there's an egg](../images/clankemon-lights.svg)

| What | How it works | Status |
|---|---|---|
| **Who can** | Two grown-ups of the same category, or two starters. The page *Breeding* in [the window](window.md) shows you who fits | Works |
| **Two on your desktop** | They stand next to each other, and look at each other now and then. The better they know each other, the closer they stand | Works |
| **One answers the other** | Every 4 to 8 minutes, they [call](talking.md) in turns, 3 or 4 times in all. The one that calls leans over | Works |
| **Lights out** | After enough time together, you click *Breed*. It gets dark around them, and then there's an egg | Works |
| **The music** | One of [five tunes](#the-music). The egg is there on its big note | Works |
| **The mixed egg** | Each of its seven parts comes from one of the two. It's always the next one to mature, and hatches like [any other](eggs.md) | Works |
| **The child** | It has its own drawings, its own name and its own hints. You can name it, put it on your desktop, and it grows. In the collection, it's under *Their children* | Works |
| **Drawings of the children** | All 182 that we planned. Everybody can have a child with at least one other | Works |

**To watch it now,** run `just clankemon --lights-out`, which needs no click. Or run `just clankemon --demo 40`, open the page *Demo*, click *Two are ready to breed*, and then *Breed*.

## The ranks

**Each couple has five ranks of its own, from the day they meet to the day there's an egg.** Luggernaut and Purrleviathan start as *Oddly Magnetic* and end as *Polar Soulmates*. A rank that they haven't reached yet is *???*.

- **They're all in `crates/clankemon-core/data/romance.toml`,** with the rules at the top: always the same five steps, at least two about these two, a tease and never mean, for all ages, and 28 letters at most.
- **Claude wrote them.** For a new couple, give it these rules, what both of them are, and three couples as examples. A test says which couples still need some.
- **Hybrids, and couples whose child isn't drawn yet,** have five general ones, from *Awkward Eye Contact* to *Insufferable Together*.

## Two on your desktop

- **The first one never moves for the second one.** The second one stands to its left, or to its right if there's no room.
- **You drag both together.** A right click opens the menu of the one that you clicked.
- **Bubbles and signs belong to the first one.** The second one doesn't react to your agents, so two aren't busier than one.
- **While an egg matures, you only see the egg,** as always. If you'd rather see the two, choose *Always* in [the menu](menu-and-tray.md).
- **If you separate them,** the first one stays.
- **If one has no chirp yet, or chirps are off,** nobody waits for it, and it doesn't move for it either.
- **They don't call** while an agent needs you or is stuck, while they sleep, or while there's a bubble.

## Lights out

**It takes 11.4 seconds,** and starts when you click *Breed*: in a bubble on your desktop, on *Home* or on the page *Breeding*. The button beats like a heart. When the bubble isn't there, it's the same as for [an egg](eggs.md#hatching).

| Seconds | What you see |
|---|---|
| **0 to 1.5** | They look at each other and come closer |
| **1.5 to 2.3** | It gets dark around the two. The rest of your screen stays as it is. At 2, the music starts |
| **2.3 to about 6.4** | Only the dark |
| **About 6.4** | The big note of the tune. The light starts to come back, with one flicker. There's an egg, and both look away |
| **Until 11.4** | 1.1 seconds later, it's bright. 3.5 seconds after the egg came, they turn back. At 11.4, the music is over, and the egg goes where eggs wait |

**The egg comes at another moment for each tune,** between second 5.8 and 6.5, because the big note is somewhere else in each one.

- **Clicks go through the dark** to whatever is behind it.
- **If you quit before the egg is there,** it all comes again at the next start.

### The music

**One of five tunes plays: two with a saxophone, and one each with a clarinet, a trumpet and a trombone.**

- **Never the same one twice in a row.** All five come once before any comes again.
- **Each one is cut to 9.4 seconds,** and all are equally loud.
- **It follows [the switches and the volume for music](talking.md#what-you-can-turn-off),** and stops when the scene does.

## Who can have a child

**At the start, two of the same category, and the starters with each other.** Then it opens step by step, until everybody can.

- **Only pairs whose child is drawn can have an egg.** All others only become friends.
- **Each of the 204 kinds has somebody for a child.** 133 of them even have two or three. Of the 317 pairs in the first step, 182 have their child. The other 135 stay friends, most of them because one of the two came later, as the fourth in its category.
- **It's the first step now:** the same category, and the starters.
