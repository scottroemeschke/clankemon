# Clankemon in Claude Code

**The clankemon on your desktop also stands beside your prompt,** and does there what it does on your desktop. `/clankemon` hides it, and shows it again.

- **It reads one file,** `~/.clankemon/terminal/now.json`, which Clankemon writes. If you use WSL, it looks for it in the folders of the people on your Windows too.
- **It sends nothing,** starts no programs, and writes only one thing: if you hid it.
- **It never sees your work:** no messages, no files, no commands. Claude never reads what it shows, so it costs no tokens. Only if you type `/clankemon` does Claude Code tell the model that you typed that, as with every command.

It needs Claude Code 2.1.356 and its fullscreen layout, which is the usual one. When Clankemon isn't running, you see nothing of it.

**To turn it on,** open the settings of Clankemon, and turn it on below Claude Code. To try it from here: `claude --plugin-dir mods/claude-code/clankemon`. How it works is in [the docs](../../../docs/program/terminal.md#in-claude-code).
