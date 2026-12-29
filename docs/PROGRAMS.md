# Programs

[HarneX Agent](../README.md#harnex-agent) is a part of Harnex: it needs an endpoint, and nothing to install. It did a whole task on Windows, with a practice model behind chat completions. The other three ways to speak to a model were tested on recorded answers.

Every other agent is a program people already use, under its own name. Harnex starts it on your computer, speaks to it, and keeps out of how it thinks: it plans by itself, with its own model and its own sign-in.

| Program | Get it | Sign in | One shared provider | Helpers | What was tried |
| --- | --- | --- | --- | --- | --- |
| [Claude Code](https://code.claude.com/docs) | `npm install -g @anthropic-ai/claude-code` | `claude auth login` | Yes | Its own | A whole task, with a real account on Windows |
| [Codex](https://developers.openai.com/codex) | `npm install -g @openai/codex` | `codex login` | Yes | Its own | A whole task, with a real account on Windows |
| [Antigravity](https://antigravity.google/docs/cli/reference/) | `curl -fsSL https://antigravity.google/cli/install.sh \| bash` | `agy login` | No | Its own | Not run, built from its docs |
| [Grok Build](https://docs.x.ai/build/overview) | `curl -fsSL https://x.ai/cli/unified/install.sh \| bash` | `grok login` | Yes | Its own | A whole task, with a practice model |
| [Cursor](https://cursor.com/cli) | `curl https://cursor.com/install -fsS \| bash` | `cursor-agent login` | No | Its own | Not run, built from its docs |
| [OpenCode](https://opencode.ai/docs) | `npm install -g opencode-ai` | `opencode auth login` | Yes | Its own | A whole task, with a practice model |
| [Pi](https://pi.dev) | `npm install -g @earendil-works/pi-coding-agent` | `pi` | Yes | Harnex gives it some | A whole task, with a practice model |
| [Command Code](https://commandcode.ai/docs) | `npm install -g command-code` | `command-code login` | No | Its own | Started and answered, then asked for a sign-in |
| [Gemini CLI](https://geminicli.com/docs) | `npm install -g @google/gemini-cli` | `gemini` | Yes | Its own | A whole task, with a practice model |
| [GitHub Copilot](https://docs.github.com/copilot/how-tos/copilot-cli) | `npm install -g @github/copilot` | `copilot login` | Yes | Its own | A whole task, with a practice model |
| [Qwen Code](https://qwenlm.github.io/qwen-code-docs) | `npm install -g @qwen-code/qwen-code` | `qwen` | Yes | Its own | A whole task, with a practice model |
| [Kilo Code](https://kilo.ai/docs) | `npm install -g @kilocode/cli` | `kilo auth login` | Yes | Its own | A whole task, with a practice model |
| [Factory Droid](https://docs.factory.com) | `npm install -g droid` | `droid` | No | Its own | Started and answered, then asked for a sign-in |
| [Cline](https://docs.cline.bot) | `npm install -g cline` | `cline auth` | No | Its own | Started and answered, then asked for a sign-in |
| [Augment](https://docs.augmentcode.com/cli) | `npm install -g @augmentcode/auggie` | `auggie auth login` | No | Its own | Started and answered, then asked for a sign-in |
| [Qoder](https://docs.qoder.com/cli) | `npm install -g @qoder-ai/qodercli` | `qodercli login` | No | Its own | Started and answered, then asked for a sign-in |
| [Mistral Vibe](https://docs.mistral.ai/mistral-vibe) | `uv tool install mistral-vibe` | `vibe-acp --setup` | No | Its own | Started and answered, then asked for a sign-in |
| [Goose](https://block.github.io/goose) | `See block.github.io/goose` | `goose configure` | No | Its own | Not run, built from its docs |
| [Kimi Code](https://www.kimi.com/code/docs/en) | `npm install -g @moonshot-ai/kimi-code` | `kimi` | No | Its own | Not run, built from its docs |
| [Kiro](https://kiro.dev/docs/cli) | `curl -fsSL https://cli.kiro.dev/install \| bash` | `kiro-cli login` | No | Its own | Not run, built from its docs |
| [Junie](https://junie.jetbrains.com/docs) | `curl -fsSL https://junie.jetbrains.com/install.sh \| bash` | `junie` | No | Its own | Not run, built from its docs |

**What was tried** is plain on purpose. "A whole task" means that the real program ran inside Harnex on Linux: it read, asked before a command, changed a file, started a helper where it can, and answered. The model behind it was a small stand-in that follows a script, because no real account was used. Claude Code and Codex are the exception: Harnex speaks their own languages, and that was tried on Windows with a real account. "Built from its docs" means that nobody has seen it run in Harnex yet. None of the others was tried on Windows, and none on a Mac.

## Settings

Each program has a page under **Settings, Programs**:

- **Account:** its own sign-in, a key of its own, or the provider that all of them share. A green dot means that it is connected
- **More accounts:** Claude Code, Codex and Grok Build can be signed in to several at once, like Codex Personal and Codex Business. Each one is an agent you can choose, with a sign-in and settings of its own
- **Version:** the one of the program itself, and a button to update it when there is a newer one. Some, like Grok Build, also update by themselves when they start
- **What new chats start with:** model, effort and mode. The list comes from the program itself when you press **Check it**
- **How it works:** helpers on or off, and what only this program has, like a sandbox or a fast mode
- **How it is started:** another path, more arguments, and variables that only this program sees

Under each chat you change the model, the effort and how freely it works for that chat alone.

## One provider for all

You don't need an account for each of them. Under **Settings, One provider for all** you put in one key and one model, from OpenRouter, Anthropic, OpenAI, Google, xAI, Ollama on your own computer, or an address of your own. Harnex then starts each program in the way that program reads such a key. Those marked "No" above only work with their own account.

A model has to be able to call tools. Small ones often cannot.

## Helpers

Many of these programs split their work and start others for it. Harnex shows each one in the chat and on the canvas, with what it does right now. Programs without helpers of their own get a tool from Harnex that does the same. Both can be switched off.

## Another program

Anything that speaks the [Agent Client Protocol](https://agentclientprotocol.com) can be added: one entry in `backend/crates/agents/src/catalog.rs`.

## Names and logos

They belong to their makers. The logos come from the MIT licensed package [@lobehub/icons](https://github.com/lobehub/lobe-icons). Factory Droid and Augment are not in it, so they have a plain icon. Harnex is not made or endorsed by any of these companies.
