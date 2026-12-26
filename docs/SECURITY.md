# What is safe and what is not

Harnex runs programs that act on their own. This says what it does about that, and where it ends.

## What Harnex does

- **Only you get in.** It listens on `127.0.0.1` only. Every request needs a key that is made new at each start. Requests that come from another page or under another name are turned away.
- **Agents ask.** Reading, changing, running commands, the web and handing on can each be allowed or not, for each agent. "Always" counts until you change that agent's rights.
- **Some commands are asked about every time,** also when commands are allowed: deleting folders, `sudo`, `git push`, `git reset --hard`, publishing, piping a download into a shell, and a few more. The list is in `backend/crates/core/src/rules.rs`.
- **Your folder changes only when you keep something.** Agents work in copies.
- **The browser is a separate one,** without your sign-ins, bookmarks or passwords. It cannot open local files, Harnex itself or the addresses where cloud servers keep their keys. It does not download. Agents cannot type into password or card fields and do not see what is in them.
- **Keys do not travel.** Text that looks like an access key is replaced before it is stored or passed on. `.env` files are not copied.
- **Your keys stay here.** The shared key and those of each program are in Harnex's own folder on this computer. The app never gets them back, and each program only gets the one it needs.
- **Loops end.** A message goes through 12 agents at the most, and each agent has a limit of tokens for the day.

## What Harnex does not do

- **It is not a sandbox.** An agent runs as you. Whether it asks before it does something depends on the agent program telling Harnex. The programs in the list do that, but some let harmless commands through without a question: Codex, for example, runs them in a sandbox of its own.
- **`node_modules` is shared.** It is a link, so an agent that installs or removes a package changes the real one.
- **The list of dangerous commands is short.** A command that is written in an unusual way can get past it. Do not allow "Run commands" for an agent you would not leave alone with a terminal.
- **Settings are commands.** Whatever you put into a program's path, arguments or variables is run as you. Only paste what you understand.
- **What agents read goes to the companies behind them,** under the terms you have with them.
- **Pages can lie.** Text on a website can try to give an agent orders. Harnex marks it as content, and the agent may still fall for it. Look at what it changed before you keep it.
- **If you sign in for an agent in its browser,** it can use that page as you until you close it or sign out.
