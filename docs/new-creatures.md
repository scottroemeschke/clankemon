# A new creature

**This is how a clankemon is invented, drawn and made to move, for a person or an agent.** Ours were made this way, by agents, and a person looked at each one and sent many back.

**It's the short version.** These pages have the details, mostly for agents: [inventing one](drawing/inventing.md), also a child of two others, [drawing it](drawing/drawing.md), [its joints and movements](drawing/joints.md), and [changing one that's finished](drawing/changing.md).

**Open an issue before you draw,** with its sentence from step 1. Each creature is found with one kind of work, so we have to agree on which one yours belongs to.

## 1. One animal, one idea

People should see it and say: **"Of course! Why didn't I think of that?"** It isn't a mix of many things. It's one real animal and one idea that belong together for a reason. This step is the whole design, and the drawing can't repair a weak sentence:

> A **\<animal\>** whose **\<own body part\>** is **\<idea\>**, because **\<reason\>**.

| The reason | Example |
|---|---|
| **A fact about the animal** | Seabirds drink the sea and push the salt out through their bill. So: a pelican whose pouch dries into a salt crystal |
| **Two shapes that match** | A bison's hump has the outline of a storm cloud. So: a bison whose woolly hump is a thundercloud |
| **Two things with the same colors, or a saying** | Folding paper is colored on one side and white on the other, like a fox. So: a fox folded from paper |

- **The idea is a material or a process,** such as salt, paper, a cloud, wax, rope or moss. Not an object, and not a second animal.
- **It has one vibe that you feel in a second:** sleepy, grumpy, cheeky, stubborn. The best ideas bring it along: a storm cloud broods, so the bison does too.
- **Write six such sentences, and keep the one that passes these:**
  - **The phone test.** You say it to a friend on the phone. Could they draw it?
  - **The body test.** Take the idea away. If a complete animal is left, the idea was only stuck on. The bison should have lost its hump.
  - **Nobody has it.** `cargo run -p clankemon-tools -- motifs list` has one line about each of the others, and `motifs words` shows which body parts, colors, tempers and poses are still free.

## 2. Three forms are one process

**The idea is something that grows or gets finished, and the three forms are its beginning, its middle and its end:** a cloud builds up into a storm, a crumpled sheet gets folded.

| Form | The process | The animal |
|---|---|---|
| **Baby** | It has just begun: small, soft, and a bit wrong still | Mostly head, one round shape. Its head is half of its height |
| **Grown up** | It works, and the creature is proud of it | You recognize the animal at once. Its own pose |
| **Last form** | It's finished, and the whole body is built for it | The animal at its biggest and heaviest. Think of its biggest relative |

- **The last form surprises.** It isn't the grown-up with one part made giant: no giant wings, tail or horns. It changes how the whole body is built and carries itself, as a block, a column, a heap. If it needs a new idea that the baby didn't promise, the process is the wrong one.
- **One loud part, and the rest stays quiet.** The idea lives in one part of the body, the same one in all three forms. Everything else is the plain animal. Nothing is held, stood on, or floats nearby.
- **Two colors and one accent,** the same in all three forms. **Three outlines:** as a black shadow at 100 pixels, each form is another clear shape, and you still know the animal.

## 3. Three names, one family

**Each form has its own name, and the three share a root that grows with the creature:** Gami, Origami, Origamighty. Nimbull, Nimbulldozer, Cumulonimbull.

- **A name is an invented word, and you still hear what it is.** Never a word from the dictionary, a first name, or a known character's name. Flara, not Flare. Doodel, not Doodle.
- **Melt two words** (nimbus and bull), change a sound, or give it an ending of its own. Two syllables are best, and a child would shout it.
- **Begin with the grown-up's,** which stands for the whole kind. Make it smaller for the baby, and huge for the last form.

**Take them before you draw.** It refuses names that somebody has or that are too close. It also refuses normal words, if your computer has a list of them in `/usr/share/dict/words`, or if `WORDS` names one:
```bash
cargo run -p clankemon-tools -- names take <your folder> Gami Origami Origamighty
```

