# The idea and the rules

**A clankemon is a small creature that hatches from the work you do with your AI agent.** One of them lives on your desktop and reacts to what your agent does. What you work on decides which ones you find. This page says what all the parts have in common. Each part has [its own page](program/README.md), and why we chose it like this is in [the decisions](decisions.md).

## The core ideas

1. **Your work decides what you find.** Write tests, and you find testing clankemon.
2. **You just work.** Eggs come by themselves, and hatching and growing up take one click. Daily limits make sure that working late brings almost nothing extra.
3. **Your collection is a diary.** Each one remembers when you found it, and with which kind of work.
4. **Two can have a child.** So there's always a next pair to try.
5. **Nothing is ever lost.** Nobody starves, no egg goes bad, and there are no streaks to break.
6. **It keeps you company.** Each kind moves in its own way and has its own chirp.
7. **It never gets in the way of your work.**

## A day with it

1. **In the morning,** a baby sits on your desktop, for the third day now. Your agent finishes a few turns, and it gets experience.
2. **Around eleven,** you find an egg. No other egg is maturing, so it starts right away.
3. **You just go on.** After a while, it gives a first hint: something in there is crackling.
4. **After lunch,** the baby reaches level 10. After the next finished turn, you click *Evolve*. It grows up in a pillar of light, and calls.
5. **Now it's old enough, so you put a second one next to it.** In a day or so, there may be an egg.
6. **Before you stop,** the egg is ready. You click *Hatch*, the shell cracks, and somebody new is there. All of this took you two minutes.

## What there is to find

| | How many | How you get them |
|---|---|---|
| **Starters** | 3 | You choose one on the first day. The other two turn up later |
| **Kinds that you find** | 201: four or five for each kind of work, and at least one of them is rare | [Their eggs](program/eggs.md) come while you work |
| **Children** | 182 so far | [You breed them](program/breeding.md) |

**Each of these 386 has three forms:** baby, grown up and last form.

**The other starters come later:** each day with a finished turn has a chance of 0.2% for one of their eggs. After 60 such days, it rises by 0.2 points a day until one comes. Days off don't set you back. Whoever works every weekday has all three within a year, nearly for sure.

## The 49 kinds of work

| | |
|---|---|
| **Building** | New features, new projects and prototypes, web frontends, mobile and desktop apps, command-line tools, backends and APIs, integrations with other services, libraries and packages, automation and scripts, games and graphics, hardware and embedded |
| **Fixing and improving** | Bugs, incidents, performance, refactoring and cleanup, dependencies and upgrades, porting and migrations |
| **Quality** | Testing, code review, security, logins and permissions, accessibility |
| **Everyday tools** | Git and version control, computer and environment setup, builds and project configuration, converting and processing files |
| **Running it** | CI pipelines, cloud and infrastructure, containers, releases and deployments, monitoring and logging |
| **Data and AI** | Databases, data pipelines and scraping, data analysis and charts, machine learning, AI features and prompts, agents and agent setup |
| **Thinking** | Understanding code, research and learning, architecture and technical planning |
| **Product, people and business** | Product, project management, leading people, marketing, business and finances |
| **Design and writing** | UI and visual design, technical writing, writing and presenting, translation and localization |

What each one means is in `crates/clankemon-core/data/categories.toml`. The AI model reads the same text.

**When two of them fit, this decides:**

- **Building goes by the kind of software,** such as *Backends and APIs*. *New features* is only for a feature that spans several parts.
- **Everything else goes by the kind of work,** such as *Bugs* or *Testing*, also in a backend.
- **Something's wrong with your own code?** That's *Bugs*. If a tool is broken, it's the category of the tool, such as *Containers*.

**The common ones share two of three eggs,** and the rare ones the third. If you have that one already, it's drawn once more. The creatures themselves have nothing to do with their category.

**It only sees what you do with your agent.** A talk with somebody on your team doesn't count, but preparing it with your agent does. That's a real limit for people who do much of their work elsewhere.

## What makes two of a kind different

**No clankemon is better than another.** Nothing here changes how fast it grows, or what you find:

| | |
|---|---|
| **Size and weight** | Each up to 15% more or less than normal |
| **Rare traits** | One in three has one, one in ten has two, and nobody has more |
| **Rare colors** | 1 in 15 |
| **Holo** | Only if [its dream](program/dreams.md) came true |

**Rules for a trait:**

- **You see it right away:** a thing it wears or holds, an effect, or another surface. It's drawn once and fits everybody, because every drawing has the same marked places.
- **It's never a punishment.** There's nothing to heal or repair, and no real illnesses or disabilities.
- **Opposites never meet,** such as *Giant* and *Tiny*.
- **Parents pass each one on** with a chance of 1 in 4, on top of the normal odds.

**What helps with rare colors:** one parent in rare colors doubles the odds, and two triple them. Parents that are opposites make them 1.5 times as good. After 40 eggs without one, they're three times as good.

## Two together

**How long it takes until there's an egg** depends on how well they fit:

| They are | Turns together |
|---|---|
| **Alike,** such as two musical ones | 60 |
| **Just different** | 90 |
| **Opposites,** such as gentle and warlike | 120 |

- **Two share the experience,** so each grows half as fast. That's the price.
- **If you separate them, they remember,** and go on later where they were.
- **Parents, children and siblings only become friends.**

**What hatches follows one rule: each clankemon carries two kinds, and a child gets one from each parent.** So two different kinds always have the same child, and two children can have up to four different ones, each with a chance of 25%.

**Their egg takes each of its seven parts from one of the two,** at random, and at least two from each. A clankemon passes on the egg that it came from, so after a few generations there are eggs that nobody else has.

**Breeding opens step by step, because every child is drawn:**

| Step | Who can |
|---|---|
| **1. Today** | Two with the same kind of work, and the starters with each other |
| **2.** | Two of the same group, such as *Quality*, and the starters with everybody |
| **3.** | Everybody with everybody. That's more than 20,000 pairs |

## Rules for every big moment

**Hatching, growing up, a dream and the lights out all follow these:**

- **You have to see it.** Hatching, growing up and the lights out wait for your click, for as long as it takes. A dream waits while an agent needs you, something is in full screen, or you want it to be quiet.
- **You feel it coming.** First it gathers its strength, then there's a short pause, and then it happens.
- **It's also good the 50th time.** So it's short, and has no joke that gets old.
- **It needs no new drawings.** We move, resize and color what's there, and use light.
- **It stays on your desktop.** It never cuts to something else.
- **Nothing flashes.** Fast flashing can be dangerous for some people, so a test checks it.
- **With less motion, it's a slow fade.** [More about that](program/desktop.md#less-motion)
- **It's fine for children, and when a colleague looks at your screen.**

## Rules for a dream

- **It takes days or weeks, never months,** and you can't fail.
- **Everybody can get there.** It needs the kind of work that you found it with, or something that everybody does.
- **It never needs unhealthy work:** no nights, no weekends, nothing without a break.
- **You see what it dreams of,** but not what has to happen, and there's no progress bar.
