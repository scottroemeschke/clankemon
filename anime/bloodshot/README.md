# Our files for Bloodshot

**[Bloodshot](https://github.com/anomalyco/bloodshot) makes films from code. These are the pieces that we wrote for the anime.** They're made for its commit [`1fa23e5`](https://github.com/anomalyco/bloodshot/commit/1fa23e54d9e34ec03b793f152c03773f8529066e) of December 27, 2026. Newer versions may need changes.

| File | What it does | Goes to |
|---|---|---|
| [`shader_tape.blood`](shader_tape.blood) | Two shaders: a worn VHS tape, and a curved television tube | `src/shading/stamps/` |
| [`shader_registry.patch`](shader_registry.patch) | Adds the two shaders to Bloodshot's list | apply it with `git apply` |
| [`tape.blood`](tape.blood) | Plays a finished film with both, and switches the television off | `src/examples/studies/` |
| [`opener.blood`](opener.blood) | The two cards, with the light that runs around the logo | `src/examples/studies/` |
| [`melt.blood`](melt.blood) | Lets letters crumble to sand, with Bloodshot's physics | `src/examples/studies/` |
| [`ending.blood`](ending.blood) | "Rendered with Bloodshot", out of a pool of blood | `src/examples/studies/` |

They're part of this project and under its [MIT license](../../LICENSE). Bloodshot is MIT too, © 2026 Anomaly, and the patch contains a few of its lines.

## The television look on your own film

**This works with any film that has 24 pictures a second.** Copy `shader_tape.blood` and `tape.blood`, apply the patch, put your film at `target/tape.mp4`, and build it. The result has no sound, so add yours again afterwards:

```bash
scripts/bloodshot build tape
target/tape -o result.mp4
```

`--params` lists all settings. These are the ones of the anime. Its television switches off at second 138.5, and the ending after that has no look:

```bash
target/tape -o result.mp4 \
  --set soft=1.28 --set bleed=9.6 --set shift=1.6 --set noise=0.0144 --set color_noise=0.012 \
  --set wobble=0.24 --set bottom=0 --set lines=0 --set lift=0.012 --set sharpen=0.28 --set dropouts=0 \
  --set saturation=0.8128 --set scan=0.1925 --set mask=0.1575 --set glow=0.1225 --set flicker=0.007 \
  --set bright=1.175 --set curve=0.035 --set edge=0 --set rim=0 --set round=0 --set full=1 --set off_at=138.5
```

## The cards and the ending need more

**They read pictures and videos that small scripts made, and those aren't here.** To use them, you have to make your own:

- **The cards** need a background, a logo, a sound, a star, and 44 pictures of the light. The script followed the outline of the logo, and drew a bright head with a long tail at 44 places along it.
- **The sand** needs the letters as points. A script put a point on every 3.5 pixels of the finished word, and gave each a moment at which it lets go, from left to right. `melt.blood` moves the points. Another script then moved every pixel along with its nearest points, and wrote the letters and their mirror image as two videos for `ending.blood`.
- **The ending** needs a font at `target/ending-font.ttf`. The film has Georgia Bold, which belongs to Microsoft, so it isn't here. Any strong serif font works.
