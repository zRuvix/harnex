/** The projects on this computer, and how agents are laid out on the canvas. */
import type { Agent, Id } from '../crew'
import type { Fact, Line, Node, SharedFile, Talk, Task, Todo, Wire } from '../store'
import type { Change } from './changes'

export const NODE_W = 288

export interface Project {
  id: string
  name: string
  path: string
  /** What it is, in a few words. */
  about: string
  state: 'running' | 'paused' | 'finished'
  when: number
  agents: Agent[]
  nodes: Node[]
  wires: Wire[]
  tasks: Task[]
  talk: Talk[]
  logs: Record<Id, Line[]>
  plans?: Record<Id, Todo[]>
  changes: Change[]
  /** Changes nobody has looked over, when they are only counted. */
  review?: number
  /** Questions that wait in there. */
  asks?: number
  files?: SharedFile[]
  facts?: Fact[]
}

export const wide = typeof innerWidth === 'undefined' || innerWidth > 900
export const wire = (a: Id, b: Id): Wire => ({ id: `${a}-${b}`, a, b })
export const agentNode = (id: Id, x: number, y: number): Node => ({ id, kind: 'agent', x, y, w: NODE_W, h: 204, more: 0 })

/** In rows, with room for the wires between them. On a phone one below the other. */
export function lay(agents: { id: Id }[]): Node[] {
  const across = wide ? Math.max(1, Math.ceil(Math.sqrt(agents.length))) : 1
  return agents.map(({ id }, i) => agentNode(id, (i % across) * 408, Math.floor(i / across) * 336))
}
/** Everybody in one code base can reach everybody: each one is connected to the one before. */
export const chain = (ids: Id[]): Wire[] => ids.slice(1).map((id, i) => wire(ids[i], id))

/** The newest first. The sample fills it, or else the computer Harnex runs on. */
export const PROJECTS: Project[] = []
export const projectOf = (id: string) => PROJECTS.find((project) => project.id === id)

/** Folders to choose from in the sample. The real ones are read when they are looked at. */
export const FOLDERS = [
  { path: '~/code/portfolio', about: 'Next.js, changed today' },
  { path: '~/code/weather-widget', about: 'Swift, changed on Monday' },
  { path: '~/code/shop-front', about: 'React, changed last week' },
  { path: '~/code/scripts', about: 'Python, changed in October' },
]
