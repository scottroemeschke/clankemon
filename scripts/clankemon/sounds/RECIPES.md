# Your task: write the cry of a clankemon

**Each clankemon has one short cry: the call of its real animal, with company.** You write it as a recipe, one file for each clankemon: `crates/clankemon-sound/recipes/<id>.toml`. The program computes the sound from it, so there are no sound files. You can't hear it, so you think it through on paper, and a check measures it.

**First read the finished ones that are near yours,** three are enough: `gami` (light, quick), `purrrl` (medium, gliding), `tugg` (heavy, slow), `glower` (a noise instead of a voice), `fleece` (one call that turns into another), `bossa` (an animal that hardly says anything). Every line that a recipe may have is explained at `Recipe` in `crates/clankemon-sound/src/recipe.rs`.

## What we want

| Yes | No |
|---|---|
| **The real animal's call leads.** You'd recognize it, even on an old sound chip | Its name, spoken. Tried twice, nobody understood it |
| **Rhythm.** Something starts, answers or hits at clear moments | One long tone, or everything at once |
| **A second voice that moves against the call:** up while it falls, holding while it runs, answering in its gaps | The call alone, or a second voice that only copies it. Too simple |
| **Its material as a soft layer,** before, with or after the call | Only the material |
| **A call,** as an animal makes it | A composed tune |
| **The baby and the last form only a little different.** The rule does that, so leave it alone | Quieter babies |

**Eggs never sound.** Don't write anything for them.

## 1. What to take from its page

All of it is in `docs/clankemon/art/<id>/about.toml`:

| Line | What it decides |
|---|---|
| `animals` | **The call.** Write down how the real animal sounds: how many syllables, where the pitch goes in each, clear or rough, and what it does with its mouth. If it has two animals, the first one leads and the second one colors it |
| `size` | **The register,** by its weight. See below |
| `tone` | **How it moves.** Sleepy: slow, sinking. Cheeky: short, and up at the end. Stern: few notes, all level. Shy: soft starts, and gaps. Clumsy: it stumbles in the middle. Spooky: half steps, and two notes that don't fit |
| `element` | **The soft layer.** One small sound that the material makes: paper snaps, a bubble pops, stone knocks, smoke hisses |
| `what`, `grown` | **The one moment that only this one has,** such as the canary's squeeze of lemon, or the bee that bumps into something |

**If the animal makes no sound,** take what it does: legs that tick (`cent`), a foot that thumps (`bossa`), a bill that clatters (`glower`).

**Then write one sentence,** before any number. It becomes the first line of the recipe: *"Three yips, a voice below that steps down by half steps, a plucked bass, and paper that snaps with each yip."* If the sentence would fit another clankemon, it isn't done.

## 2. The register

| Weight | Where the call is | Examples |
|---|---|---|
| **Heavy,** from 8 kg | 70 to 180 Hz | Nimbulldozer 73, Lugger 82 to 175, Breakabull 110 to 165 |
| **Medium,** 3 to 8 kg, or big and soft | 180 to 620 Hz | Breachball 180 to 620, Purrlure 294 to 620, Lambswoolf 300 to 500 |
| **Light,** below 3 kg | 480 to 1000 Hz | Fluffuss 480 to 600, Doodeldoo 622 to 932, Origami from 740 |
| **Tiny birds and the like** | Up to 1700 Hz, only with `tri` or `sine` | Canarzest 1200 to 1650 |

**The animal may move it by one row,** when its real call is famous for being high or low: a frog croaks low, an elephant trumpets high.

**From 2 to 5 kHz the ear hurts first.** A `pulse` or `saw` has loud overtones there, so above 1000 Hz a voice that lasts is a `tri` or a `sine`. Short clicks and soft noise up there are fine.

## 3. The voices, in this order

**Four to six.** The order counts: the last form doubles the first voice, and the baby loses the last one if there are five or more.

1. **The call,** at full `gain`. Mostly `pulse` with `duty` 0.125 (thin, nasal), 0.25 (clear) or 0.5 (hollow, soft). `saw` buzzes, `tri` is gentle.
   - A call in one breath, such as a howl or a moo: `pitch` with 3 to 5 points, and `vol` that swells and fades.
   - A call in syllables, such as yips, a crow or grunts: `notes` with `bend`, so that each one jumps up or sags.
   - A purr or a rough throat: `trem` with 15 to 60. A trembling voice: `vib` with 4 to 9, and a depth of 0.2 to 0.4.
2. **The second voice,** `gain` 0.2 to 0.45. A `line` with 3 to 8 notes, against the call. Give it another `duty` than the call, so that the two don't melt together.
3. **A bass or a noise on the beats,** `gain` 0.5 to 0.8. A `tri` between D2 and A3 with one to three notes, or short `noise`. Leave it out if the call is that low itself: then the beats are noise only.
4. **The material,** `gain` 0.1 to 0.35. A short `sine` rings or drips, `noise` with a high `filter` rustles, with `grain` it crackles, with a `band` filter it knocks like wood or stone, and `metal` buzzes.
5. **One more of these,** only if the sentence needs it. Put what the baby can do without last.

**What the synthesizer does that you wouldn't expect:**

