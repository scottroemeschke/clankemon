# The window

**The window answers three questions, and each one gets a page:** what's going on, what do I have and what's missing, and who can have a child. Everything else is in the settings.

- **Home** is what's going on now. It has no day in its name, so nobody asks where tomorrow is.
- **Collection** is one page. Its first tab has every kind, like a book to fill. The second one has your own clankemon.
- **Breeding** has its own page.
- **Settings** are at the bottom, in four tabs.
- **No sentence explains anything,** unless something is empty or broken.

**It works.** Most pictures show the real window, with a pretend collection. The ones of rare moments are drawings, and the text next to them says so. Each part has a number, so that you can name it in an issue. To try it, run `just clankemon --demo 40`.

## The map

| Page | What it's for | How often you need it |
|---|---|---|
| **Home** | Who's on your desktop, your egg, and what's new | Every day |
| **Collection** | Every kind and every clankemon, and what's missing | Every few days |
| **A clankemon's page** | One of them: how it looks, where it's from, its family | From the collection |
| **Breeding** | Choose two, see what can come of it, and wait | Every few days, once you have two grown-ups |
| **Settings** | Agents, the AI model, the desktop, sound | Once, and when something is wrong |

**1. Three pages on the left, and *Settings* at the bottom.** It gets an orange dot when something is wrong, and then opens the right tab.

**2. A double click on your clankemon opens *Home*.** If something new arrived, it's the first thing there. If the window is already open and nothing is new, it comes to the front and stays on its page.

**3. The window remembers its size and place.** It starts on *Home*, and in the demo on the page *Demo*.

### Every link, both ways

| From | To | How |
|---|---|---|
| Your desktop | Home | Double click, or *Open Clankemon* in the menu and the tray |
| Your desktop | A clankemon's page | *Its page* in its menu |
| Home | A clankemon's page | Click its picture, or *Its page* |
| Home | Settings | The button in the orange line |
| Home | Breeding | Click the two, while a pair is together |
| Collection, *Kinds* | A clankemon's page | Click one that you have |
| Collection, *Kinds* | How to find it | Click a black shape |
| Collection, *Kinds* | Breeding, with its parents chosen | Click a child that isn't born yet, then *Breeding* |
| Collection, *Yours* | A clankemon's page | Click a card |
| A clankemon's page | Your desktop | *Put it on your desktop* |
| A clankemon's page | Collection, at its category | Click the category |
| A clankemon's page | Its parents, children, and others of its kind | Click them |
| A clankemon's page | Breeding, with this one chosen | *Breeding* |
| Breeding | A clankemon's page | Click a picture |
| Breeding | Home | Click a family whose egg hasn't hatched |
| Breeding | Collection, at a category | "You find it with Code review" |

**4. *Back* goes to where you came from,** not always to the collection. The back button of your mouse does the same.

## Home

![Home on a normal day: Luggernaut at level 38, an egg with three hints, three eggs that wait, and four things that happened lately](../images/program-home.png)

**What's on it, the most important first:**

