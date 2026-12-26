/** The agents. Each one is a program people know, under its own name and logo, with a chat of its own. */
import type { IconName } from './icons'

export type Id = string
/** The person at the desktop. */
export const YOU: Id = 'you'

export type Right = 'read' | 'write' | 'run' | 'web' | 'give'
export const RIGHTS: { right: Right; icon: IconName; text: string }[] = [
  { right: 'read', icon: 'file', text: 'Read files' },
  { right: 'write', icon: 'pen', text: 'Change files' },
  { right: 'run', icon: 'code', text: 'Run commands' },
  { right: 'web', icon: 'globe', text: 'Use the web' },
  { right: 'give', icon: 'swap', text: 'Hand work to other agents' },
]
export type Rights = Record<Right, boolean>

/** How freely it works, in one word. The rights underneath can still be changed one by one. */
export const ACCESS: { id: 'ask' | 'edits' | 'full'; name: string; about: string; icon: IconName; may: Partial<Rights> }[] = [
  { id: 'ask', name: 'Ask first', about: 'It asks before it changes a file or runs a command', icon: 'shield', may: { write: false, run: false } },
  { id: 'edits', name: 'Edit freely', about: 'It changes files, and asks before it runs a command', icon: 'pen', may: { write: true, run: false } },
  { id: 'full', name: 'Full access', about: 'It changes files and runs commands by itself', icon: 'bolt', may: { write: true, run: true } },
]
export const accessOf = (may: Rights) => (may.run && may.write ? ACCESS[2] : may.write && !may.run ? ACCESS[1] : ACCESS[0])

export interface Agent {
  id: Id
  /** What its program is called. A second one of the same gets a number. */
  name: string
  /** What its chat is about. */
  title?: string
  /** The program behind it, like `claude`, and its name for people. */
  app?: string
  runsOn: string
  icon: IconName
  /** The color of what it sends, so that it can be followed on its way. */
  color: string
  may: Rights
  /** Stopped by the person, until they let it go on. */
  held: boolean
  /** How it should go about its work, in the person's own words. */
  rules?: string
  /** How many thousand tokens it may use in a day. */
  most?: number
  /** Its model and the like, where it differs from others on the same program. */
  options?: Record<string, string>
}

export interface Found { id: Id; app: string; icon: IconName; detail: string; /** Not on this computer. `detail` says how to get it. */ missing?: boolean; /** Makes pictures by itself. */ draws?: boolean }

/** What can be connected, those on this computer first. Filled by the sample or by Harnex. */
export const FOUND: Found[] = []
export const foundOf = (app: string | undefined) => FOUND.find(({ id }) => id === app)

/** Close to the colors of the logos, and all of them easy to see on black. */
const COLORS: Record<string, string> = {
  claude: '#e8825f', codex: '#8fa8ff', antigravity: '#4c9bff', cursor: '#d9d9d9', opencode: '#c9c4b8', gemini: '#7f9bff', grok: '#e4e4e4', copilot: '#b48cff', qwen: '#6f7dff', pi: '#ffd52e', command: '#ff8fd0', kilo: '#f4e04d', cline: '#5fd6c4', auggie: '#7be08f', droid: '#ff9f2e', goose: '#e8e8e8', kimi: '#3f9bff', kiro: '#a668ff', junie: '#4be06a', qoder: '#38e07b', vibe: '#ff9a1f',
}
export const colorFor = (app: string) => COLORS[app.split('-')[0]] ?? '#e8e8e8'

export function makeAgent(found: Pick<Found, 'id' | 'app' | 'icon'>, id: Id, taken: Pick<Agent, 'name'>[], more: Partial<Agent> = {}): Agent {
  const names = taken.map(({ name }) => name)
  let name = found.app
  for (let i = 2; names.includes(name); i++) name = `${found.app} ${i}`
  return { id, name, app: found.id, runsOn: found.app, icon: found.icon, color: colorFor(found.id), may: { read: true, write: true, run: false, web: true, give: false }, held: false, ...more }
}
