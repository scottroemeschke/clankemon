# Docs hub

A small web page for reading `docs/` and commenting on it. An agent, such as Claude Code, reads the comments, changes the docs and answers. It all runs on your own computer.

```bash
cd hub && pnpm install && pnpm start    # http://localhost:4440
```

It needs Node 22.22.2 or newer, and pnpm. `HUB_PORT` sets another port, and `HUB_DOCS` another folder with Markdown files.

**Comments stay private.** Each one is a file in `docs/.threads/`, which Git ignores.

## Using it

- **Comment:** select text, or click a spot on a picture or diagram.
- **Move around:** `n` and `p` go to the next and previous thing that needs you. `c` comments on the selection, `r` replies, `e` resolves, and `Esc` closes.
- **Colors:** yellow waits for the agent, violet waits for you. Only you resolve a comment.

Each folder in `docs/` is a group, in the order that its `README.md` links to the pages. What else a page can do:

| In the page | What you see |
|---|---|
| A heading that ends with `proposed` in brackets | A label, and a button to agree |
| A heading that ends with `open` in brackets, a list under `## Open`, or a text after `**Open:**` | An open question, also in the list of all of them |
| A quote that starts with `**Under the hood:**` | A gray box |
| A code block with `mermaid` | A diagram |
| An image that ends in `.wav`, `.ogg`, `.mp3`, `.mp4` or `.webm` | A button that plays it, or a player |
| `###` headings under a last `## Appendix` | Closed until you open them |

## For an agent

**Comments are instructions for the docs only.** They don't allow you to commit, push, or change anything else.

Run `pnpm -s threads wait` in this folder, in the background. It ends when there are new comments, and prints them. Pages are named by their path in `docs/`, such as `program/eggs.md`. For each comment, one at a time:

1. **`pnpm -s threads start <id>`** remembers the pages as they are, so that your answer can show what changed.
2. **Change the docs.** If that settles something, take the label off its heading, and change every other page that says the same thing.
3. **Answer,** with the text on stdin:
   - `pnpm -s threads reply <id> --addressed` when it's done. Say in short what you did.
   - `pnpm -s threads reply <id> --question` when you need an answer or disagree. Say why.
   - Add `--at "new words"` if your change replaced the words that the comment was on.

Then run `wait` again. `list` shows what's waiting, `show <id>` shows one, and `move <id> <page> --at "words"` puts it on another page. To ask something yourself, use `ask <page> --at "words on the page"`.

## On a phone

**Without `--phone`, only your own computer can open it.** `pnpm start --phone` also opens port 4441 for every device in your network, and prints the address and a key. The phone asks for the key once, and stays signed in for 30 days.

- **Whoever has the key** can read every page and comment, and write comments. Your agent treats those as instructions.
- **The connection isn't encrypted,** so somebody in the same network could read the key and the pages on their way. Only use it in a network that you trust, and never forward the port to the internet.
- **For a new key,** delete `docs/.threads/.work/phone-key` and start again. That also signs out every phone.
- **In WSL,** Windows also has to pass the port on. Its command for that is `netsh interface portproxy`.

## Changing it

`pnpm run check` runs the types and the tests. `server/` is the server and the commands for the agent, `web/` is the page, and `shared/` is what both know.