| | What | When it's there |
|---|---|---|
| **5** | **One orange line** with one button | Only when your clankemon aren't safe, nothing counts, or the eggs are guessed |
| **5a** | **One quiet line** about [a newer version](installing.md#how-you-hear-about-it) | Until you hide it or have it |
| **6** | **What's new,** with a golden edge | Until you've looked at it, for a week at most |
| **7** | **Who's on your desktop:** picture, name, level, and when it grows | Always |
| **8** | **Your egg:** what you found it with, how far it is, its hints, and the ones that wait | Always. Empty, it says how you find one |
| **9** | **Lately:** the last four things that happened: chosen, found, hatched, grew up, last form, or a dream | From the first day |

**What isn't there:**

- **10. Values as numbers.** The level is the only one. A bar says how far it is, for its experience and for the egg. The egg has none either.
- **11. A card for what isn't set up.** The orange line says it in one row.
- **12. A sentence about its temper.** Nothing talks, so it would mean nothing here.

**What each click does:**

| Click | What happens |
|---|---|
| The picture, or *Its page* | Opens [its page](#a-clankemons-page) |
| *Change* | Opens [the chooser](#the-chooser). The one you take is on your desktop at once |
| *Hatch it now* | [It hatches](#an-egg-is-ready-and-something-is-wrong) on your desktop |
| *Make it next* | That egg matures after this one |
| A card under *Lately* | Opens the page of that clankemon. An egg that hasn't hatched has none |
| The button in the orange line | Opens the right tab of the settings |

### On the first day

![Home on the first day: an orange line says that no agent is connected, Lugg at level 1, and an empty place for an egg](../images/window-home-first-day.svg)

*This is a drawing.*

**13. Only one orange line at a time, the worst first:** [your clankemon can't be saved](saving.md#when-it-cant-save), [they're from a copy](saving.md#when-it-had-to-take-a-copy), no agent is connected, the AI model doesn't work, there's no AI model yet, you've reached your limit. If you turned AI off, it says nothing about that.

**14. An empty place says in two lines what fills it.** That's the only explanation on the page.

### An egg is ready, and something is wrong

![Home with an orange line about the AI model, and an egg with a golden edge and the button "Hatch it now"](../images/window-home-hatch.svg)

*This is a drawing.*

**15. A ready egg waits for you, with a button.** It hatches on your desktop, not in the window. Without a click, it hatches by itself the next time you can see it.

**16. When the day is full,** the egg says below its bar: "That's all for today. It goes on tomorrow." When three eggs wait, it says: "Full. You find the next one when this one has hatched."

### A new one arrived

![Home with a golden card at the top: Salkat is new, it's rare, and Testing is complete with 2 of 2](../images/window-home-new.svg)

*This is a drawing. The program has no "Hear it" yet.*

**17. The golden card is the place for good moments.** There's one for each of these. It stays until you close it, open the page, or put that clankemon on your desktop. After a week, it goes by itself:

| Moment | What the card says |
|---|---|
| One hatched | Its name, [its number](collection.md#the-numbers) if it's a new kind, if it's rare, and if it's the first of its kind or how many you have |
| A category is full | "Testing is complete: 3 of 3", on the same card |
| It grew up, or reached its last form | Its new name and number, and when its last form comes |
| A dream came true | The dream, and its picture as a holo |
| A child hatched | Its parents |
| You have every kind | "You've found all of them", on the same card |

**18. So nobody misses one.** If it hatched while you were away, the card is there when you come back. If there are several, the next one comes when you close the first.

## Collection

![The collection, sorted by kind: the starters and the first categories, with the ones you have in color. The complete ones have a golden edge. What's missing is a black shape](../images/program-collection.png)

**19. One page with two tabs.** The numbers in the tabs say what each one is: *Kinds 175 of 204*, and *Yours 184*.

**20. *Kinds* always comes first,** also when you have many. It's what you open the page for: what do I have, and what's missing. On the first day it shows 1 of 204, and that's the whole game in one look.

**What's on *Kinds*, the most important first:**

| | What |
|---|---|
| **21** | **How many you have,** in the tab. Below it are a bar and the number of complete categories |
| **22** | **The categories,** in their nine groups. Each has its kinds, and the rare ones say so |
| **23** | **A golden edge** around a category that's complete |
| **24** | **Their children,** as small round places in the same category, one for each two kinds. They're a second thing to complete. Without [breeding](breeding.md), they aren't there |
| **25** | ***All* or *Missing*,** and a field to search |

**26. Gold only means complete.** One from a [special egg](eggs.md#special-eggs) gets no mark: after it has hatched, nobody needs to know.

**27. A kind that you have shows the one that has grown the most,** with [the number](collection.md#the-numbers) of that form. A click opens its page. If you have three, its page lists all three.

### A black shape

![The same page. A click on a black shape opened a small card: not found yet, rare, and you find its egg with Code review](../images/window-collection-unknown.svg)

*This is a drawing.*

**28. A click on a black shape says how to find it,** in a small card: the category, what kind of work that is, and if it's rare. A click on a child says who its parents are, with the button *Breeding*. A parent that you don't know yet is only a "?".

### Yours

![The second tab: cards with clankemon of all ages, six in a row. Three have the golden edge of a holo](../images/program-collection-yours.png)

**What's on *Yours*:**

| | What |
|---|---|
| **29** | **Every clankemon is a card:** picture, number, name, level, and one special thing. Six in a row, so 200 are about 34 rows. In a wider window, it's more |
| **30** | **Four orders:** number, newest, level, name |
| **31** | **Five filters:** grown up, holo, rare colors, has a trait, children |
| **32** | **Three marks:** *New* until you've opened it, a violet edge for the one on your desktop, a colored edge for a holo |

**33. Search works on both tabs:** a number, the name of any of its forms, your own name for it, a category, a trait, or "holo". It never tells you the name of one that you don't have.

### Children

**The third tab comes at the end of January,** when a whole group can have children with each other. Then a category can't hold them all anymore. The tab says how many you have, and they're sorted like in *Yours*.

## A clankemon's page

![The page of Scribbanda, number 0572: a large picture, its three forms with their numbers, the last one still a black shape, five rows about it, and its story as a line](../images/program-creature.png)

**What's on it, the most important first:**

| | What | What a click does |
|---|---|---|
| **34** | **Its picture,** large. It moves like on your desktop | |
| **35** | **Its number, name and level** | The pencil lets you rename it |
| **36** | ***Put it on your desktop*** | It changes places with the one that's there. Then the button says *It's on your desktop* |
| **37** | ***Hear it*,** with a small speaker, like every button that plays a sound | Plays its chirp, in the form that you see. If it has none yet, there's no button. If all sounds are off, it says *Turn sounds on and hear it* |
| **38** | ***Copy picture*** | Puts a picture of it on the clipboard, to share: on a dark card, with its name |
| **39** | **Appearance:** baby, grown up, last form | Shows it in that form, here and on your desktop. What it hasn't reached is a black shape with its level. Each form has its number below |
| **40** | **Found:** the day, the folder, and the kind of work | |
| **41** | **Kind:** its category, and the others of this kind that you have | The category opens the collection there. A small picture opens that one's page |
| **42** | **Special:** rare colors and traits. This row is only there if it has some | |
| **43** | **Dream:** what it dreams of, once it's grown up. Later, the day it came true | |
| **44** | **Family:** its parents, its children, and who it can have a child with | Each one opens its page. *Breeding* opens that page with this one chosen |
| **45** | **Its story:** found, hatched, grew up, last form, dream. Only days, no sentences. What's still to come is an empty point | |

**46. Appearance is the same as in the right click on your desktop.** It's remembered for each clankemon.

**47. A page for a kind doesn't exist.** A kind is always shown by one of yours, or by a black shape with a small card.

**What isn't there:**

- **48. A file about its character and its life.** It only changed how a clankemon talks, and they don't talk.
- **49. Memories, as sentences.** The line with days is its story.
- **50. A sentence that describes it.** You see it.
- **51. A field for its name.** There's a pencil next to it.

**The file and the memories aren't saved either.** If you miss them, they can come back as one closed row at the bottom, *Its character*.

## Breeding

![Breeding: Luggernaut and Purrleviathan are chosen, then a round place for their child and a button to put them on your desktop. Below are two families, and the pairs you can make now](../images/program-breeding.png)

**You choose two here, and see who can have a child.** Everything else happens on your desktop: they need time together there, and you watch it. [What works already](breeding.md)

**What's on it, the most important first:**

| | What | What a click does |
|---|---|---|
| **52** | **Two places, and then their child** | *Change* opens [the chooser](#the-chooser). For the second place, it only offers kinds that fit the first one. If the other place is empty or doesn't fit, it's filled for you. A picture opens its page |
| **53** | **How long it takes,** in words: about a day, about two days, two to three days | |
| **54** | ***Put them on your desktop*** | Both are there at once. The one that was there goes back |
| **55** | **Pairs you can make now** | Fills both places. While two are together, these two come to your desktop instead |
| **56** | **Not yet,** with the reason: one has to grow up, or one is missing. If you have neither of them, the pair isn't there | The category opens the collection there |
| **57** | **How many children you have,** at the top: *Children: 1 of 164* | |

**58. The lists only show pairs that are open.** At the launch, that's any two of the same category, and the starters with each other. A pair from the next round isn't listed at all.

### While two are together

![Breeding while Mopulent and Simmellow are together: a line with five steps shows that they're at the fourth, a team. Below are two families, and more pairs](../images/program-breeding-together.png)

| | What |
|---|---|
| **59** | **Five steps, and no number:** strangers, they notice each other, they argue and like it, a team, close. Then there's an egg |
| **60** | ***Separate them*.** They go on later where they were |
| **61** | **Families:** each pair that had an egg, with the egg or the children. The egg links to *Home*, where it matures |

**62. Both are on your desktop,** and *Home* shows both in the place of your clankemon. An egg that matures meanwhile is only on *Home*, and comes out to hatch.

### Before you have a pair

![Breeding on the first days: two empty places, one sentence about who can have a child, and the pair that's closest](../images/window-breeding-empty.svg)

*This is a drawing.*

**63. The page is there from the first day.** It says in one sentence who can have a child, and shows the pair that's closest. As long as nobody can have one, it says that this part isn't finished yet.

## Settings

**64. Four tabs:**

| Tab | What's on it |
|---|---|
| **Agents** | Each agent with what it last told us, and the folders it never looks at |
| **AI model** | The four ways, your key, one model, what it costs, your limit |
| **Desktop and sound** | Size, background and more from the right click, less motion, [your terminal](terminal.md#how-you-see-it), and the sounds |
| **Program** | Start with Windows, the version, looking for updates, the folder with [your files](saving.md), *Something's wrong?* with [the details for a report](problems.md#the-logs), and starting over. |

![Settings, the first tab: Claude Code, which isn't connected yet, with the button Connect. Below it, you can add folders that it never looks at](../images/program-agents.png)

**65. Each agent has one line that says how it's doing,** and a dot: green when it works, orange when it's too old, and gray until it has told us something.

**66. *Folders it never looks at*** is a list that you can add to.

![Settings, the AI model: four ways to choose from, an empty field for the key, the model Clef Flash, what it has cost, and a limit of $1 a month](../images/program-ai.png)

**67. There's only one model,** and it finds out what you worked on. With OpenRouter, that's Clef Flash, unless you choose another one. No AI writes anything.

**68. A problem is shown in three places:** the orange line on *Home*, the dot on *Settings* and on the tab, and red at the field itself. The settings can't fix [a problem with your file](saving.md#when-it-cant-save), so then the dot is on *Home*.

**69. One sentence at the bottom says what leaves your computer.** It changes with the way you chose. If you turn AI off, the page also says [what you miss, and what still works](ai-model.md#with-ai-turned-off).

![Settings, the desktop: size, what you see while an egg matures, background, always on top, and hiding in screenshots. Below it, the command for your terminal, and the switch for all sounds](../images/program-desktop.png)

**70. What's in the right click is also here,** with nearly the same words. Only *Appearance* is on [its page](#a-clankemons-page), and *Start with Windows* is under *Program*.

**71. *Less motion*** has three choices: *Like Windows*, *Always* and *Never*. [What changes then](desktop.md#less-motion)

**72. *Sound* has one switch for everything,** and below it music and chirps, each with a volume and a switch. The speaker plays one, so you hear how loud it is. If all sounds are off, the rest is pale and keeps its values. [All about the sounds](talking.md#what-you-can-turn-off)

## The first start

![The first start: three cards with Lugg, Purrrl and Doodel, and a button below each one to take it](../images/program-start.png)

**73. Four steps, with their names at the top.** Steps 2 and 3 are the tabs *Agents* and *AI model* from the settings, so there's only one of each. Step 4 asks about [usage statistics and crash reports](analytics.md#the-step-in-the-first-start).

**74. No sentence says anything about a starter.** You choose by looks. The small speaker next to *Take it* plays [its chirp](talking.md).

**75. After step 4, one page says three things:** it's on your desktop now, a right click opens its menu, and a double click opens this window.

## The chooser

**76. One small window to choose a clankemon, used in three places:** *Change* on *Home*, the two places on *Breeding*, and *Change* in the right click on your desktop. It's the tab *Yours*, smaller: search, the four orders, and one click to take it.

- **For breeding,** those that can't are pale, with the reason: "It's still a baby", or "They're family".

## The menu on your desktop

**77. Four lines in [the menu](menu-and-tray.md) belong to what's in the window:**

| Line | What it does |
|---|---|
| ***Its page*** | Opens the window on that page |
| ***Change*** | Opens the chooser |
| ***Appearance*** | Baby, grown up, last form. What it hasn't reached is greyed out |
| ***Mute all sounds*** | The same as *All sounds* [in the settings](talking.md#what-you-can-turn-off) |

## Left out on purpose

- **Favorites, and letting one go.** Filters do enough for 200. Duplicates are for breeding.
- **A diary, a week, a year.** *Lately* has four cards, and each clankemon has its own story.
- **A page for each kind.**
- **Goals besides the book, children and dreams.**
- **A light window.**
- **Values as numbers, a file about its character, and memories.** The reasons are above, at 10, 48 and 49.