- **`vol` and `bend` start again with each note. `cut`, `duty`, `trem`, `at` and `filter` run once over the whole voice.** So a mouth that opens on every syllable needs its points of `cut` written out for each one, and a single rough syllable needs a voice of its own. A row of barks that gets louder needs a second voice that swells.
- **A filter takes a lot away.** A `band` with `q` 3 or more, or a `low` one on a `saw`, often needs a `gain` of 1 to 3. The gains above are for voices without a filter. Look at `sounds voices <id>`.
- **`trem` counts from the start of the cry.** Two voices with the same rate chop together.
- **Nothing is more than 2 dB louder than the call,** and what matters for the idea isn't more than 8 dB quieter. `sounds voices <id>` shows it, but doesn't complain.
- **All notes of a voice share `bend` and `vol`.** Short syllables and a long one with another shape need two voices.
- **With `at`, the times in `notes` are a share of that voice.** Without it, they're a share of the whole cry. Two voices that answer each other both need `at`, or neither.
- **`notes` that start later need `[0, 0]` first,** or the first one plays from the beginning.
- **A `cut` always glides.** For a jump, it needs two points close together: `[0.31, 3500], [0.33, 900]`.
- **Too close to another one?** Swapping the order of the two halves helps more than other pitches.
- **A silent animal that doesn't move in any special way** sounds like what it's made of.
- **Steps that slow down are `notes`,** because `trem` has one fixed rate.
- **An echo from far away** is a thin `pulse` through a `band` filter with `q` 3 to 4, and a `gain` of about 2.5.
- **The last form doubles only the first voice.** If your call is made of several, the most important one goes first.
- **A rest is `0` in `notes` and `-` in `line`.** It's only silent if `vol` ends at 0 too.
- **For `noise`, the pitch is how fast it's clocked.** For `metal`, you hear it divided by 127, so 12000 to 30000 is useful.
- **A hiss** is soft and not piercing with a `high` filter and a `cut` from 5000 up.
- **Knocks that slow down or speed up,** like a creaking door or a toad: a `pulse` with a thin `duty`, from 60 down to 7 Hz, through a `band` filter.
- **Below 80 Hz, small speakers play nothing.** Such a voice needs overtones: a `pulse` or a `saw`, not a `tri`.

**So that it's clear, not a heap:**

- **It's 0.7 to 0.85 seconds long.** Small and quick is 0.7, big and slow is 0.85.
- **Think in 16 steps.** A `line` with 16 steps makes it easy to see what starts together with a syllable of the call, and what falls into a gap.
- **Two to four clear starts in the call or the beats.** Not everything starts at 0.
- **Below 200 Hz, notes that sound together are a fifth or more apart.** Closer ones are mud.
- **No bass and no held note through the whole cry,** above all for heavy ones. Give each half its own register.
- **A held whistle stays below 1500 Hz,** or the baby's holo is piercing.
- **Only one thing is loud at a time.** Where the material is heard, the call is quiet or over.

**Leave `[baby]`, `[last]` and `[holo]` out,** unless the check says that one form is wrong. The rule in `rules.toml` keeps them close to the grown-up, and we like it like that. No `levels`, no `echo` either.

## 4. Check it

```
cargo run -p clankemon-tools -- sounds check <id> <id> …
cargo test -p clankemon-sound
```

| It says | What to do |
|---|---|
| **too close to …** | Change the call, not the small things: its register, how many syllables, where the pitch goes, or when it pauses. The check compares where the sound is high and low over time. **Real silence between syllables moves a cry away more than any other pitch,** and a low layer that never stops makes it resemble all the heavy ones. Below 6 it fails. Aim for 8 |
| **piercing** | The call an octave lower, or `tri` instead of `pulse`, or less `gain` for what's up there |
| **muddy** | Move the bass, or let one of the two rest |
| **too quiet** | One click is much louder than everything else. Less `gain` for it. Or a thin `pulse` and a `saw` peak together: a rounder `duty`, less `q`. For short, rough grunts: a higher `cut`, a longer `vol`, less `trem` For a rough growl followed by a soft, low hum: less `q` and `trem` on the growl, and a higher hum. If the first voice is a buzzing `saw`, the last form adds two more, and they peak together: take a `pulse` with `duty` 0.25 |
| **nobody hears voice …** | It's too soft, or something louder is at the same pitch at the same time. `sounds voices` shows by how much. If it still isn't needed, leave it out |
| **it's … s long, it has … voices** | As it says |

**Look at the three closest, even if it's fine.** If two of yours are each other's closest, make them more different.

**Then read your sentence again, and the recipe next to it.** Is each part of the sentence there, and nothing else? The check can't tell if it sounds like the animal. Only you, on paper, and then somebody who listens.

**The check can't see two cries with the same idea.** So compare the sentences too: one long call and three short ones is the same cry, however far apart they measure.

## Children

A child (`a+b`) sounds like its own animal, with one small thing from each parent's cry. It's no mix of two cries. If a parent's cry changes later, look at the child again.

## When you write many

- **Write all sentences first,** and put them next to each other. No two have the same number of syllables *and* the same direction *and* the same register. Then write the recipes.
- **Don't start from a finished recipe and change its numbers.** Its rhythm stays in there, and you hear it.
- **Check all of them at the end again,** because yours are compared with each other too.
- **To listen:** `cargo run -p clankemon-tools -- sounds make <id> …` writes five files for each one into `docs/clankemon/sounds/`. Say for each one its sentence, its closest one, and what you weren't sure about.

## If you change more than a recipe

How a recipe becomes a sound is in `crates/clankemon-sound`, and the rule for the other forms is in its `rules.toml`. A test there compares a few cries with how they were, in `tests/reference/`, so that nobody changes all of them by accident. If you wanted the change, or changed a recipe that has a file there, run `cargo run -p clankemon-tools -- sounds reference`. New recipes don't need such a file.
