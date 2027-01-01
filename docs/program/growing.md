# Growing up

**Each clankemon has three forms: a baby, a grown-up, and a last form.** It changes in a pillar of light, right on your desktop.

![Eight moments: Lugg turns white, shrinks to a point, the point becomes a pillar of light, and Lugger lands out of it and laughs](../images/clankemon-growing.png)

| What | How it works | Status |
|---|---|---|
| **Experience** | For [what gets done](#experience), never for tokens or hours | Works |
| **Who gets it** | Only the active one, so the one on your desktop. Nobody in your collection learns or grows | Works |
| **When it grows** | At level 10 and level 25, with the next turn that your agent finishes | Works |
| **The scene** | Ten seconds, with its jingle. You can't stop it | Works |
| **Its form** | Right click, *Evolution*: baby, evolved or final form. What it hasn't reached is greyed out | Works |
| **A sound** | Once it has landed and has its colors, it plays [the chirp of its new form](talking.md), if it has one. The music gets quieter under it | Works |
| **Less motion** | One form fades into the other, without any light. It's over on the big note of the jingle. [When that's so](desktop.md#less-motion) | Built. We saw the fading between two poses on Windows, but not this one |

## A new level

**It's a small moment: one happy hop with its little stars, and a bubble that says "Level 7!".** There's no music and no chirp.

- **In a terminal,** it hops too, and "Level 7!" stands where its name is, for five seconds.
- **While you see an egg instead of it,** the egg hops, and the bubble has a name: "Lugg is level 7!". It's the same if two are on your desktop.
- **It waits** while an agent needs you, a bubble is there, or something bigger happens. If it reached two levels until then, you only see the last one.
- **While you want it to be [quiet](menu-and-tray.md#quiet-for-a-while), it never comes,** also not later.
- **Level 10 and 25 have no such moment,** because it can evolve with the next turn.
- **How often:** a few times on the first day, later about once a day, and after level 20 about every two days, however high it is. That's with 50 turns a day.
- **To watch it now,** run `just clankemon --level-up`, or click *It reaches a new level* on the page *Demo*.

## Experience

| What | How much | At most per day |
|---|---|---|
| **Your first finished turn of the day** | 20 | Once |
| **A finished turn** | 1.6 | 60. After that, 0.4 each |
| **A stubborn problem solved,** after three failures | 25 | 3 |
| **A closed ticket** | 20 | 3 |
| **A break** of 15 minutes to 4 hours | 10 | 4 |

**How long the first baby takes until it grows up,** in our simulation:

| Turns a day | Working days |
|---|---|
| 15 | About 7 |
| 50 | About 3 |
| 150 | About 1.5 |

**With 50 turns a day, level 25 takes almost four weeks,** if the same one stays on your desktop.

## Its appearance

**You choose which form it shows, and it's remembered for each clankemon.** A grown-up can look like a baby for as long as you want. It keeps its level and goes on learning.

**When it grows again, it shows its new form.** You can change that back.

## Good to know

- **It also learns while you see an egg** instead of it. It's still the active one.
- **It waits for your click on *Evolve*,** in a bubble on your desktop, on *Home* or on its page. The button charges up with light until you click. Until then, it goes on learning. When the bubble isn't there, it's the same as for [an egg](eggs.md#hatching).
- **If you swap it before it has grown,** it waits in your collection. You can click *Evolve* when it's back on your desktop.
- **Nothing flashes.** A test checks that.
- **After level 25,** levels go on, up to level 9999. Each needs the same experience, 250, so with 50 turns a day there's a new one about every two days. The bar then shows how far the next level is. It doesn't get another form.
- **To watch it now,** run `just clankemon --demo 40`, open the page *Demo*, click *It can evolve*, and then *Evolve*.
