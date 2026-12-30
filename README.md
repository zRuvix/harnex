# Harnex

**Many agents. One project. You decide what stays.**

[![Download](https://img.shields.io/github/v/release/zRuvix/harnex?label=download&color=f0461f)](https://github.com/zRuvix/harnex/releases/latest) [![Check](https://github.com/zRuvix/harnex/actions/workflows/check.yml/badge.svg?branch=main)](https://github.com/zRuvix/harnex/actions/workflows/check.yml) [![MIT license](https://img.shields.io/badge/license-MIT-363636)](LICENSE)

![Four agents on the canvas, connected by wires](docs/media/canvas.png)

Claude Code, Codex, Antigravity, OpenCode, Pi and 16 more, all in one app on your own computer.

There is also one of its own, HarneX Agent, which works with any model you give it. The others are the real programs, each with a chat of its own. Run as many as you like on the same project. They work side by side, each in a copy, and share when it helps: files, pictures and changes go from one to another, on the canvas or in the chat. Whatever they change waits for you, line by line, before it reaches your folder.

## Download

**[Get Harnex for Windows, macOS or Linux](https://github.com/zRuvix/harnex/releases/latest)**. You also need [Git](https://git-scm.com). On Windows the installer needs no administrator.

The files are not signed yet, so Windows may say that it protected your PC: press **More info** and **Run anyway**. The ones for macOS and Linux are built and tested by GitHub, but nobody has tried them by hand yet. [What is new](CHANGELOG.md).

Closing the window leaves Harnex beside the clock: agents go on, and it is back at once when you press the icon. Out of sight it gives its memory back. A right click on the icon quits it, starts it with your computer, or makes closing really close it. On Linux it closes for real unless you choose otherwise there.

## Agents

Harnex runs the programs you have. For example:

```sh
npm install -g @anthropic-ai/claude-code
npm install -g @openai/codex
npm install -g opencode-ai
```

It uses the sign-in they already have and never sees your password. Or put in one key for all of them, under Settings. [All programs, and what was tried with each](docs/PROGRAMS.md).

## Build it yourself

You need [Rust](https://rustup.rs) 1.99 or newer and Git. For pull requests you also need [GitHub's `gh`](https://cli.github.com), signed in.

```sh
cd native && cargo run --release
```

On Windows that also needs the C++ build tools, and on Linux `libasound2-dev`.

`npm run installer` makes an installer for the system you are on and puts it in `native/target/release/bundle`. Only that needs [Node.js](https://nodejs.org), 22 or newer.

`cargo run -p harnex-server -- doctor` in `backend/` shows what is on your computer.

## HarneX Agent

The agent that is a part of Harnex. It needs no other program, only a model. Open **Settings, Programs, HarneX Agent** and add an endpoint: OpenRouter, Anthropic, OpenAI, Google, xAI, Ollama, or any address that speaks chat completions, Responses, Anthropic's Messages or Google's Gemini. Add as many endpoints as you like and pick several models at each. All of them are in the list under a chat.

- **Tools:** read, find, edit and write files, run commands (also in the background), search the web, open pages, keep a plan, and every MCP tool it is given. What does not get in each other's way runs at the same time, and reading begins while the model still writes.
- **Helpers:** up to eight at once, each with its own context, and on a quicker model if you choose one.
- **Long work:** it sums up when a conversation gets too long, tries again when an endpoint stumbles, goes on with a second model if you set one, and notices when it goes in circles.
- **Yours:** it reads `AGENTS.md` and `CLAUDE.md`, skills, helpers of your own and hooks.

It looks things up with DuckDuckGo, so searching needs no key. [How it works](docs/ARCHITECTURE.md#harnex-agent).

## What is in it

![A change of an agent, line by line, with keys to keep it or undo it](docs/media/changes.png)

- **Chats:** one for each agent. See its steps, its plan and its helpers, choose the model, the effort and how freely it works, and stop it at any time.
- **Canvas:** the same agents as cards. A wire means that two can share. Drag a file onto one to give it to them.
- **Files:** pictures and files that agents make and give to each other, and short facts all of them know.
- **Browser:** the page an agent uses, live. It glows while the agent is on it. Take control at any time, and hand it back.
- **Changes:** what each agent changed. Keep it, undo parts of it, or send it back with notes on single lines. What you kept can be undone later. Then commit it, push it and open the pull request, and let an agent fix a failed check.
- **Race:** give the same task to up to four agents or models at once. See what each of them made side by side, and keep the best.
- **Second look:** let another program or model read a change before you keep it. What it finds goes back to the one who wrote it with one press.
- **In a copy or in your folder:** an agent works in a copy, or right in the folder of your project when you say so. Either way you can undo what it changed.
- **Old chats:** import those you had with Claude Code and Codex in the same folder, and go on where you stopped.
- **Servers:** add a VPS over SSH, and agents build, test and run things there. Files are still changed in a copy here, and wait for you as always.
- **Tasks:** what should still be done, for anybody or for one of them.
- **Terminal:** your own, under every page, with Ctrl and `` ` ``. In the project or in the copy an agent works in. What runs in it goes on when you put it away.
- **Usage:** tokens for each agent, with a limit for the day. How much of your Claude, Codex, Grok and Antigravity plans is used is always in sight at the bottom left. Press it to see every limit and when it starts again.

## A server of your own

Open **Settings, Servers** and add its address. A name from your `~/.ssh/config` works too. Harnex looks whether it gets in, and helps when it does not: it opens a terminal in which you type the password once, and your key is there from then on. Harnex itself never sees the password.

Then choose the server when you start a chat, or beside the chat later. The agent gets a folder of its own there. What it changed goes there right before a command runs, it can fetch files back, and it can open a port of the server here to look at the page in the browser. It needs a Unix server with `tar`, and `ssh` on this computer. Windows 10 and newer have it.

## Where things are

```
Harnex/
├── native/            The app: Rust, drawn by Rune, without a web page
│   ├── src/
│   │   ├── pages/     A folder or a file for each page
│   │   ├── shell/     What is around the pages: the list, the bar, what comes up
│   │   ├── ui/        What pages are made of, and how it moves
│   │   ├── state/     What the window knows, and what it hears from the engine
│   │   ├── engine/    The way to the backend
│   │   ├── desktop/   The place beside the clock, notifications, the start with the computer
│   │   ├── sample/    A made-up project, for pictures and tests
│   │   └── tests/     The window, pressed and typed in
│   ├── assets/        Fonts, icons and logos
│   ├── icons/         The icon of the program
│   ├── installer/     The one for Windows
│   └── scripts/       Makes installers, and measures
├── backend/           The Rust workspace
│   └── crates/
│       ├── core/      What an agent, a task and a rule is
│       ├── store/     SQLite, and the shelf for files
│       ├── agents/    Starts agents and speaks their protocol
│       ├── browser/   The browser agents share
│       ├── work/      A copy of the project for each agent, and reviews
│       ├── engine/    Brings all of it together
│       └── server/    The tools for agents, and an API
└── docs/              How it works
```

- [How it works](docs/ARCHITECTURE.md)
- [Programs and their settings](docs/PROGRAMS.md)
- [What is safe and what is not](docs/SECURITY.md)
- [The API](docs/API.md)
- [Working on it](docs/DEVELOPMENT.md)

## Contributing and license

See [CONTRIBUTING.md](CONTRIBUTING.md). Harnex is released under the [MIT license](LICENSE). What that means when you use it is in the [terms](TERMS.md). The names and logos of the agent programs belong to their makers.
