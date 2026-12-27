/** What the sample pretends to find on this computer. */
import { FOUND } from '../crew'
import type { IconName } from '../icons'

const APPS: [id: string, name: string, icon: IconName, here: boolean, draws: boolean, install: string][] = [
  ['hx', 'HarneX Agent', 'harnex', true, false, 'Add an endpoint in Settings'],
  ['claude', 'Claude Code', 'claude', true, false, 'npm install -g @anthropic-ai/claude-code'],
  ['codex', 'Codex', 'openai', true, true, 'npm install -g @openai/codex'],
  ['antigravity', 'Antigravity', 'antigravity', true, false, 'curl -fsSL https://antigravity.google/cli/install.sh | bash'],
  ['grok', 'Grok Build', 'grok', true, false, 'curl -fsSL https://x.ai/cli/unified/install.sh | bash'],
  ['cursor', 'Cursor', 'cursorApp', true, false, 'curl https://cursor.com/install -fsS | bash'],
  ['opencode', 'OpenCode', 'opencode', true, false, 'npm install -g opencode-ai'],
  ['pi', 'Pi', 'pi', true, false, 'npm install -g @earendil-works/pi-coding-agent'],
  ['gemini', 'Gemini CLI', 'gemini', true, false, 'npm install -g @google/gemini-cli'],
  ['command', 'Command Code', 'command', false, false, 'npm install -g command-code'],
  ['copilot', 'GitHub Copilot', 'github', false, false, 'npm install -g @github/copilot'],
  ['qwen', 'Qwen Code', 'qwen', false, false, 'npm install -g @qwen-code/qwen-code'],
  ['kilo', 'Kilo Code', 'kilo', false, false, 'npm install -g @kilocode/cli'],
  ['droid', 'Factory Droid', 'droid', false, false, 'npm install -g droid'],
  ['cline', 'Cline', 'cline', false, false, 'npm install -g cline'],
  ['auggie', 'Augment', 'auggie', false, false, 'npm install -g @augmentcode/auggie'],
  ['qoder', 'Qoder', 'qoder', false, false, 'npm install -g @qoder-ai/qodercli'],
  ['vibe', 'Mistral Vibe', 'vibe', false, false, 'uv tool install mistral-vibe'],
  ['goose', 'Goose', 'goose', false, false, 'See block.github.io/goose'],
  ['kimi', 'Kimi Code', 'kimi', false, false, 'npm install -g @moonshot-ai/kimi-code'],
  ['kiro', 'Kiro', 'kiro', false, false, 'curl -fsSL https://cli.kiro.dev/install | bash'],
  ['junie', 'Junie', 'junie', false, false, 'curl -fsSL https://junie.jetbrains.com/install.sh | bash'],
]
FOUND.push(...APPS.map(([id, app, icon, here, draws, install]) => ({ id, app, icon, draws, missing: !here, detail: here ? 'On this computer' : install })))
