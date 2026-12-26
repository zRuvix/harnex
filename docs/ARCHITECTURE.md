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

Harnex does not talk to models. It starts the agent programs people already have and speaks the [Agent Client Protocol](https://agentclientprotocol.com) with them: JSON, line by line, over their input and output. Most of them speak it themselves. Claude Code and Codex get it from an adapter that is started with `npx`, in a fixed version, and Pi from a small extension in `agents/src/pi.js`.

`backend/crates/agents/src/catalog.rs` lists the programs Harnex knows, with how each is started, signed in, given a key and set. Another one that speaks the protocol is one more entry there. [PROGRAMS.md](PROGRAMS.md) says what was tried.

Each agent has a runner (`engine/src/runner.rs`) with a queue. It gives the agent one turn at a time: what you wrote, exactly as you wrote it, or a task. What comes meanwhile waits for the next turn. When the turn ends, the runner collects what was changed. You can end a turn at any time. A program that crashes is started again once. After that the agent is paused and you are told why.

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
| `browser_…` | pages |
| `helper` | splitting work, for programs that have no helpers themselves |

Words and tasks only go along wires. A message passes through 12 agents at the most, then it waits for you, so two agents cannot keep each other busy forever.

## Pictures and files

When an agent makes a picture (Codex does), it arrives inside the protocol. Harnex puts it on the shelf: a folder where the name of each file is the fingerprint of its content, so nothing is there twice. Giving it to somebody means three things: a line in the talk, a copy in the other agent's folder under `.harnex/`, and, for agents that can see, the picture itself in their next turn.

## Changes

No agent works in your folder. `work` keeps a Git store of its own, outside the project, and gives every agent a full copy. After each turn the difference between that copy and the last thing you saw becomes one change to review. What you keep is merged into your folder with a three-way merge. If you edited the same lines meanwhile, Harnex says so and writes nothing. The project's own `.git` is never written to.

`node_modules` and `.venv` are linked and not copied. Files named `.env` are left out.

## Browser

Harnex drives Chrome, Edge or Chromium over its debugging protocol, with a profile of its own. An agent does not get pictures of the page but its text, in short lines with a number for everything that can be pressed:

```
# Settings
[e12] button "Dark"
[e13] field "Name" = "Ann"
```

It then says "press e12". That takes far fewer tokens than pictures and does not miss. The app shows the tab live, and the page glows while an agent uses it. While you have control the agent waits.

It is fast because nothing waits for a fixed time. After a press, Harnex watches the page itself and goes on once it has been still for a moment. A page that never rests is given a third of a second.

## Events

Every change is written to SQLite and sent out under one lock, with a number that goes up. The app asks for a snapshot when it opens a project and then only follows the events. If it misses some, it asks for a new snapshot. Events of the same 16 milliseconds travel together, so a busy project is drawn once for all of them.

## The app

`frontend/src/story.ts` is the seam. It has one set of functions and two sides: `live/` sends them to Harnex, `sample/` plays them out. That is why the app can also be shown as a single page without anything behind it.

The canvas has a still layer for dots and wires, and one for what moves. While nothing moves, nothing is drawn. Animations only move or fade things, so the browser can run them without the rest of the app. Pages other than the chat are loaded after the first one shows.
