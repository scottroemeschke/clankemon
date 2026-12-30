# Dreams and holos

**Each kind dreams of one goal in its own kind of work, such as "Finish 24 architecture or planning tasks". When you reach it, it turns holographic, and shimmers from then on.** There's no other way to get a holo.

![Six moments of a gorilla with a silver back: a band of light moves up, and behind it the silver has all colors of the rainbow. Then it waves](../images/clankemon-holo.png)

| What | How it works | Status |
|---|---|---|
| **The dream** | One for each kind. You see it on [its page](creature-page.md) once it's grown up | Works |
| **Coming true** | Only while it's on your desktop | Works |
| **The moment** | Light runs up over it, and a bubble says that its dream came true, and which one | Works |
| **The shimmer** | Always a bit, and more when your mouse is over it | Works |
| **Dreams of children** | Each [child](breeding.md) has its own, made from those of both parents | Works |

## Try it

**Run `just clankemon --demo 40`, and open the page *Demo*.** Everything there is pretend, and nothing is saved:

- ***Its dream comes true*** plays the moment on your desktop, as often as you like. A baby becomes a grown-up for it.
- ***Holo*** turns the shimmer on or off. Then move your mouse over it.

## Good to know

- **Its page says the goal,** but not how far you are.
- **A task is one finished turn of your agent.** Only days on which you work count.
- **The three starters have no kind of work,** so their goals are about any work.
- **All goals are in `crates/clankemon-core/data/dreams.toml`.** Each one has a text and a rule. When you change one, change the other too.
- **For most dreams, the AI model has to know what you work on.** Then it's [asked after each turn](ai-model.md#when-its-asked), until the dream comes true.
- **With AI turned off,** dreams about a kind of work depend on [the guess](ai-model.md#with-ai-turned-off).
- **If you put another one on your desktop** before you've seen the moment, you don't see it anymore. It's a holo all the same.
