# How it works

```
 the app (frontend)
   │  HTTP for what you do, one WebSocket for what happens
 server ── engine ──┬── agents ──► claude, codex, gemini … (one program each)
              │     │                 │
              │     │                 └──► /mcp: the tools Harnex gives them
              │     ├── browser ──► Chrome, one tab for each agent
              │     ├── work ─────► a copy of the project for each agent
              │     └── store ────► SQLite and a folder of files
              └── events ──► back to the app
```

## Agents

Harnex itself does not talk to models. It starts agent programs, those people already have and [one of its own](#harnex-agent), and speaks the [Agent Client Protocol](https://agentclientprotocol.com) with them: JSON, line by line, over their input and output. Most of them speak it themselves. Claude Code, Codex and Pi have languages of their own. Harnex starts the very program that is installed, with nothing in between, and translates inside: `agents/src/claude.rs` speaks the JSON stream of `claude`, `codex.rs` that of `codex app-server`, and `pi.rs` that of Pi, with a small extension in `pi.js`. What the three have in common is in `direct.rs`. Rules and the key to the tools go over their input, never in the words of the command.

`backend/crates/agents/src/catalog.rs` lists the programs Harnex knows, with how each is started, signed in, given a key and set. Another one that speaks the protocol is one more entry there. [PROGRAMS.md](PROGRAMS.md) says what was tried.

Each agent keeps its own model and effort, in its `options`. `Engine::settled` decides them in one place when it is made: what was chosen for it, then what is set for its program, then what is usual with that. Programs have a default too, but it is in a file of theirs that others write to, so it only counts the first time. The runner sets both again whenever it opens the conversation, and before a turn when the program changed them by itself. What a command like `/model` chose is kept. A model that is gone is not replaced: the chat says so and goes back when it can.

Each agent has a runner (`engine/src/runner.rs`) with a queue. It gives the agent one turn at a time: what you wrote, exactly as you wrote it, or a task. What comes meanwhile waits for the next turn. When the turn ends, the runner collects what was changed. You can end a turn at any time. A program that crashes is started again once. After that the agent is paused and you are told why.

## HarneX Agent

`backend/crates/hx` is an agent like the others: a program of its own (`harnex agent`) that speaks the same protocol. So it has the same rights, questions, copies and changes, and when it crashes nothing else does.

- `wire/` speaks to models in four ways: chat completions, Responses, Anthropic's Messages and Gemini. What a model thought is only given back to the same model.
- `turn.rs` is the loop. Calls that only read start while the answer is still being written and run side by side. Those that change something wait for each other.
- `tools.rs` has the tools, with `edit.rs`, `search.rs`, `shell.rs` and `fetch.rs` behind them. `mcp.rs` adds those of other servers.
- `compact.rs` sums up what is too long. `store.rs` keeps conversations for 60 days, with keys taken out.
- `know.rs` puts together what it is told first: rules, skills and helpers. `hooks.rs` runs what is in `hooks.json`.

Its endpoints and keys come from Harnex when a conversation opens, in `_meta.harnexAgent`. They are in no variable and no file that another program could read, and the log leaves that line out.

## How they share

Every agent works by itself. None has a role, and none leads the others. They only meet where they are on the same code: one can ask another, give it a file, or take over what it has changed so far, merged into its own copy.

Harnex gives every agent a set of tools over MCP, so that the same ones work for all of them:

| Tools | For |
| --- | --- |
| `team`, `message`, `take_changes` | seeing who else is on the project, asking, getting what another one changed |
| `hand_over` | giving work away, only when you want that |
| `task_update`, `task_done` | steps and progress |
| `share_file`, `files`, `look_at_file` | pictures and files |
| `remember`, `recall` | facts for the whole team |
| `ask_person` | a question to you |
| `server_run`, `server_get`, `server_open` | its server, only for those that have one |
| `browser_…` | pages |
| `helper` | splitting work, for programs that have no helpers themselves |

Words and tasks only go along wires. A message passes through 12 agents at the most, then it waits for you, so two agents cannot keep each other busy forever.

## Pictures and files

When an agent makes a picture (Codex does), it arrives inside the protocol. Harnex puts it on the shelf: a folder where the name of each file is the fingerprint of its content, so nothing is there twice. Giving it to somebody means three things: a line in the talk, a copy in the other agent's folder under `.harnex/`, and, for agents that can see, the picture itself in their next turn.

## Changes

Unless you let it, no agent works in your folder. `work` keeps a Git store of its own, outside the project, and gives every agent a full copy. After each turn the difference between that copy and the last thing you saw becomes one change to review. What you keep is merged into your folder with a three-way merge. If you edited the same lines meanwhile, Harnex says so and writes nothing. What each file was before and after stays in the store, so keeping can be undone later the same way: with a merge that leaves alone what came after it, or not at all. With **Keep everything by itself** the same happens at the end of each turn without the person. A turn that was stopped, a race and a change that clashes still wait. The project's own `.git` is only written to when you press **Commit**, and only the files you chose get in. `work/src/ship.rs` does that with your own `git`, so your name, your hooks and your sign-in count as always. A push is never forced. Pull requests go through `gh`.

`node_modules` and `.venv` are linked and not copied. Files named `.env` are left out.

A race is a word that several agents have in common (`race` in `core/src/model.rs`). They get the same task and no wires, so none sees what another one does. When you keep the change of one, what the others have open is dropped, and all of them are ordinary chats again.

An agent that may work right in your folder (`here`) has no copy. `work` writes down how the folder looks before each turn and after it, and the difference is a change that was kept already: it can be read and undone, and nothing waits. It is all that changed in the folder in that time, so what you or another agent did meanwhile is in it too. Whatever resets, cleans or removes a folder in `work` asks for `own_copy`, which is never the real one. In a race everybody has a copy.

Old chats (`agents/src/old.rs`) are only read. Claude Code keeps a file for each below the folder it was in, and Codex is asked itself with `thread/list` and `thread/read`. What comes in is an agent with the name the program has for that conversation, so the program goes on with it like after a restart of Harnex. Claude Code finds a conversation only from the folder it began in, which is why these agents work right in yours.

A second look (`engine/src/look.rs`) starts the program you choose for one question, without the right to change anything. It gets the difference and may read the copy. Its answer stays with the change until the agent changes something again.

## Servers

An agent with a server still works in its copy here. That is why every program can use one, whatever it knows about SSH, and why reviews stay the same. `engine/src/ssh.rs` starts the `ssh` of this computer, so your keys, your settings and your agent for keys count.

One connection does everything a command needs. What is different since last time goes first, as a `tar` through its input. Harnex keeps a list of what is there, with a stamp that is also on the server. When the stamps differ, because somebody cleaned up there, everything goes again. Then the command runs in a group of its own, and ends when the connection does. Files made there only come back when the agent asks for them. `.env` files, keys and what Git ignores do not go there.

`server_open` leads a port of this computer to one of the server, and only programs on this computer reach it.

## Browser

Harnex drives Chrome, Edge or Chromium over its debugging protocol, with a profile of its own. An agent does not get pictures of the page but its text, in short lines with a number for everything that can be pressed:

```
# Settings
[e12] button "Dark"
[e13] field "Name" = "Ann"
```

It then says "press e12". That takes far fewer tokens than pictures and does not miss. The app shows the tab live, and the page glows while an agent uses it. While you have control the agent waits.

It is fast because nothing waits for a fixed time. After a press, Harnex watches the page itself and goes on once it has been still for a moment. A page that never rests is given a third of a second.

## Keys

Keys you type into Harnex are in `private.json` in its data folder, never in the database and never in an answer to the app. On Windows the file is encrypted with the Data Protection API, so it only opens in your Windows account on this computer: a copy, a backup or an agent that reads the file gets nothing. Elsewhere it is a file that only you can read. A program that runs in your account and asks Windows on purpose can still open it, as with everything that is protected this way. `backend/crates/seal` does it, and is the only place with `unsafe` code.

## Terminals

A terminal is a real one (`engine/src/term.rs`), with ConPTY on Windows. It belongs to the backend and not to the page, so it goes on when the page is loaded again. The last 400 KB are kept for whoever looks next. Agents have no way to it.

## Events

Every change is written to SQLite and sent out under one lock, with a number that goes up. The app asks for a snapshot when it opens a project and then only follows the events. If it misses some, it asks for a new snapshot. Events of the same 16 milliseconds travel together, so a busy project is drawn once for all of them.

## The app

`frontend/src/story.ts` is the seam. It has one set of functions and two sides: `live/` sends them to Harnex, `sample/` plays them out. That is why the app can also be shown as a single page without anything behind it.

The canvas has a still layer for dots and wires, and one for what moves. While nothing moves, nothing is drawn. Animations only move or fade things, so the browser can run them without the rest of the app. Pages other than the chat are loaded when they are wanted, and the canvas is only there once somebody looked at it.

## The native app

`native/` is the app once more, drawn by [Rune](https://github.com/anomalyco/rune) instead of a web page. It is meant to take the place of `frontend/` and `desktop/`, and does so once every page is there. So far it has Chat, a new chat, Changes and Tasks.

The engine runs in the same program. What the person does is a call in `link.rs`, and what happens comes back as events into `state.rs`. Everything in `view/` only draws that state. The server still runs, because the agents find their tools at it. The lines of a change are drawn only while they are in sight.

It is a workspace of its own, so the backend can be built and tested without it. Rune is not released yet and stays at one commit.

## Opening and resting

In the desktop window the server starts beside the window and not before it, and looks for programs while the window is still being made. It reads every folder of the path once instead of asking for each program in each folder. It takes the same port as last time, because to a browser another port is another site, and it would read and prepare the whole app again.

`desktop/src/tray.rs` is what happens when the window is closed. It is hidden and the web view is asked to use less memory. After a minute the window is gone and only the server is left. What was typed and not sent is kept. While the window is away, agent programs without work end after 90 seconds and not after 15 minutes. They go on with the same conversation when they are needed.

## Updates

`backend/crates/server/src/update.rs` asks GitHub for the latest release when the app wants to know, gets the installer into `updates` in the data folder and compares its SHA-256 with the one of the release. The desktop app then ends the agents and the server, starts the installer with `/P /UPDATE /R` and is gone, and the installer opens the new one. Only an installed Harnex on Windows can do that. Everywhere else the button leads to the page of the release.

## The Windows installer

It is NSIS, with the steps of Tauri's own installer and pages that look like the app. `desktop/installer/harnex.nsi` is Tauri's template; what differs says `Harnex:`. `look.nsh` draws the window, `pages.nsh` has what is asked, and `English.nsh` all the words. The program goes to `Programs\Harnex` in the local app data, apart from `Harnex` beside it, where chats and settings are. The uninstaller leaves those alone unless the person ticks the box. `node desktop/installer/art.mjs` takes the pictures of the app anew, and `fonts/fonts.py` makes the fonts.
