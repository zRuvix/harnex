# Harnex

**Many agents. One project. You decide what stays.**

Claude Code, Codex, Antigravity, OpenCode, Pi and 16 more, all in one app on your own computer.

Each agent is the real program, with a chat of its own. Run as many as you like on the same project. They work side by side, each in a copy, and share when it helps: files, pictures and changes go from one to another, on the canvas or in the chat. Whatever they change waits for you, line by line, before it reaches your folder.

## Start it

You need [Node.js](https://nodejs.org) 22 or newer, [Rust](https://rustup.rs) 1.92 or newer, and Git.

```sh
npm run setup      # once
npm run start      # opens Harnex in your browser
npm run desktop    # or in a window of its own
npm run installer  # makes an installer for the system you are on
```

The desktop window also needs what [Tauri needs on your system](https://v2.tauri.app/start/prerequisites/). On Windows that is the C++ build tools; the web view is there already.

Then install one of the programs, or use those you have. For example:

```sh
npm install -g @anthropic-ai/claude-code
npm install -g @openai/codex
npm install -g opencode-ai
```

Harnex uses the sign-in they already have and never sees your password. Or put in one key for all of them, under Settings. [All programs, and what was tried with each](docs/PROGRAMS.md).

There is also a demo agent. It needs no account and follows a script, so you can try everything first. Write to it `draw a logo`, `run npm test`, `helpers`, `write notes.md: hello` or `open http://localhost:3000`.

`harnex doctor` shows what is on your computer.

## What is in it

- **Chats:** one for each agent. See its steps, its plan and its helpers, choose the model, the effort and how freely it works, and stop it at any time.
- **Canvas:** the same agents as cards. A wire means that two can share. Drag a file onto one to give it to them.
- **Files:** pictures and files that agents make and give to each other, and short facts all of them know.
- **Browser:** the page an agent uses, live. It glows while the agent is on it. Take control at any time, and hand it back.
- **Changes:** what each agent changed. Keep it, undo parts of it, or send it back with a word.
- **Tasks:** what should still be done, for anybody or for one of them.
- **Usage:** tokens for each agent, with a limit for the day.

## Where things are

```
Harnex/
├── frontend/          The app: React and TypeScript
│   └── src/
│       ├── canvas/    The board, its wires and its dots
│       ├── pages/     One file for each page
│       ├── parts/     What pages are made of
│       ├── live/      The link to the backend
│       └── sample/    A made-up project, for when no backend is there
├── backend/           The Rust workspace
│   └── crates/
│       ├── core/      What an agent, a task and a rule is
│       ├── store/     SQLite, and the shelf for files
│       ├── agents/    Starts agents and speaks their protocol
│       ├── browser/   The browser agents share
│       ├── work/      A copy of the project for each agent, and reviews
│       ├── engine/    Brings all of it together
│       └── server/    The API, and the `harnex` program
├── desktop/           The window and the installers
└── docs/              How it works
```

- [How it works](docs/ARCHITECTURE.md)
- [Programs and their settings](docs/PROGRAMS.md)
- [What is safe and what is not](docs/SECURITY.md)
- [The API](docs/API.md)
- [Working on it](docs/DEVELOPMENT.md)

## Contributing and license

See [CONTRIBUTING.md](CONTRIBUTING.md). Harnex is released under the [MIT license](LICENSE). The names and logos of the agent programs belong to their makers.
