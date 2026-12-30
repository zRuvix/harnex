/**
 * Sends to Harnex what the person changes on the canvas and in the fields of agents and tasks.
 *
 * The app changes its own store at once and does not wait. `known` is what Harnex has. Wherever
 * the store differs from it, the difference is sent, a moment later and all in one.
 */
import type { Agent, Id } from '../crew'
import { get, set, subscribe, type Node, type Task, type Wire } from '../store'
import { ask, No } from './link'

const AGENT = ['name', 'title', 'color', 'may', 'rules', 'most', 'held', 'options', 'server'] as const
const TASK = ['title', 'note', 'first', 'steps'] as const
type Fields = Record<string, string>
const fields = (thing: object, keys: readonly string[]): Fields => Object.fromEntries(keys.map((key) => [key, JSON.stringify((thing as Record<string, unknown>)[key]) ?? 'null']))

const known = { project: '', paused: false, settings: '', canvas: '', agents: new Map<Id, Fields>(), tasks: new Map<number, Fields>() }
/** Those the person takes away right now. News about them comes too late. */
export const leaving = new Set<Id | number>()

/** How high things are is measured on every screen again, so it is not kept. */
const canvasOf = (nodes: Node[], wires: Wire[]) => JSON.stringify({ nodes: nodes.map(({ h: _, ...node }) => node), wires })

export const at = (path = '') => `/projects/${get().project}${path}`
export function trouble(why: unknown) {
  if (why instanceof No && why.status === 0) return
  set({ trouble: why instanceof Error ? why.message : String(why) })
}

// What comes in ----------------------------------------------------------------------

/** The store was just filled with what Harnex has. */
export function settle() {
  const { project, paused, nodes, wires, agents, tasks } = get()
  known.project = project
  known.paused = paused
  known.canvas = canvasOf(nodes, wires)
  known.agents = new Map(agents.map((agent) => [agent.id, fields(agent, AGENT)]))
  known.tasks = new Map(tasks.map((task) => [task.id, fields(task, TASK)]))
  leaving.clear()
}

/** News about something the person may be typing in right now: what they changed meanwhile stays. */
function mix<T extends { id: Id | number }>(all: Map<Id | number, Fields>, keys: readonly string[], here: T | undefined, news: T): T {
  const old = all.get(news.id)
  const now = fields(news, keys)
  const mine = here && old ? keys.filter((key) => fields(here, [key])[key] !== old[key] || busy.has(`${news.id} ${key}`)) : []
  all.set(news.id, { ...now, ...Object.fromEntries(mine.map((key) => [key, old![key]])) })
  return mine.length ? { ...news, ...Object.fromEntries(mine.map((key) => [key, (here as unknown as Record<string, unknown>)[key]])) } : news
}
export const agentNews = (here: Agent | undefined, news: Agent) => mix(known.agents as Map<Id | number, Fields>, AGENT, here, news)
export const taskNews = (here: Task | undefined, news: Task) => mix(known.tasks as Map<Id | number, Fields>, TASK, here, news)
export const pauseNews = (paused: boolean) => { known.paused = paused; set({ paused }) }
/** Another window moved something. */
export function canvasNews({ nodes, wires }: { nodes: Node[] | null; wires: Wire[] }) {
  if (!Array.isArray(nodes)) return
  const now = canvasOf(nodes, wires)
  if (now === known.canvas) return
  // What the person moved here meanwhile is sent in a moment, and counts.
  const mine = canvasOf(get().nodes, get().wires) !== known.canvas
  known.canvas = now
  if (mine) return
  const here = new Map(get().nodes.map((node) => [node.id, node]))
  set({ nodes: nodes.map((node) => ({ ...node, h: here.get(node.id)?.h ?? 204 })), wires })
}

// What goes out ----------------------------------------------------------------------

let timer = 0
let line: Promise<unknown> = Promise.resolve()
/** What is on its way, as the id and the field. */
const busy = new Set<string>()

