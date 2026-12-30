# Install Clankemon on my computer

Clankemon is a free, open source desktop program (MIT). It watches my coding agent, and my work hatches creatures that I collect. Please check if it works on my computer and with my coding agent, and then install it for me. "I" and "me" are the person who gave you this text.

**Read these first, and work out the details for my computer yourself:**

- **What it is:** https://clankemon.dev/llms.txt
- **The project:** https://github.com/scottroemeschke/clankemon
- **Downloads:** https://github.com/scottroemeschke/clankemon/releases. Early versions are marked as prereleases, and GitHub's "latest" leaves them out. If there's no finished version yet, use the newest early one.
- **Which coding agents it works with, and from which version:** https://github.com/scottroemeschke/clankemon/blob/main/docs/program/agents.md
- **Installing, updating and removing it:**
  - Windows and WSL: https://github.com/scottroemeschke/clankemon/blob/main/docs/program/installing.md
  - Mac: https://github.com/scottroemeschke/clankemon/blob/main/docs/program/mac.md
  - Linux: https://github.com/scottroemeschke/clankemon/blob/main/docs/program/linux.md

## 1. Check if it works here, and change nothing

- **Where you run:** Clankemon has to run on the computer with my screen. If you're in a container, in the cloud or connected over SSH, stop and tell me.
- **My system:** Windows, macOS or Linux, its version, and the processor. In WSL, it's the Windows program that I need. It also watches agents in WSL. On Linux, check my desktop too.
- **My coding agents:** you, and others that you find here. Compare their versions with the list.

**Then tell me, and wait for my answer:**

- **Does it work here?** Name what doesn't work with my system or my agents, and what hardly anybody has tried yet. If it doesn't work at all, stop here.
- **How you'd install it:** which file and version, how big it is, and where it goes. Use the download if there's one for my computer, and build it only if there isn't.

## 2. Install it, after I say yes

- **Compare the file's SHA-256** with the one that GitHub shows for it. If they differ, delete the file and stop.
- **It has no paid signature,** so my system may warn me or block it. Tell me that before you start it. Leave every protection on. I decide, and I click.
- **Ask me again** before anything with `sudo` or an administrator, and before you install Rust, build tools or packages.
- **If something fails, tell me what it says.** Don't look for a way around it.

## 3. Let me connect it

- **I open Clankemon,** choose my first creature, and press *Connect* next to my agent. Don't edit my agent's settings yourself.
- **AI and usage statistics are optional, and my choice.** Never ask me for an API key.
- **Before that, tell me what comes next,** because open sessions of my agent may need a restart, and that may include you.
- **When I say that it's connected, check it:** `.clankemon/log.txt` in my home folder has a line with "you connected".

## 4. Tell me at the end

- Which version you installed, and where.
- How I update it, and how I remove it.
- What it sends, and what it doesn't: https://clankemon.dev/privacy
