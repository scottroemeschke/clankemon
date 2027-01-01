# How it sounds

**Each clankemon has a short chirp of its own, and three big moments have music.** The chirps are computed from recipes, so there are no sound files for them. The music is seven tunes as MP3. When you hear what, and what you can turn off, is on [the page about sounds](program/talking.md).

## The chirps

**A chirp is the call of the real animal, with company.** It's all played by an old sound chip that we compute: pulse waves, a coarse triangle and noise.

1. **The call leads.** You recognize the animal: a bellow, three yips, a crow.
2. **A second voice moves against it,** up while the call falls, or in its gaps.
3. **A bass or a noise marks the beats.**
4. **Its material is a soft layer:** paper snaps, a bubble pops, stone knocks.

**For example, Origami, a fox folded from paper:** three yips, a voice below that steps down by half steps, a plucked bass, and paper that snaps with each yip.

### From one recipe to four sounds

**A recipe describes the grown-up.** A rule in `crates/clankemon-sound/rules.toml` makes the others from it, and keeps them close to it:

| | Baby | Last form | Holo |
|---|---|---|---|
| **Length** | About a fifth shorter | About a quarter longer, with a faint echo | The same |
| **Pitch** | 3 semitones higher | 2 semitones lower | Everything again a fifth higher, a bit softer |
| **Voices** | The last one is missing, if there are five or more | The call twice more, softly: an octave lower, and slightly out of tune | The same |

- **A grown-up's chirp is 0.7 to 0.85 seconds long.**
- **All are equally loud,** babies too.
- **A recipe can change each number for one clankemon,** but rarely should.

### What didn't work

| What we tried | Why it's out |
|---|---|
| **Only the chip,** with waves and noise that mean nothing | Too simple |
| **It says its own name,** twice, the second time like a speech chip | Nobody understood it |
| **The animal's call alone** | Too simple without company |
| **Only its material** | It's better as the soft layer |
| **A small tune of its own** | Fine, but not as good as a call |

### Writing or changing one

**[How to write a recipe](../scripts/clankemon/sounds/RECIPES.md) has everything:** which voice does what, the right pitch for each weight, and what the check complains about. The recipes are in `crates/clankemon-sound/recipes/`, one file for each clankemon.

```bash
cargo run -p clankemon-tools -- sounds check <id>            # is something wrong with it?
cargo run -p clankemon-tools -- sounds make <id> --out DIR   # sound files, to listen to
```

**The check measures, and doesn't listen.** It finds what's piercing, muddy, too quiet or too close to another one. It can't say if a chirp suits its clankemon, or gets on your nerves. The agents that wrote them can't hear either, and nobody has listened to all of them yet. So if one bothers you, please say so.

## The music

**A person made the seven tunes with a music generator:** one for hatching, one for growing up, and five for [when the lights go out](program/breeding.md#lights-out). They're in `crates/clankemon/music/`.

**The pictures follow the music, and not the other way around.** For each tune, one line in `crates/clankemon/src/music.rs` says where we cut it, how loud it plays, and at which second something happens. So the shell breaks on the big note, also with another tune.

| Scene | How long | The big note |
|---|---|---|
| **[Hatching](program/eggs.md#hatching)** | 9.6 seconds | At 3.7. The shell breaks open. Later the band is nearly silent for a moment, and that's when the baby chirps |
| **[Growing up](program/growing.md)** | 10 seconds | At 7.96. Everything high stops at once, a deep boom is left, and the new form lands |
| **[Lights out](program/breeding.md#lights-out)** | 11.4 seconds, 9.4 of them with music | About 4 seconds into the tune, a bit different in each. The egg is there |

- **Without music, each scene looks the same and takes as long.**
- **All five for the dark are equally loud,** and fade out over the last 1.5 seconds. Each plays once before any comes again.
- **We measured the moments:** where it gets louder, where the bass comes back, where the highs change. Several measurements had to agree.
- **The speakers need a moment,** so the pictures start 0.06 seconds after the music. We measured that on one computer. With Bluetooth, the pictures may be a bit early.

### When somebody comes

**The [orb](program/desktop.md#how-it-comes-to-your-desktop) has six sound files, one for each way in which it comes.** They're in `crates/clankemon/sounds/`, mixed from [recordings under CC0](../crates/clankemon/sounds/README.md). A test checks that each hits the ground at the same moment as its orb. The heavy one is on the ground from the beginning, so the test only checks its length and how loud it is.

### Replacing a tune

1. **Put an MP3 into `crates/clankemon/music/`,** and run `cargo run -p clankemon-tools -- music clean <file>`. That takes out everything that isn't sound, such as a title or a cover. A test fails if something is left.
2. **Change its line in `crates/clankemon/src/music.rs`:** the file, where it begins, and its moments.
3. **Run `cargo test -p clankemon music`.** It reads the file and says which moment isn't where the line says, where it found one instead, and how loud the tune is.
4. **Watch it:** `cargo run --release -p clankemon -- --demo 40`, on the page *Demo*.