/** One after the other, so that nothing overtakes what it depends on. */
function send(method: string, path: string, body?: unknown, ...on: string[]) {
  on.forEach((each) => busy.add(each))
  line = line.then(() => ask(method, path, body)).catch(trouble).finally(() => on.forEach((each) => busy.delete(each)))
}

function push() {
  clearTimeout(timer)
  timer = 0
  const { project, paused, nodes, wires, agents, tasks } = get()
  const settings = settingsOf()
  if (settings !== known.settings) { known.settings = settings; send('PUT', '/settings', JSON.parse(settings)) }
  if (!project || project !== known.project) return
  for (const agent of agents) {
    const now = fields(agent, AGENT)
    const old = known.agents.get(agent.id)
    if (!old) { known.agents.set(agent.id, now); send('POST', at('/agents'), agent, ...AGENT.map((key) => `${agent.id} ${key}`)); continue }
    const other = AGENT.filter((key) => now[key] !== old[key])
    // Harnex says no to an empty name, so it hears of it when there is one.
    if (!other.length || !agent.name.trim()) continue
    known.agents.set(agent.id, now)
    send('PATCH', at(`/agents/${agent.id}`), Object.fromEntries(other.map((key) => [key, agent[key] ?? null])), ...other.map((key) => `${agent.id} ${key}`))
  }
  for (const task of tasks) {
    const now = fields(task, TASK)
    const old = known.tasks.get(task.id)
    const other = old ? TASK.filter((key) => now[key] !== old[key]) : []
    if (!other.length || !task.title.trim()) continue
    known.tasks.set(task.id, now)
    send('PATCH', at(`/tasks/${task.id}`), Object.fromEntries(other.map((key) => [key, task[key] ?? null])), ...other.map((key) => `${task.id} ${key}`))
  }
  const canvas = canvasOf(nodes, wires)
  if (canvas !== known.canvas) { known.canvas = canvas; send('PUT', at('/canvas'), JSON.parse(canvas)) }
  if (paused !== known.paused) { known.paused = paused; send('POST', at('/pause'), { paused }) }
}

const settingsOf = () => { const { stopAtLimit, mainApp, atOnce, browserWindow, folded, sizes, tell, discord, sounds, updates, keepAll, inFolder } = get(); return JSON.stringify({ stopAtLimit, mainApp: mainApp || null, atOnce, browserWindow, folded, sizes, tell, discord, sounds, updates, keepAll, inFolder }) }

/** Everything that was changed so far has arrived when this is through. */
export async function flush() { push(); await line }

/** Asks for something that depends on what was changed before, and says what went wrong. */
export async function act<T = unknown>(method: string, path: string, body?: unknown): Promise<T | undefined> {
  await flush()
  try { return await ask<T>(method, path, body) } catch (why) { trouble(why); return undefined }
}

export function startSync() {
  known.settings = settingsOf()
  let seen = get()
  subscribe(() => {
    const now = get()
    const old = seen
    seen = now
    if (now.paused !== old.paused) { push(); return }
    if (now.nodes !== old.nodes || now.wires !== old.wires || now.agents !== old.agents || now.tasks !== old.tasks || now.stopAtLimit !== old.stopAtLimit || now.mainApp !== old.mainApp || now.atOnce !== old.atOnce || now.browserWindow !== old.browserWindow || now.folded !== old.folded || now.sizes !== old.sizes || now.tell !== old.tell || now.discord !== old.discord || now.sounds !== old.sounds || now.updates !== old.updates || now.keepAll !== old.keepAll || now.inFolder !== old.inFolder) timer ||= window.setTimeout(push, 400)
  })
  addEventListener('pagehide', push)
}

/** Lets one work right in the folder, or in a copy again. Harnex says no while it works or while something of it waits. */
export const workHere = (id: string, here: boolean) => void act('PATCH', at(`/agents/${id}`), { here })

/** A new conversation in the same chat. The way out when a program is stuck with the old one. */
export const startFresh = (id: string) => void act('POST', at(`/agents/${id}/fresh`))
