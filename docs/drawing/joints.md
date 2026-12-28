# Joints and movements

**Another AI model writes the movements, and it never sees the drawing.** It only reads `rig.json`, so that file and the way you group the drawing decide how well it moves. The format, an example and the commands are in [the guide](../new-creatures.md#rigjson). This page has what we learned from all the others. Read *Groups* before you render, and the rest when you write the joints.

## Groups in the drawing

- **What hangs on something is inside its group:** ears in the head, the hand in the arm. A part continues a bit under the part that covers it, outline included, so there's no hole when it moves.
- **Anything that bends has two pieces** with a round joint, where it's straight and narrow. More than 90 degrees needs a round cap under it, or it opens. A bird may simply sit down over its feet.
- **A long body, neck or tail** is one line that you cut at the joints. Both outlines are open there, and one gradient in the coordinates of the drawing goes through all pieces. Then you don't see a seam.
- **No `transform` on a group that moves,** or on one around it. Put it on a group inside.
- **Feet on the ground are never inside something that turns.** When the body goes down, body, head, arms and tail move together, and the legs stay.
- **An id belongs to one joint only.** The body belongs to the hip, but also breathes, so it needs two groups: `grown-body-hold` around `grown-body`. The same goes for head and arms.
- **Pupils, brows and lids are groups of their own.** Glasses or rings around the eyes go outside of `eyes-open`, or they vanish at every blink. A colored eye socket goes inside.
- **Marked places are inside the part that they belong to.** No hands? Then `<form>-place-hand` is a paw, a hoof or the beak.
- **`stroke` settings go on the group of each form,** never on the `<svg>`, because each form is shown alone later. The marked places and everything in `<defs>` then need `stroke="none"`.
- **What's see-through is one single piece,** or it's darker where two overlap.
- **What lies on the chest under the chin,** such as a collar, has its own group behind the head, or it cuts off the open mouth.

## Joints

- **Every range contains the normal value.** `range` is only for being awake: `sleep`, `raise` and `fallen` may go far beyond it.
- **A leg's joint is at the hip,** not at the foot, or the leg comes off in a fall. Feet and raised paws have a joint of their own.
- **A joint that tilts the body or tail** is at the top edge where the two meet, or a gap opens in the back.
- **Nothing turns all the way round.** Parts sway, open, stretch and tremble. A key or a wheel seems to turn if its `sx` goes from 1 to -1 and back.
- **Don't call a part of the body a tail.** The program reads the names: what has `leg`, `arm`, `paw`, `wing`, `tail`, `ear`, `fin`, `horn`, `mane` or something like that in it is flung out when it falls.
- **What's drawn over the body breathes with it:** a neck, a collar, an arm in front.
- **Long horns and tusks need a joint of their own,** or they go into the ground when the head lies down.

### `follows`

**It makes a part move with another joint, so that nothing tears.** Such a joint has no `range` and no `what`:

```json
"grown-thigh": {"follows": {"joint": "grown-hip", "dy": 1}, "at": [560, 380]},
"grown-shin":  {"follows": {"joint": "grown-hip", "deg": {"dy": -0.8}}, "at": [570, 415]}
```

The thigh goes down exactly as far as the hip. The shin turns by 0.8 degrees for each unit that the hip goes down.

- **A plain number follows only the same value.** `"sy": -0.004` does nothing when the hip's `dy` moves. Write `"sy": {"dy": -0.004}`. The check doesn't notice this.
- **`sx` and `sy` are 1 plus the factor.**
- **It can't be chained:** follow the joint that really moves.
- **It ignores its values in `fallen`.** If such a part has to fall flat, such as a tail, put a joint of its own inside.
- **`deg: -1` keeps something upright** inside a part that turns, such as cords or feathers on an arm that goes up.
- **A part on top of a body that shrinks** needs a negative number, such as `"dy": {"sy": -215}`.
- **Wings or a tail that reach the ground** stay out of the hip's `ids`, and follow it with `sy` around y=445. The same goes for a body that sits on the floor, and for a mane that hangs.
- **For a skirt or layers,** each row follows the hip a bit less than the one above: 0.93, 0.68, 0.4, 0.06.
- **What stays on the ground while it jumps and sinks,** such as a puddle, needs two groups inside each other: one follows `<form>-all`, and one the hip.
- **More than four legs:** each one gets values for its knee and foot, so that all feet stay on the floor.

### Switches

**A switch shows and hides groups.** `eyes-closed` and `mouth-open` are always there.

- **`mouth-open` is a big, happy laugh,** also for a grumpy one, because that's how it celebrates. On a long muzzle, it shows a lower jaw behind the head.
- **`eyes-glad`** with bent, laughing eyes is good for the celebration. It also has to hide the closed eyes and the open ones, so each of those needs another group around it.
- **It can't hide a group that's also a joint,** and it sets the opacity. So put another group around what's half see-through.
- **What's on while it sleeps** is in the form as `"asleep": ["claws-in"]`. `eyes-closed` always is. A toothy grin and angry brows need a calm version for that.
- **Eyes that are meant to be shut for longer,** such as in a yawn: `"eyes-closed": {…, "long": ["working"]}`.

## Each movement

### Sleeping

- **Think of how it sleeps before you draw it.** Lying, curled up or crouched, head down, everything relaxed. You have to see at once that it sleeps.
- **`sleep` values add up** when a joint is inside another one: a head sinks by the hip's `dy` plus its own.
- **Legs that are hard to fold** are swapped by a switch. Folded legs look like sausages from the side, so draw low domes with the foot toward you. A heavy animal on four legs can also lie down if its legs follow the hip with `sy` around the ankle, and the hooves have the opposite `sy`.
- **A tail that stands up** needs a `dy` of -25 to -60, or a negative `sy` of about -0.7, so that it hangs down.
- **Something without legs** lets its body slide down over its tail. What floats may sink to the ground.
- **A second copy that only shows while it sleeps** turns a tail into a blanket.

### Needs you

**`raise` is what it holds up until you answer: an arm, paw, wing, fin or ear, high up next to its head or above it.** You see it from the corner of your eye, so its outline has to change a lot, and the last joint of it waves a little by itself. It never ends up behind a horn, feathers or the head.

- **Draw that limb and its shoulder complete,** also where the body covers them. Its root stays behind the mane or the head, or it floats.
- **A paw drawn from the side looks like a hammer.** Its own wrist, toes drawn from the front, or `sx` 0.7 and `sy` 1.8 help. So does an open palm that's hidden in the forearm and slides out, while the real paw shrinks to 0.01.
- **On four legs,** a second arm can be hidden behind the head and slide out, while the real leg shrinks. It belongs inside `<form>-body-hold`, and mustn't reach the ground.
- **A near wing disappears behind the body when it goes up.** A second, far wing that comes out next to the head reads better. A wrapped wing opens with `sx: -1`.
- **Take the number that goes up along the body.** -184 and 176 end in the same place, but one swings the arm through the floor.
- **No limbs?** A feeler slides out of the head, or it raises the front of its body, or the signature part. Never half of its face.
- **A trunk** has three pieces, the middle one stretched, and a forked tip. A plain tube looks like a penis.
- **If it already holds both hands up,** `raise` brings the other one down.
- **`raise` can also hold brows,** which gives an angry one a calm face. The mouth is closed.
- **It also sets the way that the arm goes in `celebrating`.** Look at that one too when you change a number.

### Stuck

**The program turns the whole creature on its back or side, tries the joints, and takes what lies flattest.** It only leaves it on its belly if nothing else works, because that looks like sleeping. Limbs may turn by up to 75 degrees, everything else only a little. A joint needs a `deg` range for that, even a tiny one like [-2, 2].

**If it looks bad, such as a headstand or a claw over its face, write your own `fallen`:**

```json
"fallen": {"turn": 108, "pose": {"grown-head": {"deg": 20}}}
```

- **Heavy ones that sit, and those without legs, nearly always need their own.** `sx` and `sy` make them flat. The program flattens it by another 10%, so stay a bit milder.
- **Something flat, or with a sail on its back,** turns by 180 degrees. Sails and fins lie flat with `sy` around 0.3.
- **Long horns, a trunk or a long bill** need the head turned by 60 to 90 degrees, or the body rests on them in the air.
- **What has to vanish,** such as water or smoke, gets `"sx": 0.01, "sy": 0.01`.
- **The eyes stay open and dazed.** Lids that are nearly shut need their open value here. A smile's raised lower lids look angry upside down, so give them a joint that shrinks them away.

### Celebrating

- **`eyes-glad` and `mouth-open` are on during the whole jump.** Say so in `ideas`, best with times: "on from 0.1 s to 1.3 s".
- **Long claws or horns that cover the face:** words often don't stop it. Give the limb a smaller `range` and another `raise` while you make only this movement, then put the normal ones back.

## `ideas`

**Say for each movement what this one does,** in words that somebody who can't see it understands. Use the names without the form, such as `head`.

- **Working is busy with its own idea,** not only standing there.
- **For a rhythm,** such as jumping rope, give exact values step by step.
- **Say what stays off:** "always 0 when stuck" for a switch that's only for sleeping, or "no keys for the tail" when it has to stay as in `fallen`.
- **A mouth that's always open in a laugh** has to be closed in `stuck` and `needs-you`.

## `box`

**Whatever is outside of the box is cut off.** It may go past the edge of the sheet. Leave room for what's raised, for a jump of about 40, and for everything that lies down:

| | Room |
|---|---|
| **Usual** | About 60 above, and 30 at each side |
| **A wing or arm goes up during the jump** | 120 to 190 above, and 90 to 130 at that side |
| **Long feelers or a snout** | About 40 more on that side |

**Set it before you animate.** After a change, cut the forms again with `drawings forms`, and make `stuck` again: `cargo run -p clankemon-tools -- drawings animate <folder> baby:stuck grown:stuck last:stuck`.

## Look at all of it

1. **The check says that everything fits.** If a blink never opens again, `cargo run -p clankemon-tools -- drawings blinks --repair <folder>` makes a short one out of it.
2. **`poses`:** no holes, nothing torn off, it really sleeps, and the raised hand is clear.
3. **`falls`,** before you animate.
4. **`moments`:** each movement is what it should be. If one is wrong, make only that one again, such as `last:working`.
