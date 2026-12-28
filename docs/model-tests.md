# Tests of AI models

**Before we chose a model, we tried a few with the same questions.** All of these tests are small, and from December 2026. The messages in them are invented, and not from real work. So they say which model is good enough, and not how good each one is in general.

| What it does | Our choice | Why |
|---|---|---|
| **Says what you worked on,** in the program | Clef Flash | Open source, cheap, and right often enough |
| **Draws a clankemon,** when we make one | Opus | It drew all of ours. We have no test that compares it with others |
| **Makes it move,** when we make one | DeepSeek V4.1 Flash | Much faster, nearly free, and it looks very similar |

## What did you work on?

**The model picks one of [49 kinds of work](design.md#the-49-kinds-of-work) for a turn.** That decides [which egg you find](program/ai-model.md). Our first test asked seven models about the same 68 turns:

| Model | Right, of 68 | Where it runs |
|---|---|---|
| **Jev** | 68 | A service |
| **DeepSeek V4.1 Flash** | 66 | A service |
| **Clef Flash** | 65 | A service |
| **Qwen 3.5, 9B** | 59 | Also on your own computer |
| **Ministral, 8B** | 52 | Also on your own computer |
| **Gemma 3, 12B** | 50 | Also on your own computer |
| **Gemma 3, 4B** | 33 | Also on your own computer |

- **A mistake isn't bad here.** You find another egg than you expected, and that's all. So a small model is fine if it's at least as good as Qwen.
- **We asked the small ones through OpenRouter,** and not on a real computer. How fast they are there, we don't know.
- **These numbers look better than they are,** because the questions were written with turns like these. With turns that nobody had tuned them with, Clef Flash is right in about 8 of 10, and Jev in 9 of 10. [That test, and what Clef Flash mixes up](program/ai-model.md#which-model)
- **Without any model, looking for words is right in about 6 of 10.** [How it guesses](program/ai-model.md#with-ai-turned-off)

**It also says if the work was delicate,** so that the folder isn't saved. Of 24 delicate turns, Clef Flash missed one, and Jev none. [More about that](program/privacy.md#whats-saved-about-your-work)

### What we learned about asking

- **Plain text works better than JSON for Clef Flash.** It's much surer then if something got done.
- **Longer meanings for the categories didn't help.** They were better with the turns that we tuned with, and not with new ones.
- **One question about everything is too much for a small model.** So there are four short ones about delicate work, and a weak yes to one of them is enough.
- **Keep turns that you never tune with.** With the others, everything looks better than it is.

### Try it yourself

**The turns are in `crates/clankemon-mind/examples/`.** This asks our model about all of them, and prints what's wrong. It needs a key for OpenRouter, and costs about 3 cents:

```bash
export OPENROUTER_API_KEY=…
cargo run -p clankemon-mind --example sort                                   # ours
cargo run -p clankemon-mind --example sort -- typesafe/jev-1.16 decides      # another one that only decides
cargo run -p clankemon-mind --example sort -- qwen/qwen3.5-9b                # one that writes, as on your computer
```

**If you change the words of a question,** write new turns for the last test.

## Who makes them move?

**The model never sees the drawing.** It gets a list of joints and what each one does, and answers when each one moves and how far. A program turns that into the movement, and corrects values that are too large. We let three models animate finished clankemon in the first round:

| Model | Time | Cost |
|---|---|---|
| **Opus** | About 18 minutes | The most by far |
| **Sonnet** | 6 minutes | About a third of that |
| **DeepSeek V4.1 Flash** | Less than a minute | 1 to 2 cents |

- **Opus and DeepSeek animated the same clankemon, Lugger,** and the two looked very similar next to each other. Sonnet had another one, so its result is harder to compare.
- **DeepSeek sometimes forgets** to open the eyes again after a blink, or to laugh in the jump. A program checks both. [What else helps](drawing/joints.md)
- **How it falls over isn't asked at all.** A program tries the joints and takes what lies flattest, or somebody writes the pose by hand.

**One clankemon took an agent about 9 minutes,** with its idea, its names, three drawings and the list of joints. That's the average of the first 15, and doesn't count the ones that were sent back.
