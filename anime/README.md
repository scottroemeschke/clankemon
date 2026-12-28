# The anime

**A short anime of two and a half minutes about five clankemon who come out of the monitor at night.** They play, fight a bug as big as a house, and are back in their places before anybody notices. Watch it [on clankemon.dev](https://clankemon.dev/#episode).

AI models made the pictures, the movement and the music. Most of the other sounds are recordings by people who gave them away. This folder shows how it was done, with the prompts of everything that is in the finished film.

| Page | What's in it |
|---|---|
| [The story](script.md) | What happens, scene by scene |
| [The prompts](prompts/README.md) | The exact text for every sheet, picture, clip and piece of music |
| [The sound and the look](sound.md) | What plays when, how it was mixed, and the old television |
| [Credits](credits.md) | Every recording, model and tool, with its license |
| [Bloodshot](bloodshot/README.md) | Our code for the television look, the two cards and the ending |

**The source videos and sounds aren't in this repository.** The original maintainer has them.

## How it was made

1. **A story in twelve scenes.** Each one is about ten seconds long and has one feeling.
2. **A model sheet for each creature:** four sides and three faces. The program's own drawing said who it is, and the sheet turned it into a character of a 1990s anime.
3. **A few painted pictures for each scene:** the place, the light, and the moments that matter most.
4. **A storyboard for each scene:** six panels on one sheet. One scene had none, because it was made from four short clips.
5. **One clip for each scene,** 11 to 14 seconds long, with all its cuts already inside. The video model got the sheets, the pictures and the storyboard, and a text that directs every shot. It also made the clip's own sounds.
6. **Repairs.** Where only one second was wrong, only that second was made again, from a painted picture of the right moment.
7. **The cut.** Only the good seconds of each clip are in the film. The clips are 16:9 and the film is 14:9, so a frame was chosen for every shot, and in four shots it moves.
8. **On twos.** Every drawing stays for two pictures, as in anime from that time, while the camera still moves smoothly where its movement could be measured.
9. **The music,** in long pieces, cut to the hits in the picture. Then the recordings, one for each thing that has to be heard.
10. **The television look, the two cards and the ending,** all rendered in Bloodshot.

An AI agent wrote the prompts and the scripts, and made the cut. It can measure a sound but not hear it, so a person listened and chose.

## The models and tools

| For | We used |
|---|---|
| Sheets, pictures, storyboards | GPT Image 2.5 Sunburst |
| Clips | Kling 4.5 (preview), in 480p, two clips in 1080p |
| Music and jingles | ElevenLabs Music v2.5 |
| The drone and the static | ElevenLabs Sound Effects v2 |
| The crowd that shouts the name | Seed Audio 1.5 |
| Cut, look, cards and ending | [Bloodshot](https://github.com/anomalyco/bloodshot) |
| Sound mix | Python with NumPy, and FFmpeg |

All models ran at [fal](https://fal.ai).

## What it cost

**About $37 for the models, counted from their prices in December 2026.** About $20 of that went into a first version made of single shots, and almost none of it is in the film. The two cards and the crowd came later and aren't counted.

| One | Price |
|---|---|
| Sheet, picture or storyboard | $0.05 to $0.10 |
| Whole scene in 480p | $0.75 to $0.95 |
| Second of video in 1080p | $0.25 |
| Minute of music | $0.60 |

## What we learned

### Pictures and clips

- **Make whole scenes, not single shots.** A clip with its cuts inside keeps the light, the place and the movement together. Single shots never fit each other.
- **Draw a storyboard first.** A mistake in it costs seven cents, and a mistake in the scene almost a dollar.
- **Direct, don't describe.** Say for each shot where we are, what the camera does, what the body does, and what it should feel like. Give the whole scene one direction in which everything moves.
- **Cut in the middle of a movement.** Everybody already moves in the first picture of a shot.
- **Say what you want, not what you don't want.** Name the colors that matter, and say in every shot where the light comes from.
- **Order one second more than you need.** The first second can show your pictures as a collage.
- **Paint the last picture too** when something has to end exactly right, like the wink.
- **For a model sheet, ask for a new design,** not for the same drawing in another style. Make one sheet first, and use it as the example for the others.
- **Don't zoom into 480p.** The tape and the tube hide how soft it is, but only at full size.

### Sound

- **The music model doesn't keep exact times.** Measure where the hits are, and move the piece until they fit.
- **Order material, not a finished song:** separate cues with clean ends.
- **Hide the joins.** Use long crossfades, or cut at a hit, a held note or a change of mood.
- **Don't fake a pause by turning the music down.** A filter that takes away the high tones sounds as if it were far away.
- **Take real recordings for things that people know,** like wood, glass and metal.
