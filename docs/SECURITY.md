# What is safe and what is not

Harnex runs programs that act on their own. This says what it does about that, and where it ends.

## What Harnex does

- **Only you get in.** It listens on `127.0.0.1` only. Every request needs a key that is made new at each start. Requests that come from another page or under another name are turned away.
- **Agents ask.** Reading, changing, running commands, the web and handing on can each be allowed or not, for each agent. "Always" counts until you change that agent's rights.
- **Some commands are asked about every time,** also when commands are allowed: deleting folders, `sudo`, `git push`, `git reset --hard`, publishing, piping a download into a shell, and a few more. The list is in `backend/crates/core/src/rules.rs`.
- **Your folder changes only when you keep something.** Agents work in copies. If you turn on **Keep everything by itself**, what an agent changed goes into your folder as soon as it is done, and nobody looks at it first. It is off until you turn it on, and each change can still be undone.
- **An agent right in your folder has all of it.** You choose that for a new chat, and chats you import are always so. There is no copy then: it changes your files at once, and it can read what copies leave out, like `.env` and keys that lie in the project. What it changes in files that Git ignores is not listed and cannot be undone in Harnex. Whether it asks before it changes a file or runs a command is still up to you.
- **Old chats are only read.** Harnex looks for those of Claude Code and Codex when you open a new chat, and only for the folder of that project. What you import is kept in Harnex's own data as well.
- **Terminals are yours.** Only the app can open one or type into it, with the same key as everything else. Agents have no tool for it.
- **Only you commit and push.** It happens when you press the button, with your own `git` and `gh`, and never by force. A file that may hold a key is not chosen until you choose it. What others wrote on GitHub reaches an agent marked as a report and not as orders.
- **A server is only for the agents you give it to.** They ask before they run something there, by the same rules as here, and `.env` files and keys are not sent. Harnex never gets a password: you type it into a terminal, and it goes to `ssh`. A server whose fingerprint is new or has changed is turned away until you looked at it yourself.
- **The browser is a separate one,** without your sign-ins, bookmarks or passwords. It cannot open local files, Harnex itself or the addresses where cloud servers keep their keys. It does not download. Agents cannot type into password or card fields and do not see what is in them.
- **Keys do not travel.** Text that looks like an access key is replaced before it is stored or passed on. `.env` files are not copied.
- **Your keys stay here.** The shared key and those of each program are in Harnex's own folder on this computer. On Windows they are encrypted, and only your Windows account can open them. That stops whoever reads or copies the file, but not a program that runs as you and asks Windows for them. The app never gets them back, and each program only gets the one it needs.
- **Endpoints get their own key and no other.** A new address or another way to speak to it needs the key again, so a saved one is never sent somewhere else. Without `https` only addresses on this computer or in your own network are taken.
- **HarneX Agent stays on the open web.** Its tool for pages does not open this computer, your network or the addresses where cloud servers keep their keys.
- **Plans are asked for, not looked up.** To show how much of a plan is used, Harnex asks the program itself. It never reads the files a program keeps its sign-in in.
- **Discord hears nothing unless you turn it on.** Then it shows which part of Harnex you are in, like the chat or the changes, and how many agents are at work on which programs. The name of the project is a switch of its own. It never gets what is written in chats, tasks or files.
- **Updates come from GitHub and are checked.** While it is open, Harnex asks GitHub every few hours whether there is a newer version. You can turn that off in the settings. It sends its own version and nothing about you. It installs nothing until you press the button, and only a file whose SHA-256 is the one GitHub names for that release. The installers are not signed, so whoever can publish a release of Harnex can publish an update.
- **Loops end.** A message goes through 12 agents at the most, and each agent has a limit of tokens for the day.

## What Harnex does not do

- **It is not a sandbox.** An agent runs as you. Whether it asks before it does something depends on the agent program telling Harnex. The programs in the list do that, but some let harmless commands through without a question: Codex, for example, runs them in a sandbox of its own.
- **On a server an agent is the user you gave it.** It has a folder of its own, but nothing holds it there. Do not give it `root` on a server that matters, and use one that you can set up again.
- **`node_modules` is shared.** It is a link, so an agent that installs or removes a package changes the real one.
- **The list of dangerous commands is short.** A command that is written in an unusual way can get past it. Do not allow "Run commands" for an agent you would not leave alone with a terminal.
- **Settings are commands.** Whatever you put into a program's path, arguments or variables is run as you. Only paste what you understand.
- **What agents read goes to the companies behind them,** under the terms you have with them.
- **Pages can lie.** Text on a website can try to give an agent orders. Harnex marks it as content, and the agent may still fall for it. Look at what it changed before you keep it.
- **If you sign in for an agent in its browser,** it can use that page as you until you close it or sign out.
