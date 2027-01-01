# Connecting your agents

**Clankemon watches the agent that you already use.** You press *Connect* once, and from then on the agent tells it what it does. It only watches: it can't change anything that your agent does.

![The settings: Claude Code, which isn't connected yet, with the button Connect. Below it is the folder blacklist](../images/program-agents.png)

| Agent | Oldest version | After you connect it | Status |
|---|---|---|---|
| **Claude Code** | 2.1.139 | Open sessions may need a restart | Works |
| **Codex** | 0.164 | Codex asks about new hooks. Choose *Trust all and continue* | Works |
| **OpenCode** | 1.16 | Open sessions may need a restart | Works |
| **The same ones in WSL,** such as *Claude Code in Ubuntu* | The same | The same | Works |
| **pi** | 0.80.4 | Open sessions need a restart, or `/reload` | Works. Tried with 0.80.5 and 1.12.0, on Linux |
| **Qwen Code** | 0.29.2 | Open sessions need a restart | Works. Tried with 0.32.0, on Linux |
| **GitHub Copilot CLI** | 1.0.67 | Open sessions need a restart | Works in our test with 1.0.129, on Linux. [Nobody has tried it with a GitHub account](#what-nobody-has-tried-yet) |
| **Antigravity CLI** (was Gemini CLI) | 1.5.4 | Open sessions need a restart | Works in our test with 1.6.4, on Linux. [Nobody has tried it with a Google account](#what-nobody-has-tried-yet) |
| **Grok Build** (was Cursor) | | | Not yet. Trying it needs a paid account |

## In the terminal and on the desktop

**Many agents have a desktop app too, and most of those read the same settings.** So you connect an agent once, and that counts for both. [The website](https://clankemon.dev/#agents) shows this table in short. There, everything that isn't *Tried* is marked as new, and what we don't know isn't there.

| Agent | In the terminal | Desktop app | Where that's from |
|---|---|---|---|
| **Claude Code** | Tried | **Claude:** tried on Windows | [Anthropic](https://code.claude.com/docs/en/desktop#shared-configuration): in local sessions, both read the same files, and hooks "apply to both" |
| **Codex** | Tried | **ChatGPT,** where Codex is now: should work. You allow our hooks under *Settings*, *Hooks* | [The hooks](https://learn.chatgpt.com/docs/hooks) name the desktop app, and [on Windows](https://learn.chatgpt.com/docs/windows/windows-app), it has the same folder as the terminal |
| **OpenCode** | Tried | **OpenCode:** should work | Plugins run in [its server](https://opencode.ai/docs/troubleshooting), the desktop app has one of its own, and [our folder](https://opencode.ai/v2/docs/plugins) counts for all. No page says it in one sentence |
| **GitHub Copilot** | In our test | **GitHub Copilot:** unknown | [GitHub](https://docs.github.com/en/copilot/concepts/customizations/hooks) only names hooks in a project and in plugins for the app, and ours is in your own folder. [The page of VS Code](https://code.visualstudio.com/docs/agent-customization/hooks) says that the app and the terminal share their hooks |
| **Antigravity** | In our test | **Antigravity:** should work | [Google](https://antigravity.google/docs/hooks) names the same file for the app, the terminal and its editor |
| **pi** | In our test | There's none | [Its docs](https://docs.earendil.com/pi/latest) only have the terminal |
| **Qwen Code** | In our test | **Qwen Code:** should work | The app [starts the `qwen` that comes with it](https://github.com/QwenLM/qwen-code/blob/main/packages/desktop/README.md) as `qwen serve`, and [hooks run there too](https://qwenlm.github.io/qwen-code-docs/en/users/features/hooks/) |

- **Tried** means with the real agent. **In our test** means with a pretend AI model, [as below](#what-nobody-has-tried-yet). **Should work** means that only its maker's docs say so, as of December 26, 2026.
- **The desktop app of Claude is the only one we've tried,** every day, on Windows. We haven't tried the others, and neither if a click finds their window. It should: we look for the window of the program that started the agent.
- **A desktop app brings its own version of the agent.** We only see the version of the one in your terminal, so we can't warn you if the app's is too old.
- **WSL is about the terminal.** The apps of Claude, ChatGPT and GitHub Copilot can run an agent in WSL too, and we don't know if our hooks run there.
- **Work in the cloud doesn't count.** It runs on another computer, without our hooks.

**In an editor, nobody has tried it either.** The makers say that these read the same settings: [Claude Code in VS Code and JetBrains](https://code.claude.com/docs/en/settings), [Codex in its extension](https://learn.chatgpt.com/docs/config-file/config-basic), [Copilot in VS Code](https://code.visualstudio.com/docs/agent-customization/hooks), and [Antigravity in its own editor, JetBrains and Zed](https://antigravity.google/docs/hooks). The website doesn't mention them.

## What each one doesn't tell us

**We only show what an agent says, and never guess.** The first two lines are also in the window, below the agent.

| Agent | What you don't see |
|---|---|
| **GitHub Copilot** | That you stopped it or refused something. Until your next message, it looks as if it still works |
| **Antigravity** | That it needs your permission, or that you stopped it. It raises its hand only for a question. We notice the end of a session by ourselves |
| **pi** | pi never asks for permission. A plugin of yours can ask you something, and then the hand goes up, from pi 0.84.4 on |
| **Qwen Code** | That you stopped it while the model was still thinking. Stopping a command works |

**Copilot and Antigravity wait until our program is done.** That takes a few thousandths of a second, and never longer than a second. The others don't wait.

## What nobody has tried yet

**The four new ones ran for real, but with a pretend AI model on our own computer.** So their hooks, their files and what they report are real. Nobody has used them with a real model, and nobody has used them on Windows or a Mac. There, only our own tests ran.

| Agent | What you need to try it |
|---|---|
| **GitHub Copilot CLI** | A GitHub account. [The free plan is enough](https://docs.github.com/en/copilot/get-started/plans): GitHub says that all plans include Copilot CLI. It has a limit for each month, and picks the model itself |
| **Antigravity CLI** | A Google account, or a key for Gemini |
| **pi, Qwen Code** | A key for a model, such as the one for OpenRouter |

**Try these four things:** send a message, let it ask you for permission, let a command fail, and stop it. For Copilot's agent in VS Code, we haven't tried anything. It reads the same folder, so it may work.

## What you can do

- **Connect** adds our part to the agent's own settings, and leaves everything else as it was.
- **Disconnect** takes out only our part.
- **Claude Code can also show your clankemon beside its prompt.** The switch for it is right below in the settings, and [how it looks](terminal.md#in-claude-code) is on its own page.
- **You can connect several.** They all feed the same collection.
- **You can name folders that it never looks at.** The *Folder blacklist* is [below your agents](window.md#settings), and it counts at once.
- **The "i" next to each one** explains what connecting does, before you press the button.

![Claude Code with its explanation open: what changes, what Clankemon reads, what it can't do, and how to undo it](../images/program-explained.png)

It has these parts, with the real paths on your computer:

| Part | What it says |
|---|---|
| **What changes** | The one file that we add our part to |
| **What Clankemon reads** | Your messages, the commands and files that the agent works with, errors, and its answers |
| **What Clankemon can't do** | It can't change or stop anything. If the agent waits for our program, it says so. It adds nothing to what the model reads, and uses none of your tokens |
| **How to undo it** | *Disconnect* takes out only our part. Uninstalling does that too |

Copilot and Antigravity have a fifth one, *Limitations*: what they don't tell us.

## What you see when you connect

| When | What it says |
|---|---|
| **Before** | A gray dot, and the button *Connect* |
| **While it connects** | The dot is yellow, and the button turns. It takes a second or two |
| **Right after** | The dot is green. Below the name is what you still have to do in that agent, such as "Open sessions may need a restart." |
| **After its first message** | "Last activity: 2 minutes ago" |
| **It's too old** | Which version you have, and the command that updates it |
| **It didn't work** | "Claude Code wasn't changed", right there at the agent, and the reason. Your settings are as before |

**If the first message never arrives,** "Last activity" doesn't appear. Then your company may block hooks, or the session has to be restarted.

## Good to know

- **The list only shows what's installed.** If it finds nothing, it shows all that we know.
- **An agent in WSL is only listed while that Linux runs.** It looks once, when the window opens.
- **Only work that it sees counts.** What you do while the program is closed is lost, and after a start it only knows a session once something happens in it.
- **If your company only allows its own hooks,** connecting has no effect. You only notice because "Last activity" never appears.
- **Grok Build runs the hook that we put into Claude Code's settings,** all by itself. There, our hook does nothing, so its work isn't counted as Claude Code's. The same goes for Copilot, when you work right in your home folder.
- **`claude -p`,** so Claude Code in scripts, often ends before it can report that it's done. So these turns may not count.
- **What each agent reports** becomes one of the events in `crates/clankemon-events/src/event.rs`, which are the same for all.

> **Under the hood:** the agent runs `clankemon-hook.exe` on each event. It prints nothing, always succeeds, and gives up after a second. Only Antigravity wants an answer, and gets `{}`, which says nothing. So your agent goes on even if the program isn't running.