## 4. The files

**A creature is one folder, `docs/clankemon/art/<id>/`.** The id is short and lowercase, mostly the baby's name: `gami`. A child of two others is `<one>+<other>`, and names both in `parents`. Look at `docs/clankemon/art/gami/` next to this page.

| File | What it is | Who writes it |
|---|---|---|
| `about.toml` | Its names and its texts | You |
| `sheet.svg` | All three forms, next to each other | You |
| `rig.json` | Its joints: what can move, and how far | You |
| `baby.svg`, `grown.svg`, `last.svg` | Each form alone, cut from the sheet | `drawings forms` |
| `<form>-<movement>.css` | One movement of one form, as keyframes | `drawings animate` |

And a few lines in other places:

| Where | What |
|---|---|
| `crates/clankemon-art/eggs.toml` | Its egg. A child has none: its egg mixes those of its parents |
| `crates/clankemon-sound/recipes/<id>.toml` | Its chirp |
| `crates/clankemon-core/data/dreams.toml` | Its dream |
| `crates/clankemon-core/data/numbers.toml` | Its three numbers. `cargo run -p clankemon-tools -- numbers` gives a new one the next free ones |
| `docs/clankemon.md` | The page with everybody. `cargo run -p clankemon-tools -- catalog` makes it again |
| `crates/clankemon-art/data/rare-colors.toml` | How far its colors turn when it's a rare one. Pick by eye: the top of the file says how |
| `crates/clankemon-art/data/typed.txt` | Its three forms, typed with symbols for a terminal. [How](program/terminal.md#how-theyre-drawn) |

**Once it moves, have it measured,** for hats, tails and shoes: `cargo run --release -p clankemon-art --example places`, and the same with `bodies`. Both write their files themselves. If something is missing, `just check` says what.

### `about.toml`
```toml
design = 2
place = "Product"
order = 59
baby_name = "Gami"
name = "Origami"
last_name = "Origamighty"
what = "A fox folded from paper that's orange on one side and white on the other."
animals = "Fox"
element = "Folded paper"
tone = "Sly, and proud of every crease"
colors = "Orange and paper white, with its corners dipped in ink"
size = "Light as a letter: about 40 cm, 300 g"
baby = "is still a crumpled ball that practices pouncing. The tip of one ear is bent over, like the corner of a page."
grown = "has folded itself into a neat fox. It sits very straight, so that you see every crease."
last = "is the masterpiece: four strong legs, a deep pleated chest, layer over layer on its back, and a tail that opens like a fan."
alt = "Three forms of an orange fox made of folded paper, white wherever the paper turns over, with ink-dark ear tips and feet"
why = "The end of the word origami, the part that means paper. Then it has folded itself, so it's the whole word. The last one is origami and mighty."
hints = ["The shell rustles like paper.", "Something inside unfolds, and folds up again.", "A round shadow with two corners on top."]
```

- **`place` is the name of a kind of work** from `crates/clankemon-core/data/categories.toml`, with `, the rare one` behind it for a rare one. The program refuses a place that it doesn't know.
- **`what` is your sentence.** `baby`, `grown` and `last` continue "It …". `why` explains the names.
- **`hints` are three lines about its egg:** what you feel, what you hear, and the baby's shadow. None says the name.
- **Plain, short English,** and nothing about its personality: that's rolled for each single one.

### `sheet.svg`

- **`viewBox="0 0 1200 480"`,** no background. The baby is around x=170 and about 200 high, the grown-up around x=530 and about 330 high, the last form around x=940 and up to 420 high. They stand on y=445, and face left or a bit toward you.
- **Each form is one group** with the id `baby`, `grown` or `last`. Directly inside is one group `<form>-all`. Every other id in it starts with the form's name, such as `grown-head`.
- **Each part that moves is a group of its own:** body, head, ears, tail, each limb, and the special part. What hangs on something is inside its group, and continues a bit under what covers it. Anything that bends has two pieces: legs have a knee, or it can't lie down.
- **Each eye is drawn open and closed,** and the mouth shut and open in a big laugh. The closed eyes and the open mouth are groups with `opacity="0"`.
- **Three marked places** in each form, as circles with `r="1" fill="none"`: `<form>-place-head` (top of the head), `<form>-place-face` (between the eyes) and `<form>-place-hand`.
- **No filters, `<image>`, scripts, `class`, `<style>` or `<text>`,** and no `transform` on a group that moves. Under 145 KB: `<use>` and `<clipPath>` work, and help.
- **The style:** big shapes with smooth curves, a dark colored outline that's never black, light from the upper left, and three tones for each color. Bright enough for a dark desktop.

### `rig.json`

**The model that writes the movements never sees the drawing. It only reads this list, so say what each joint really does.**
```json
{"about": "What it is, in two or three sentences: body, size, weight, how it moves.",
 "forms": {"grown": {
   "about": "How this form stands, where it looks.",
   "box": [330, 0, 400, 480],
   "joints": {
     "grown-all": {"what": "The whole creature, fixed at the feet. dy<0 jumps.", "at": [530, 445], "range": {"dy": [-40, 0], "sy": [0.9, 1.05]}},
     "grown-hip": {"what": "Everything above the legs. dy>0 crouches.", "ids": ["grown-body-hold", "grown-head-hold"], "at": [540, 390], "range": {"dy": [-3, 30]}, "sleep": {"dy": 30}},
     "grown-head": {"what": "The head with ears. deg>0 lifts the nose.", "at": [500, 270], "range": {"deg": [-20, 14]}, "sleep": {"deg": -18}}},
   "switches": {
     "eyes-closed": {"what": "closed eyes", "show": ["grown-eyes-closed"], "hide": ["grown-eyes-open"]},
     "mouth-open": {"what": "a big laugh", "show": ["grown-mouth-open"], "hide": ["grown-mouth-smile"]}},
   "raise": {"grown-arm-far": {"deg": -120}},
   "ideas": {"idle": "…", "working": "…", "needs-you": "…", "celebrating": "…", "sleeping": "…", "stuck": "…"}}}}
```

- **Values:** `dx` and `dy` in units of the drawing (`dy` more than 0 is down), `deg` (more than 0 turns clockwise around `at`), `sx` and `sy`.
- **`<form>-all`, something that breathes, `eyes-closed` and `mouth-open` are always there.** About 8 to 18 joints for each form, 6 to 10 for the baby. An id belongs to one joint only. **`box`** is the picture that the form is shown in alone, with room above for a jump and a raised limb.
- **`sleep`** is each joint's value while it sleeps, and **`raise`** is what it holds up when your agent waits for you: an arm, paw, wing or ear, high up next to its head, so that its outline changes a lot.
- **`ideas`** says in words what this one does in each movement, and **`follows`** lets a part move with another joint, so that nothing tears. `gami/rig.json` has examples of all of these.

## Refined ones

**Some already have a much better drawing and better movements.** They have `refined = true` in their `about.toml`, and you find them three times as often as the others of their category. The rest gets the same treatment later: the pose, the joints and the ids stay, and the light, the materials, the face and the movements get better.

## 5. Movements

**The baby has five, and the other two have six:** `idle`, `needs-you`, `celebrating`, `sleeping` and `stuck`, and `working` once it's grown up. Older ones also have `talking`, but nothing shows it anymore. When it's stuck, it has fallen over, like a knocked-out character in a silly cartoon.
```bash
cargo run -p clankemon-tools -- drawings check <folder>                   # is everything there, and does it fit together?
cargo run -p clankemon-tools -- drawings poses <folder> grown poses.png   # each joint at both ends, asleep, and with its limb up
cargo run -p clankemon-tools -- drawings falls <folder> falls.png         # how it lies when it's stuck
cargo run -p clankemon-tools -- drawings animate <folder>                 # writes all movements. `grown:working` is only that one
cargo run -p clankemon-tools -- drawings moments <folder> moments.png     # a few moments of each movement
```

- **`animate` asks an AI model at OpenRouter,** with the key in `OPENROUTER_API_KEY`. It gets the joints and their texts, never the drawing. Everything else runs on your computer.
- **Fix the joints before you animate.** No holes, nothing torn off, and it really sleeps? If a fall looks bad, such as a headstand, write your own `fallen` into the form. `falls` prints one to copy.

## 6. Egg, chirp and dream

**The egg** hints at the creature and never gives it away. It's put together from seven parts:
```toml
[gami]
shape = "gem"       # egg, tall, round, low, drop, pear, block, gem, turned, bean
size = "medium"     # tiny, small, medium, big, huge
colors = ["#f2792b", "#ffffff", "#2b2540"]  # the shell, its pattern, and what's on it: from the drawing
pattern = "split"   # each of these three is the name of a drawing in crates/clankemon-art/eggs/
surface = "paper"
extra = "ears"
effect = "stars"
```

**The chirp** is the call of its real animal, with company: a second voice that moves against it, a beat, and its material as a soft layer. Never its name, and never a tune. It's a recipe of four to six voices, 0.7 to 0.85 seconds long, and the program computes the sound. Read `gami.toml`, `tugg.toml` and `purrrl.toml` in the recipes, and `Recipe` in `crates/clankemon-sound/src/recipe.rs`, which explains every line. Begin with one sentence, as the first line: *"Three yips, a voice below that steps down by half steps, a plucked bass, and paper that snaps with each yip."* Heavy ones call at 70 to 180 Hz, light ones at 480 to 1000. Then:
```bash
cargo run -p clankemon-tools -- sounds check <id>            # too close to another one, piercing, muddy, too quiet?
cargo run -p clankemon-tools -- sounds voices <id>           # how loud each voice is
cargo run -p clankemon-tools -- sounds make <id> --out DIR   # five files to listen to: baby, grown-up, last form, and two holos
```

**The dream** is what it wishes for, and what has to happen so that it turns holographic. `of` is all that people see:
```toml
[gami]
of = "A fold that solves everything"
wish = { after = { first = "product", then = "architecture-and-technical-planning", many = 2 } }
```

The top of `dreams.toml` lists every kind of wish. It takes days or weeks, never months. It needs the kind of work that it's found with, or something that everybody does, and never nights, weekends or work without a break.

## 7. Look at it

**Look often, and first at the black shadows.** Most of the quality is decided while the drawing is still flat shapes.
```bash
cargo run -p clankemon-tools -- pictures look <folder>/sheet.svg look.png                  # large, on dark, small, and as a shadow
cargo run -p clankemon-tools -- pictures look <folder>/sheet.svg face.png 400 60 200 200   # only that part, enlarged
cargo run --release -p clankemon -- --show <id> --form last --does stuck     # on your desktop
```

- **The pictures need Node and Playwright's headless Chromium.** `PLAYWRIGHT` says where the folder of `playwright` is.
- **`--form`** is `baby`, `grown` or `last`, and **`--does`** is `works`, `needs-you`, `celebrates`, `sleeps`, `stuck` or `talks`.
- **Put yours next to three finished ones,** then run `just check`. It builds every creature into the program, and tests them.

## What we'd reject

- **Two animals in one,** or an idea that's only stuck on: a thing it holds, wears or stands on.
- **A known character,** or something that looks like one. Gore, or anything sexual. Check tails, trunks and necks for shapes that look like a penis: it happened more than once.
- **An icon on the body:** a drawn lightning bolt, star, heart or leaf. If you could cut it out as a sticker, it's wrong.
- **A see-through belly or pouch,** because looking into a body is creepy. And food with cut sides: it's an animal that nobody wants to eat.
- **A last form that's only bigger,** or darker, or angry because last forms are angry. A name from the dictionary.
- **The usual cute stamps,** unless this animal really has them: pink cheeks, one white tooth, long eyelashes, sparks in the air.
- **One that nobody looked at.** Made by an agent is fine, and all of ours are. But a person has seen every form, every movement and the fall, and heard the chirp.
