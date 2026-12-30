/** The agents. Each one has a name of its own, the logo of the program it runs on, and a chat of its own. */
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
  /** A short name like Comet or Onyx. The person can change it. */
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
  /** The server it may work on. */
  server?: string
  /** Others with the same word here try the same thing, and the person keeps the best. */
  race?: string
  /** It works right in the folder of the project, and not in a copy. */
  here?: boolean
}

export interface Found { id: Id; app: string; icon: IconName; detail: string; /** Cannot be chosen: it is not on this computer, and `detail` says how to get it, or it is `off`. */ missing?: boolean; /** The person turned it off. */ off?: boolean; /** Makes pictures by itself. */ draws?: boolean }

/** What can be connected, those on this computer first. Filled by the sample or by Harnex. */
export const FOUND: Found[] = []
export const foundOf = (app: string | undefined) => FOUND.find(({ id }) => id === app)

/** Close to the colors of the logos, and all of them easy to see on black. */
const COLORS: Record<string, string> = {
  claude: '#e8825f', codex: '#8fa8ff', antigravity: '#4c9bff', cursor: '#d9d9d9', opencode: '#c9c4b8', gemini: '#7f9bff', grok: '#e4e4e4', copilot: '#b48cff', qwen: '#6f7dff', pi: '#ffd52e', command: '#ff8fd0', kilo: '#f4e04d', cline: '#5fd6c4', auggie: '#7be08f', droid: '#ff9f2e', goose: '#e8e8e8', kimi: '#3f9bff', kiro: '#a668ff', junie: '#4be06a', qoder: '#38e07b', vibe: '#ff9a1f',
}
export const colorFor = (app: string) => COLORS[app.split('-')[0]] ?? '#e8e8e8'

/** Stars, stones, plants and animals. Short, easy to tell apart, not names of people, and no words that come up at work. */
const NAMES = ['Nova', 'Comet', 'Onyx', 'Falcon', 'Ember', 'Quartz', 'Nimbus', 'Lynx', 'Cobalt', 'Maple', 'Vega', 'Otter', 'Saffron', 'Titan', 'Raven', 'Topaz', 'Cedar', 'Quasar', 'Puma', 'Mango', 'Zephyr', 'Heron', 'Coral', 'Rigel', 'Bison', 'Juniper', 'Marble', 'Sirius', 'Badger', 'Pepper', 'Glacier', 'Koala', 'Pulsar', 'Velvet', 'Panda', 'Nebula', 'Walrus', 'Basil', 'Canyon', 'Orbit']
/** What agents were called for a short while. */
const PEOPLE = ['Maya', 'Leo', 'Nora', 'Arjun', 'Sofia', 'Theo', 'Priya', 'Oscar', 'Lena', 'Kenji', 'Zara', 'Felix', 'Amara', 'Hugo', 'Mina', 'Diego', 'Freya', 'Rohan', 'Clara', 'Omar', 'Yuki', 'Elias', 'Tara', 'Mateo', 'Ingrid', 'Kofi', 'Layla', 'Anton', 'Meera', 'Jonas', 'Aiko', 'Rafael', 'Selma', 'Samir', 'Bianca', 'Tariq', 'Greta', 'Nikhil', 'Esme', 'Lucas']
/** A name nobody in the project has. Where it begins comes from the id, so that not every project has the same people. */
export function nameOfNew(id: Id, taken: string[]) {
  let at = 7
  for (const letter of id) at = (at * 31 + letter.charCodeAt(0)) >>> 0
  const all = NAMES.map((_, i) => NAMES[(at + i) % NAMES.length])
  const free = all.find((name) => !taken.includes(name))
  if (free) return free
  for (let i = 2; ; i++) { const name = `${all[0]} ${i}`; if (!taken.includes(name)) return name }
}
/** Nobody chose its name: it is the one of its program, perhaps with a number, or one of those above. */
export const unnamed = ({ name, runsOn }: Pick<Agent, 'name' | 'runsOn'>) => name === runsOn || PEOPLE.includes(name) || (name.startsWith(`${runsOn} `) && /^\d+$/.test(name.slice(runsOn.length + 1)))

export function makeAgent(found: Pick<Found, 'id' | 'app' | 'icon'>, id: Id, taken: Pick<Agent, 'name'>[], more: Partial<Agent> = {}): Agent {
  const name = nameOfNew(id, taken.map(({ name }) => name))
  return { id, name, app: found.id, runsOn: found.app, icon: found.icon, color: colorFor(found.id), may: { read: true, write: true, run: false, web: true, give: false }, held: false, ...more }
}
