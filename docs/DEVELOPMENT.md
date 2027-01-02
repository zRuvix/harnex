# Working on it

```sh
npm run dev     # the app
npm run check   # clippy without warnings
npm test        # every test
```

The tests start real programs: the demo agent, which follows a script and is in development builds only, Git, and a browser when one is there. Set `HARNEX_BROWSER` to the browser's program if it is not found by itself.

Harnex speaks the own languages of Claude Code and Codex, and those can change with a new version of them. This tries both as they are on this computer. It uses a little of the plan that is signed in, so it only runs when you ask for it:

```sh
cd backend && cargo test -p harnex-agents --test real -- --ignored --nocapture
```

`npm` only gives these a short name; nothing is installed. `package.json` says what they run.

## The app

It is in `native/` and needs Rust 1.99 or newer, and `libasound2-dev` on Linux.

```sh
cd native
cargo run
cargo build && HARNEX_DEMO_AGENT=$PWD/target/debug/harnex cargo test -- --include-ignored
cargo run -- --snap chat.png --scene chat --settle
```

`--include-ignored` also tests the whole way with the demo agent. `--snap` draws a sample into a file without a window; the samples are in `src/sample/`, and every page has one. Look at it after a change. `scripts/bench.py` measures the memory and how soon the first picture is there.

An icon is a file in `assets/icons` or `assets/logos`. Its name is how the code asks for it.

## Another agent

1. Add it to `HARNESSES` in `backend/crates/agents/src/catalog.rs`: its program, how it is started, and how people get it.
2. If it can make pictures, set `draws`. They have to arrive as image content in a tool call, or as a file it names.
3. `harnex doctor` should now show it.

## Another tool for all agents

Add it to `list` and `call` in `backend/crates/engine/src/tools.rs`. The text of a tool is what an agent knows about it, so say when to use it and what comes back.

## Settings

| Variable | |
| --- | --- |
| `HARNEX_DATA` | where Harnex keeps its data |
| `HARNEX_BROWSER` | the browser to use |
| `HARNEX_LOG` | `info` or `debug` shows more |
| `HARNEX_DISCORD_APP` | the id of another Discord application |
| `HARNEX_DEMO_PACE` | how long the demo agent waits between steps, in milliseconds |

## A release

1. Put the version in `backend/Cargo.toml`, `native/Cargo.toml`, `native/tauri.conf.json` and `package.json`, and what is new in `CHANGELOG.md`.
2. Tag it on `main`: `git tag v0.2.0 && git push origin v0.2.0`. GitHub builds the installers for every system and puts them in a draft.
3. Try them, and publish the draft.

Do not upload an installer from your own computer: the paths of your folders, and so your name, are in the program.
