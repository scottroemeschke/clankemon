# Window: Collection

**Every kind that there is, and every clankemon that you have.** It's one page with two tabs, *All* and *Collected*. [What's on it](window.md#collection)

![The tab with every kind: the starters and the first categories. The complete ones have a golden edge, and what's missing is a black shape](../images/program-collection.png)

## Good to know

- **You keep every one forever.** You can't let one go, so nobody loses one by accident.
- **Duplicates are for [breeding](breeding.md).** The page of a clankemon lists the others of its kind.
- **In a year with 50 messages a day, you find about 151, of about 115 different kinds.** That's what the orders, filters and search are for. [With more or fewer messages](eggs.md#finding-one)

## The numbers

**Every form has its own number, from `0001` to `1158`.** A kind has three in a row: its baby, the grown-up and the last form. So Lugg is `0001`, Lugger `0002`, and Luggernaut `0003`.

- **In *All*,** each place shows the number of the form in the picture. A black shape is a grown-up, and shows its number too, so you see what's missing.
- **In *Collected*,** they're sorted by number at first. Newest, level and name are still there.
- **On [its page](creature-page.md),** all three forms have theirs, also those that it hasn't reached.
- **When it's news:** next to the name on the golden card on *Home*, when a new kind hatches and when one grows up.
- **Searching** for a name finds all three forms: with "Lugg", "Lugger" or "Luggernaut", you find yours, whatever it is now.
- **Searching** for `7`, `0007` or `#7` finds the kind with that form, also if you don't have it yet.
- **A holo has no number of its own.** It isn't a form.
- **Nowhere else:** not in the bubbles, the menu or the tray, and not on the website.

**A number never changes again.** They're in `crates/clankemon-core/data/numbers.toml`, one line for each kind. `cargo run -p clankemon-tools -- numbers` gives a new one the next three at the end, and never touches the others.

### Their order

1. **The three starters:** Lugger, Purrlure and Doodeldoo, `0001` to `0009`.
2. **Everybody else that you find,** category by category like in *All*. So the ones of a category are neighbors.
3. **The children,** in the order of their parents: first by the parent with the lower number, then by the other one.

New ones come at the end, whatever they are.
