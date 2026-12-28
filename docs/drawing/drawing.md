# Drawing one

**You have a finished card from [Inventing one](inventing.md). Now you draw exactly that card, and nothing more.** If you want to add a pattern, a second horn or a glow, the answer is no. If the card turns out to be wrong, change the card first.

The file, its size and its groups are in [the guide](../new-creatures.md#sheetsvg). What each part needs so that it can move is in [Joints and movements](joints.md). Read that before you render.

## What makes it good

1. **Big shapes carry it.** Each form is built from the seven shapes of the card, with clear gaps between limbs, tail and body.
2. **The signature part gets the detail,** the contrast and the accent. The rest is one color with one shadow and one light, and at most three marks, such as stripes or folds. The face still stands out most, never the biggest round thing.
3. **The signature part is body.** It grows out of the animal where that part really is, and is lit by the same light. What's hard has flat planes and sharp edges. What's soft is one big shape with a few bumps of different sizes.
4. **Push one proportion hard:** a head that's half the body, a chest like a barrel, tiny legs under a huge back. If every proportion is the real one, it's a picture book. But push for charm or strength, never for goofy.
5. **Build it from one kind of shape:** round for gentle, blocks for stubborn, wedges for wild. The eyes, feet and ears have the same shapes.
6. **Color in big blocks,** with a border that has a shape of its own, such as a mask, a boot or a bib.
7. **Rethink the ordinary parts.** What would hooves, brows or a tail tip look like in *this* creature? They're plain, but from the same world.
8. **It does something with its idea.** A cloud bison rumbles, a popcorn sheep pops. Know that before you draw, because it decides the pose.
9. **It's appealing before it's clever.** Big, warm eyes and a small mouth. No human grin, no long bare nose, and nothing that looks like melting skin.

| Form | Head | How it looks |
|---|---|---|
| **Baby** | Half of its height | Round, soft, clumsy. The signature part is small, and a bit wrong still |
| **Grown up** | A third | The animal, clear and proud. People see this one most |
| **Last form** | A fifth to a quarter | Wide stance, big chest and shoulders, a low center. Its weight makes it impressive, never things around it |

**The face** is two eyes, a mouth and a small flat nose close to the color of the skin. Not the same big round eyes as everybody, no proud smirk with one corner up, no angry glare in the last form. A small face in a big body gets lost.

## The order of work

1. **Block out all three forms with flat shapes:** the colors of the card, no shading, dots for eyes, at most twelve shapes each. **Solve how the signature part joins the body:** where it starts, what's in front of it and what's behind. Look at it large, on dark, small and as a shadow, and change it until there are three clear outlines, and the animal is right. **Most of the quality is decided here.**
2. **Then the faces,** enlarged.
3. **Then render,** without new shapes: each big shape gets its outline, one shadow and one light.
4. **Look four to six times,** and eight to ten if something is see-through. Put it next to three finished ones. `gandel`, `hart` and `belly` in `docs/clankemon/art/` show how rich the light and the material should be.
5. **Go through [the last check](#the-last-check).**

**Be economical.** Write the drawing with a small script that has helpers for shapes that repeat, and never print a large file. [How you look at it](../new-creatures.md#7-look-at-it)

## The style

- **Glossy, with a clear line.** Smooth curves, and a dark colored outline that's thicker outside (about 5) than inside (about 3). Light comes from the upper left.
- **Three tones for each color:** a base, one shadow with a clear edge, one light. A soft gradient on the biggest shapes is fine. No spots, scales or tufts only to fill a surface.
- **A plain body still needs volume:** the far legs, ear and wing are darker, the belly is lighter, parts overlap.
- **Bright enough for a dark desktop.** A dark body needs a light belly, a light signature part or a clear rim.
- **Calm outlines,** without a crest of spikes along every edge, and nothing in the air.

**Each material shows what it is:**

| Material | How |
|---|---|
| **Fur, wool** | Matte. A colored edge with two or three broad tufts, never rows of single hairs. White fluff has cool gray-blue shadows. Greenish ones look like cauliflower |
| **Feathers** | Drawn one by one, long and tapering, with a shaft, a split here and there, and gaps between the tips. Not shiny. `blurbit+gigg` is a good example |
| **Paper, cloth** | No shine. Paper has creases, cloth has cross-threads and bright rib tops |
| **Stone, crystal** | Hard planes |
| **Shiny metal** | Nearly white, with one narrow, nearly black band. Gray silver looks like glass |
| **Water, jelly** | The light is at the lower edge |
| **Air, light, flames, smoke** | 10 to 60 percent see-through, with a thin bright edge and no dark outline |
| **Grass** | Few, wide, curved blades that lean the same way, with earth below |

- **Only air, light and water are see-through.** A belly, throat, pouch or bubble that you can look into is creepy. Those are solid, with a rich shine.
- **What grows on a body grows out of it.** First bristles or an edge in the new color, then half, then whole, with the same outline and light. One twig pasted twenty times looks as if it came from somewhere else.
- **An element isn't a picture on the body or inside it.** Lightning is the light that shines through the cloud, and the crack along the horn. A flame lights up what's around it, and is drawn anew for each form.
- **It's an animal, not food.** If the idea is a fruit or bread, use its colors, its pattern or how it feels, and let skin, fur or feathers do it. No slices, no cut sides, no wet flesh.
- **A shoulder or hip isn't a circle with its own outline.** It grows out of the limb and into the back. Cut a limb along a line that the material has anyway, such as a crease.
- **An animal that's also a thing,** such as a cushion, is drawn as that material first. Every other part starts in it, with the same cloth. `cushybara+dammit` is a good example.

**To keep the file small:** `<use>` for parts that repeat and for the outline, clip and light of one shape, relative paths with `s` and `T`, and shadows cut out of a plain rectangle. `<pattern>` makes grass or a weave cheap, and `stroke-dasharray` on a `<use>` gives wool light tips.

## The last check

**On the picture, and on the black shadow of each form:**

- **Can you say it in the one sentence of the card,** and does the picture show nothing that the sentence doesn't explain?
- **Is there a circle, ring, spiral, gem or orb** that isn't an eye or the signature part? Take it out.
- **Does it hold something, stand on something,** or is something behind it, over it or floating near it? More than one head, or eyes outside of the face?
- **Is anything an icon or a sticker?**
- **Is something hanging from a beak, nose or mouth?** It looks like spit.
- **Is the last form as light and colorful as the others,** and heavy instead of long and thin?
- **Do you see what it is within a second?** A detail that has to be explained doesn't count.
- **Does it look like a known character,** or by accident like something else?

**These shapes went wrong more than once:**

| What | What people see | Instead |
|---|---|---|
| **A smooth tube with a round, thicker or paler tip:** tails, trunks, necks, horns, tentacles. Worst when it's upright, between the legs, or has two round things at its base | A penis | It bends, has fur or plates from the body on, and tapers to a point or ends in a tuft |
| **A drop-shaped, see-through belly between spread legs,** or a tall smooth head over two round jowls | The same | Another build |
| **Two round knees on a seated body that faces you** | A chest | Turn the body, or draw square blocks |
| **Something brown or yellow in lumps behind it** | Poop | Dust goes around the feet or all over, light, and in another color |
| **A round body with ribs from top to bottom, and leaves on top** | A pumpkin | Another build |
| **Brown cloth with thin dark lines and glossy streaks** | Carved wood | Cross-threads, no shine |
