# In a terminal

**The clankemon on your desktop also shows in your terminal, next to your agent.** It's a small drawing typed with symbols: about 6 lines and 20 characters, in three or four colors. It does what the one on your desktop does, so there's nothing to set up for it.

```
         !
 \       _..._
  \  o  /|||||\
  .\_|_.'|||||'   __
 ( O O   `'''  \_/  }
  \_-__,-.___,-.___/
    U  U    U  U
      Lugger, level 24
```

## How you see it

**In the settings, under *Desktop and sound*, *Copy* gives you the command for your terminal.** You paste it there, and a small pane opens beside you. If you have an agent in WSL, there's a second button, because the path is another one there.

| Command | What it does |
|---|---|
| `clankemon-hook show --pane` | Opens a small pane beside you, or below if your terminal is narrower than 90 columns, and shows it there. You stay where you are |
| `clankemon-hook show` | Shows it in this terminal, until you press `q` or Ctrl+C. Then what was there before is back |
| `clankemon-hook show --file` | Says where [the file](#the-file-for-whoever-shows-it) is that it shows |

`clankemon-hook` lies next to `clankemon`, and isn't in your `PATH`. That's why the button copies the whole path.

| Part | How it works | Status |
|---|---|---|
| **Who's there** | The same one as on your desktop. An egg takes its place while it matures, unless you chose to always see your clankemon. Of two, only the first one | Works |
| **What it does** | It blinks, works along, needs you, celebrates, is stuck and sleeps, like on your desktop | Works |
| **Its look** | Its rare colors, gold, and a rainbow for a holo. [Other traits](colors-and-traits.md) don't show | Works |
| **Its name and level** | Below it. The name goes first when there's no room | Works |
| **[A new level](growing.md#a-new-level)** | It hops, and for five seconds, it says "Level 7!" instead of its name | Works |
| **When Clankemon isn't running** | It says so, waits, and shows it as soon as you start Clankemon | Works |
| **Colors** | All 16 million, or 256 if your terminal doesn't say that it can do more. None with `NO_COLOR` | Works |
| **In tmux,** also in WSL with Clankemon on Windows | A pane of 30 columns. In WSL, take the command from the settings: it tells Windows that you're in tmux. Without that, `--pane` says what else works | Works |
| **In Windows Terminal,** also from WSL, **WezTerm, Zellij and kitty** | A pane too. kitty only allows it with `allow_remote_control yes` in its settings | **Not tried.** The commands are only from their docs, because we have none of them. Expect that one of them needs a correction |
| **`show` in WSL,** with Clankemon on Windows | Windows shows it there, also in tmux. What was there before isn't back afterwards, and the cursor stays visible in the corner | Works |
| **In any other terminal** | `--pane` says what to do: open a split yourself, and start `show` there | Works |
| **Inside of Claude Code** | It stands [beside your prompt](#in-claude-code), if you turn it on | Works |

- **It costs no tokens,** because no model reads it, and next to no computing time. It looks at the file four times a second, and only draws the lines that changed.
- **It puts your terminal back,** also when it's stopped from outside.
- **What your agent runs on each event is as quick as before.** It's the same small program, but `show` only starts when you ask for it.

## In Claude Code

**The one on your desktop also stands beside your prompt in Claude Code, and moves there.** It's a mod in `mods/claude-code/clankemon`, about 400 lines, that plays [the file](#the-file-for-whoever-shows-it).

![Claude Code with Luggernaut at the right of the prompt: it raises its hand, with a "!" above its head and its name below](../images/terminal-claude-code.png)

### Turn it on

**In the settings of Clankemon, below Claude Code, there's a switch: *Show next to the Claude Code prompt*.** It's off until you click it, and only there once Claude Code is connected.

- **You see it in every new session.** In one that's already open, type `/reload-plugins`.
- **`/clankemon` hides it and shows it again,** and that choice stays. `/clankemon on` and `/clankemon off` work too. If you don't see it, the command says why.
- **Turned off, it's gone at once,** also in open sessions. Disconnecting and uninstalling turn it off too.

**The switch puts one folder into `~/.claude/skills/clankemon`, and changes no settings.** Claude Code loads a folder there by itself. After an update of Clankemon, the folder gets updated too. It works the same in WSL. If you have a skill of your own with that name, we don't touch it, and say so.

### What you see

| When | What's there |
|---|---|
| **There's room** | All of it, with its name below. The prompt gets narrower by its width, and never below 60 columns |
| **Text would be behind it** | Only its face, three lines high, beside the prompt. What it does is a sign beside its name, such as `!`. When the place was free for a moment, it gets up again |
| **A narrow terminal,** such as 80 columns with a large one | Only its face |
| **Below about 70 columns** | Nothing |
| **Claude Code asks you something** | Nothing. The question takes its place |
| **Clankemon isn't running, or the file is broken** | Nothing. It comes by itself, 5 seconds after Clankemon starts at the latest |
| **The file is for a newer mod** | Nothing, and `/clankemon` says why |

**It never covers what you read.** Claude Code tells the mod where there's text behind it.

**The weak point: in the session that asks for permission, you don't see its hand go up.** Claude Code takes everything beside the prompt away while it asks. You see the hand in your other sessions and on your desktop.

### Why there

| Place | Why, or why not |
|---|---|
| **Beside the prompt** | **This one.** It takes no line from the conversation. Only in the fullscreen layout, which is the usual one |
| **A band above the prompt** | Up to 9 lines less for the conversation, all the time |
| **A pane at the side** | It takes its columns from the conversation, and without asking, it only opens in a window of 110 columns or more |
| **The old layout** (`/tui classic`) | Nothing. There's only the band, and a command that says so |

### What it can do, and what it can't

- **It reads one file, and sends nothing.** In WSL, it also looks which folders are in `C:\Users`, to find the file. It writes one thing: if you hid it.
- **It hears nothing of your session.** What the clankemon does comes only from the file.
- **It costs no tokens.** We looked at what Claude Code sent: nothing of it is in there. Only if you type `/clankemon`, the model is told that you typed that, as with every command.
- **It needs about 1% of one processor core for each session,** 2% with a holo, and hardly anything when you hid it. It looks at the time of the file once a second, and every 5 seconds when Clankemon isn't running.
- **From Claude Code 2.1.356 on.** That's the oldest one we tried. With an older one, the switch says which version you need, and changes nothing.

### What we tried, and what nobody has seen

**It ran in the real Claude Code 2.1.358 and 2.1.356, in tmux in WSL, with a pretend AI model.** So we saw it at 80 to 110 columns, while text came in, scrolled back, with a question, and turned on and off. Once, Clankemon ran on Windows meanwhile, and its egg hatched beside the prompt. The mod's own tests are in `mods/claude-code/clankemon/tests`: `claude plugin test mods/claude-code/clankemon`.

**Nobody has seen it yet:**

- With a login and a real model.
- In a Claude Code on Windows itself, on a Mac, or on a Linux without Windows.
- In WSL with the file in your own folder on Windows. We told it which folder to use, and only our tests let it search.
- A click on the switch. We saw it in the window, and a test turned it on and off in WSL.
- In the desktop app of Claude. There's room for it there too, but it's only for the terminal for now.

## The file, for whoever shows it

**`clankemon` writes `~/.clankemon/terminal/now.json` each time that something changes:** somebody else or an egg is on your desktop, it looks different, reached a new level, or does something else. So a player has three things to do: read the file when it changed, take the pictures of what it does now, and show each one as long as it says.

```json
{
  "version": 1,
  "is_running": true,
  "who": "clankemon",
  "kind": "tugg",
  "form": "baby",
  "name": "Lugg",
  "level": 3,
  "does": "needs-you",
  "wide": 11,
  "high": 5,
  "moves": {
    "idle": [ … ],
    "needs-you": [
      { "ms": 600,
        "lines":  ["      !    ", "  ' _..    ", …],
        "colors": [[1, 2, 1, "#8899aa"], [1, 4, 1, "#d6d6e4"], …] },
      { "ms": 300, "lines": […], "colors": […] }
    ]
  }
}
```

| Field | What it says |
|---|---|
| `version` | 1. If it's higher, an old player can't show it, and should say so. New fields don't change it, so ignore what you don't know |
| `is_running` | After you quit Clankemon, it's `false`, and there are no pictures anymore. [After a crash](#after-a-crash) it's still `true` |
| `who` | `clankemon`, `egg` or `nobody` |
| `kind`, `form` | Such as `tugg` and `baby`, `grown` or `last`. Only for a clankemon, like the next two |
| `name`, `level` | The name that you gave it, or the one of its kind. It can have any letters. `level` is missing if it isn't one of yours |
| `says` | A few words that are only there for a moment, such as `Level 7!`. Show them instead of its name. It's missing most of the time |
| `does` | `idle`, `working`, `needs-you`, `stuck`, `celebrating` or `sleeping`. An egg does the same, and `hatching` too |
| `wide`, `high` | How large all pictures in the file are: at most 28 by 9. The first line is mostly empty, for signs such as `!` |
| `moves` | The pictures of each movement. Show those of `does`, one after the other, and then from the start. If there are none with that name, take `idle`, which is always there |
| `ms` | How long a picture stays, in thousandths of a second |
| `lines` | The text, always `high` lines with `wide` characters. Only ASCII |
| `colors` | Which characters have a color: the line, the column, how many, and the color. Both count from 0. Whatever isn't in it has the color of the terminal's own text |

- **The file is replaced as a whole,** so you never read half of it. Looking at its time a few times a second is enough. Don't keep it open.
- **The colors can be read on a dark and on a light terminal.** Its rare colors and gold are in them, and a holo has more pictures, in which a rainbow runs over it. Other traits don't show.
- **Nothing in it is about your work:** no folder, no project, no message, no agent.
- **It's always the one that you see on your desktop.** So while an egg matures, it's the egg, unless you chose to always see your clankemon. The egg has its own colors, but nothing says who's in it. After it hatched, whoever was in it is there for a moment.
- **Where it is:** in `CLANKEMON_HOME` if that's set, otherwise in `.clankemon` in your home folder. If Clankemon runs on Windows and your agent in WSL, it's the home folder of Windows, such as `/mnt/c/Users/you/.clankemon`. `clankemon-hook show --file` prints the path for the place where you start it.

### After a crash

**While Clankemon runs, the file is never older than 30 seconds:** if nothing changes, `clankemon` gives it a new time. So when it's older than 90 seconds, Clankemon isn't running, whatever `is_running` says.

- **When the computer wakes up,** the file can be too old for 2 seconds. So wait for 5 seconds before you believe it.
- **A time in the future is fine.** Clocks get changed, and the one in WSL can be late.

## How they're drawn

**All of them are in one text file: `crates/clankemon-art/data/typed.txt`.** A script can't draw them well enough, so an AI model typed each one once. For a new one, you type them right into that file. A test in `clankemon-art` says who's missing, has no eyes, or is too large. Each one is its picture as you'd type it, and below it the same shape again with a letter wherever a character isn't in the main color: `e` for its eyes, `s` for what's special, `x` for one more color. The four colors are in its first line, and come from its drawing.

**Only ASCII is used.** Every character is one column wide in every terminal and font, and a mod of Claude Code accepts them. It also reads without any colors.

**`typed.rs` in `clankemon-art` makes the movements from that one picture:**

| Movement | What changes |
|---|---|
| Standing there | It blinks: its eyes are `-` for a moment |
| Working | `.`, `..`, `...` above its head |
| Needs you | Eyes `O`, and a `!` that blinks |
| Celebrating | It hops up by a line and down again, eyes `^`, a `*` |
| Stuck | Eyes `x`, and a `?` |
| Sleeping | Eyes `-`, and `z`, `zZ`, `zZz` |

**An egg has one shape for all,** in the colors of its shell and its pattern. It lies still, wobbles while your agent works, and shows the same signs. With its last hint it gets a crack and becomes restless.

**Colors are made readable on a dark and on a light terminal:** one that's too dark is made lighter, and one that's too light is made darker. Webbelle is black, so in a terminal it's gray.

**Sizes:** a baby is about 8 to 11 characters wide and 4 or 5 lines high, a grown-up up to 21 wide and 6 high, a last form up to 28 wide and 8 high. The colors are in the first line of the baby, and the forms after it keep them.

**To look at them:** `cargo run -p clankemon-art --example terminal -- coily grown idle --mode hand`. What else that can do is at the top of the example.

**They aren't polished.** Nobody compared each one with its drawing. The big shape, the eyes and one special thing are there; a few have colors a character off.
