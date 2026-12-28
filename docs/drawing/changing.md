# Changing one that's finished

**Somebody looked at a clankemon and wants something different. Change exactly that, in every form where it applies.** The rest was fine and stays the same. How a good one looks is in [Drawing one](drawing.md), and that counts here as well.

**Work in a copy of its folder** from `docs/clankemon/art/`, and put it back when it's done. Never print a whole drawing: it can have more than 130 KB. List the ids, and print only the groups that you change. The commands are in [the guide](../new-creatures.md#5-movements).

## A small change

1. **Look first,** at the whole sheet and at the part, enlarged.
2. **Think about what they really mean,** and what would make it great instead of only less bad. It has to look as if it was planned like this from the start: the same light, outlines and tones, and not like a patch.
3. **Keep all ids that move, their joints and the marked places.** A group may be empty, but not missing. Then the movements still fit. Only change `rig.json` if the change really needs other joints.
4. **Look again, three to five times:** large, at 100 pixels, and as a shadow. Is it better than before?
5. **Cut the forms again** with `cargo run -p clankemon-tools -- drawings forms <folder>`, and look at a few moments of each movement: nothing torn off, no holes, no old part left over.
6. **Is `about.toml` still true?** Change what isn't. If the way it looks has changed, so has its line in the list of motifs: `cargo run -p clankemon-tools -- motifs free <id>`, and then [`claim`](inventing.md#the-card) again.

## A whole form again

**It stays the same creature:** the same animal, colors, style and kind of face, so that you see at once that one form grew out of the other. What's new is the idea of this form. Mostly, that's a last form that was only the grown-up with something huge on it.

1. **Think of three ways,** and take the one that's the most surprising and still clear in one look.
2. **Draw a new body, a new pose and a new outline.** You may keep pieces, such as the face. The ids of this form may change. Keep its group, `<form>-all`, the three marked places, and the eyes and mouth, open and closed.
3. **Go through [the last check](drawing.md#the-last-check),** and ask two more things: Could you take the special thing away, and it would still be complete? Then it isn't part of its body yet. Is something huge behind it or on its head? Then it's still the old idea.
4. **Write [its joints](joints.md),** and look at its poses and its fall.
5. **Make only its movements again,** such as `cargo run -p clankemon-tools -- drawings animate <folder> last`.

**Say in one or two sentences what you changed, and what's still weak.** If something went wrong that no page here mentions, add it.
