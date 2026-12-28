/** Turns what Harnex sends into what the app draws. Times become minutes since the app was opened. */
import { at } from '../clock'
import { colorFor, type Agent, type Id } from '../crew'
import type { Change, Changed, Part } from '../data/changes'
import { lay, type Project } from '../data/projects'
import { seenAs } from '../parts/Look'
import { known, type IconName } from '../icons'
import type { Fact, Helper, Line, Mood, Node, SharedFile, Talk, Task, Todo, Wire } from '../store'

export interface RawTask { id: number; title: string; owner: Id | null; done: number; trail: { by: Id; to: Id; at: number }[]; end?: number; first: boolean; note?: string; steps: { text: string; done: boolean }[]; result?: string; parent?: number; files: number[] }
export interface RawAgent extends Omit<Agent, 'icon'> { icon: string }
export type RawFile = Omit<SharedFile, 'src'> & { hash: string }
export interface RawProject { id: string; name: string; path: string; about: string; paused: boolean; when: number }
export interface RawCanvas { nodes: Node[] | null; wires: Wire[] }
export interface Overview extends RawProject { agents: RawAgent[]; canvas: RawCanvas; tasks: RawTask[]; review: number; asks: number; open: boolean }
export interface Snapshot { seq: number; project: RawProject; agents: RawAgent[]; tasks: RawTask[]; talk: Talk[]; files: RawFile[]; canvas: RawCanvas; moods: Record<Id, Mood>; logs: Record<Id, Line[]>; plans: Record<Id, Todo[]>; turns: Record<Id, number>; facts: Fact[]; helpers: Helper[]; words: Record<Id, string> }
export interface RawChange { id: number; by: Id; title: string; why: string; at: number; state: Change['state']; wrote?: Change['wrote']; look?: Change['look']; looking?: string; checks: { name: string; ok: boolean }[]; files: { path: string; how: 'new' | 'gone' | 'changed'; binary: boolean; parts: { id: string; at: number; about: string; lines: string[] }[] }[] }

export const agentFrom = (raw: RawAgent): Agent => ({ ...raw, icon: (known(raw.icon) ? raw.icon : 'cpu') as IconName, color: raw.color || colorFor(raw.app ?? '') })
export const taskFrom = (raw: RawTask): Task => ({ ...raw, end: raw.end === undefined ? undefined : at(raw.end), trail: raw.trail.map((leg) => ({ ...leg, at: at(leg.at) })) })
export const talkFrom = (raw: Talk): Talk => ({ ...raw, at: at(raw.at ?? 0) })
export const fileFrom = (project: string, { hash: _, ...raw }: RawFile): SharedFile => ({ ...raw, at: at(raw.at), src: `/api/projects/${project}/files/${raw.id}` })
export const lineFrom = (raw: Line): Line => ({ ...raw, at: at(raw.at) })
export const logsFrom = (raw: Record<Id, Line[]>) => Object.fromEntries(Object.entries(raw).map(([id, lines]) => [id, lines.map(lineFrom)]))
export const helperFrom = (raw: Helper): Helper => ({ ...raw, at: at(raw.at), end: raw.end === undefined ? undefined : at(raw.end) })
export const factFrom = (raw: Fact): Fact => ({ ...raw, at: at(raw.at) })

const ABOUT = { picture: 'picture', video: 'video', sound: 'sound' }
const aboutFile = (path: string, how: string) => { const kind = seenAs(path); return `A${how === 'new' ? ' new' : how === 'gone' ? ' deleted' : ''} ${kind ? ABOUT[kind] : 'file without lines'}` }
export const filesFrom = (files: RawChange['files'], chosen?: Map<string, Part['choice']>): Changed[] => files.map(({ path, how, binary, parts }) => ({ path, how, binary, size: parts.reduce((most, { at, lines }) => Math.max(most, at + lines.length + 6), 12), parts: parts.map((part) => ({ ...part, about: binary ? aboutFile(path, how) : part.about || (how === 'new' ? 'A new file' : how === 'gone' ? 'The file goes away' : `From line ${part.at}`), choice: chosen?.get(part.id) })) }))
export const changeFrom = (raw: RawChange, old?: Change): Change => {
  // What the person has chosen so far stays, as long as the part is still the same one.
  const chosen = new Map(old?.files.flatMap(({ parts }) => parts).map(({ id, choice }) => [id, choice]))
  return { ...raw, id: String(raw.id), at: at(raw.at), look: raw.look && { ...raw.look, at: at(raw.look.at) }, files: filesFrom(raw.files, chosen) }
}

/** Where things lie. A project that was never opened is laid out now, and nobody is left without a place. */
export function nodesFrom(canvas: RawCanvas, agents: Agent[], tasks: Task[]): Node[] {
  const first = lay(agents)
  const saved = Array.isArray(canvas.nodes) ? canvas.nodes : []
  const nodes = (saved.length ? saved : first).filter((node) => node.kind === 'note' || node.kind === 'file' || (node.kind === 'page' ? agents.some(({ id }) => `page-${id}` === node.id) : node.kind === 'agent' ? agents.some(({ id }) => id === node.id) : tasks.some((task) => `task-${task.id}` === node.id && task.owner === null && task.done < 1)))
  for (const node of first) if (!nodes.some(({ id }) => id === node.id)) { const low = Math.max(0, ...nodes.map(({ y, h }) => y + h)); nodes.push({ ...node, y: low + 48 }) }
  for (const task of tasks) if (task.owner === null && task.done < 1 && !nodes.some(({ id }) => id === `task-${task.id}`)) nodes.push(looseNode(task.id, nodes))
  return nodes
}
/** The next free place in the row under everything. */
export function looseNode(id: number, nodes: Node[]): Node {
  const low = Math.max(0, ...nodes.filter(({ kind }) => kind !== 'task').map(({ y, h }) => y + h))
  const row = nodes.filter(({ kind, y }) => kind === 'task' && y >= low)
  return { id: `task-${id}`, kind: 'task', x: row.length ? Math.max(...row.map(({ x, w }) => x + w)) + 24 : Math.min(0, ...nodes.map(({ x }) => x)), y: row[0]?.y ?? Math.ceil(low / 24) * 24 + 48, w: 240, h: 72, more: 0 }
}

export function projectFrom(raw: Overview): Project {
  const agents = raw.agents.map(agentFrom)
  const tasks = raw.tasks.map(taskFrom)
  return { id: raw.id, name: raw.name, path: raw.path, about: raw.about || raw.path, state: raw.paused ? 'paused' : raw.open ? 'running' : 'finished', when: at(raw.when), agents, wires: raw.canvas.wires.filter(({ a, b }) => a !== 'you' && b !== 'you'), nodes: nodesFrom(raw.canvas, agents, tasks).filter(({ kind }) => kind !== 'page'), tasks, talk: [], logs: {}, changes: [], review: raw.review, asks: raw.asks }
}
