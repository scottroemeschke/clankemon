# Decisions

**What we chose, what we didn't, and why.** How each part works today is in [the program, part by part](program/README.md). If you want to change one of these, open an issue first.

## What it is

| What | Instead of | Why |
|---|---|---|
| **It only watches** | Talking back to the agent, or letting the agent control it | People have to trust that it can't make their agent worse. It also works with every agent this way |
| **It's useful without AI:** you always see which agent needs you | AI for everything | The agent tells us directly when it waits. Nobody needs a model for that |
| **Experience for what gets done** | Points for tokens or hours, and leaderboards | Otherwise, the best player is the one who wastes the most |
| **Nothing is ever lost** | Hunger, streaks, eggs that go bad | You can ignore it for a week, and it's happy to see you |
| **We never sell eggs, odds or faster hatching** | Earning money with them | That would be gambling |

## Eggs, growing and breeding

| What | Instead of | Why |
|---|---|---|
| **Each message may find an egg,** with limits for a day and for seven days | A chance for each finished task | Nobody can say what counts as a task. And the AI model only has to look when there's an egg |
| **49 plain categories of work** | 12 fields with pictures as names, or 24 categories | You know at once what each one means, and everybody finds their own work in it |
| **A creature has nothing to do with its category** | A gray, strict one for testing | They're cool creatures first. And somebody who always does the same work still finds different ones |
| **Only the active one grows** | Three babies in the collection learn along | You choose whom you help |
| **About three working days until a baby grows up** | Faster, or slower | You get to know the baby first |
| **You can't stop it from growing, but you choose which form you see** | A click that keeps it small | You can have both: it grows, and still looks like a baby |
| **Hatching, evolving and breeding wait for a click** | They start by themselves as soon as no agent needs you | You were getting coffee, and missed the best part |
| **It grows up in a pillar of light** | The old and new shape taking turns, an explosion, its old egg | It changes only once, and nothing flashes |
| **Two have an egg after enough time together** | A nest with a menu, or eggs from mixed work | It needs no explanation, and you can watch them become friends |
| **The lights go out when they make an egg** | A curtain, a dance battle, a cut to something else | It's funny, works for every pair without new drawings, and doesn't get old |
| **They have no gender** | Mother and father | It never decides who can have a child with whom |
| **Each child is drawn,** and breeding opens step by step | A program that puts children together, or all pairs at once | The drawings are the best part, and we don't make them worse to have more |
| **Only a dream makes a holo** | A small chance for each egg | It's more fun when you earn it |
| **Rare traits that you can see** | Stats that make one better than another | Two of a kind are different, and nobody has the wrong one |

## How they look and sound

| What | Instead of | Why |
|---|---|---|
| **One animal and one idea that belong together** | Dice that mix two animals, an element and an object | A mix of two animals has no reason, and many of them ended up with the same giant tails and wings. [How we do it now](drawing/inventing.md) |
| **The glossy style** | Bold and flat, ink and brush, or soft | It looks precious, like something you want to collect |
| **Animated SVG,** where each part is drawn once and then only moved | A new drawing for each frame | About five times faster to make, and it looks the same |
| **The same six movements for all** | One more that only this kind does | Nobody would know what it means |
| **They don't walk** | Walking as another movement | It's far too much work |
| **Stuck means lying flat on its back or side** | Lying on its belly | That looks like sleeping. Only a few that can't lie any other way do it |
| **It raises a hand and holds it up** when an agent needs you | A short wave | You also see it when you look a minute later |
| **Each form has a name of its own,** and all are invented words | "Baby" and the name of the grown-up, or normal words | A baby is somebody too, and in Lugg, Lugger and Luggernaut you hear how it grows |
| **Clankemon don't talk. Each has a chirp** | Ready-made lines, or sentences from an AI model | Talking gets tiring. A sound when it hatches, grows or comes to your desktop is plenty |

## The program

| What | Instead of | Why |
|---|---|---|
| **Windows, Mac and Linux, and several agents, from the start** | Windows and one agent first | It should be there for all engineers when they hear about it |
| **One list of events for all agents** | Each agent's own events | Everything works with every agent, and a new one only needs a plugin |
| **All plugins are in this project** | A config file for each agent, or plugins from anywhere | A config file can't say what events mean. And a plugin sees everything you do |
| **A small program of its own for the hooks** | One program for everything, or hooks over HTTP | The agent starts it on every event, so it has to be quick, and it must never slow the agent down |
| **[GPUI](https://www.gpui.rs) for the windows** | Tauri, or `winit` | Far less memory and processor time than Tauri while nothing happens. `winit` only makes empty windows |
| **The collection is a native window** | A page in the browser | It belongs to the program, and shouldn't feel like a website |
| **You can't let one go** | A button for it | So nobody loses one by accident |
| **One clankemon for all sessions** | One for each agent, or a mark for each session | It shows the most important thing, and its menu lists the rest |
| **It hides in full screen, and stays in screenshots** unless you turn that off | Always visible, or never in screenshots | Nobody wants it on top of a film. But people like to show it |

## AI, privacy and money

| What | Instead of | Why |
|---|---|---|
| **You bring your own AI model,** or turn AI off | A server of ours that pays for it | You choose the price, it can run on your computer, and we never see anybody's work |
| **Only a model that decides,** unless you turn on summaries | One that always writes | Without talking, the [activity history](program/activity.md) is the only text that needs one |
| **Clef Flash is the one that's filled in** | Jev, which is right more often | It's open source and costs a bit less, and a mistake only means another egg than you expected. [The tests](model-tests.md) |
| **It's asked when an egg or a dream needs an answer** | After every turn | What nobody needs isn't sent |
| **Without a model, it guesses by looking for words** | Fewer eggs, or none | Everybody finds the same number |
| **Your key is encrypted by your system** | A normal text file | A copied file is worth nothing, and you don't have to do anything for it |
| **Counting and crash reports only after a yes,** with two equal buttons | On at first, or depending on the country | It's the same for everybody |
| **Open source, and no paid signature** | Paying Microsoft and Apple | It's a tool for people who build things, and they can build it themselves. So Windows shows a warning, and there's no download for a Mac |

## What we took from other pets

**Others had good ideas before us.** This is from their documentation:

- **From [Codex pets](https://learn.chatgpt.com/docs/pets):** when several agents have something, the most important one is shown first. And with less motion, it's a still picture.
- **From [AgentPet](https://github.com/ntd4996/agentpet):** a list of all your agents, and connecting and disconnecting with one click.
- **From [OpenPets](https://github.com/alterhq/openpets):** there's only one bubble, and news changes it instead of adding another.

**Left out on purpose:** eating tokens, leaderboards, and talking to your agent through the pet. [What the window leaves out](program/window.md#left-out-on-purpose)
