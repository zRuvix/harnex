import type { Shell, Term } from './terms'
import { useRef, useSyncExternalStore } from 'react'
import { YOU, type Agent, type Id } from './crew'
import type { Change } from './data/changes'
import { minute } from './clock'
import { ATLAS } from './sample/projects'
import type { Endpoint, Harness, Preset, Provider } from './data/harnesses'
import type { Server } from './data/servers'
import type { Item } from './parts/Menu'
import { link } from './live/link'
import type { Update } from './live/update'
import { SOUNDS, type Sounds } from './data/sounds'

/** `lost` means that its program stopped with an error. */
export type Mood = 'idle' | 'talk' | 'work' | 'ask' | 'done' | 'waking' | 'lost'
export type WireStyle = 'step' | 'straight' | 'curve'

export interface Task { id: number; title: string; owner: Id | null; /** 0 to 1. At 1 it is done. */ done: number; trail: { by: Id; to: Id; at: number }[]; /** When it was finished, or taken off somebody. */ end?: number; /** Goes before the others. */ first?: boolean; /** What the person wants it to know. */ note?: string; steps?: Todo[] }
export interface Todo { text: string; done: boolean }

/** A thing on the canvas. `h` is measured, `more` is the extra height somebody pulled it to. */
export interface Node { id: Id; kind: 'agent' | 'task' | 'note' | 'file' | /** The page an agent has open. */ 'page'; x: number; y: number; w: number; h: number; more: number; locked?: boolean; folded?: boolean; text?: string }
/** `from` and `to` are places in the lines of the part. The lines come along, because the part may change. */
export interface LineNote { id: number; part: string; path: string; from: number; to: number; place: string; lines: string[]; text: string }
/** Nobody has said yet which pages are open. */
export const NO_TABS: Tab[] = []
export interface Wire { id: string; a: Id; b: Id }

export type Talk =
  | { id: number; at?: number; kind: 'say'; from: Id; to: Id; text: string; typing: boolean; /** The model that said it, and how hard it thought. */ model?: string }
  | { id: number; at?: number; kind: 'hand'; from: Id; to: Id; task: number; title: string; there: boolean }
  /** `always` says that a yes can count for the next times too. `open` wants words, which come back in `reply`. */
  | { id: number; at?: number; kind: 'ask'; from: Id; to: Id; text: string; answer?: 'yes' | 'no'; always?: boolean; open?: boolean; reply?: string }
  | { id: number; at?: number; kind: 'share'; from: Id; to: Id; file: number; name: string; mime: string; text: string }
  | { id: number; at?: number; kind: 'note'; from: Id; to: Id; text: string }

/** A picture, a report or anything else that agents give to each other. */
export interface SharedFile { id: number; name: string; mime: string; size: number; by: Id; /** Who it was given to, in that order. */ to: Id[]; at: number; note: string; task?: number; w?: number; h?: number; src: string; /** What is in it, when it is text and was read already. */ words?: string }
/** Something the whole team knows. */
export interface Fact { key: string; text: string; by: Id; at: number }
/** What an agent does on a page right now, and where. `count` goes up with every step. */
export interface Doing { what: string; x: number; y: number; count: number }
/** An agent's tab in the browser. While it is `taken`, the person has the mouse. While it is `busy`, the agent uses it. */
export interface Tab { /** Its agent and a number, like `ann:2`. */ id: string; number: number; owner: Id; /** The one its agent uses. */ front: boolean; url: string; title: string; loading: boolean; taken: boolean; /** A game wants the mouse for itself. */ holds?: boolean; busy?: boolean; doing?: Doing; /** What it shows in the sample. */ shot?: string }
/** One thing an agent did, or `said` on the way there. */
export interface Line { at: number; text: string; said?: boolean }
/** Somebody an agent started for a part of its own work. */
export interface Helper { id: string; agent: Id; title: string; kind: string; line: string; state: 'going' | 'done' | 'failed'; steps: number; at: number; end?: number }

export type Page = 'home' | 'chat' | 'start' | 'canvas' | 'tasks' | 'shared' | 'browser' | 'review' | 'usage' | 'new' | 'settings'

export interface State {
  page: Page
  /** Whose chat is open. */
  one: Id
  /** The project that is open. */
  project: string
  /** Goes up when a project comes or goes. */
  listed: number
  changes: Change[]
  files: SharedFile[]
  /** The file that is open. */
  file: number | null
  /** The file of the project that is open, and in whose copy it lies. */
  place: { path: string; by?: Id } | null
  facts: Fact[]
  tabs: Tab[]
  /** The tab that is watched, or the agent whose tab is. */
  watched: string | null
  /** The task each one is on right now. */
  turns: Record<Id, number>
  /** Something did not work. Goes away by itself. */
  trouble: string | null
  /** Harnex itself does not answer. */
  away: boolean
  /** The change that is open. */
  change: string | null
  find: boolean
  needs: boolean
  /** Where the list of plans is open. */
  planBox: { left: number; top?: number; bottom?: number } | null
  /** What is known about a newer Harnex. */
  update: Update | null
  /** Whether what is new is open, and whether the person opened it. */
  updateBox: 'itself' | 'asked' | null
  /** Harnex looks for newer versions by itself. */
  updates: boolean
  calm: boolean
  /** How large the dots of the canvas are. */
  size: number
  /** What the person wants to be told about. */
  tell: { /** Also while another window is in front. */ outside: boolean; ask: boolean; done: boolean; change: boolean }
  /** Whether Discord shows what goes on, and the name of the project with it. */
  discord: { on: boolean; project: boolean }
  /** What the person wrote to lines of a change and has not sent yet. */
  notes: Record<string, LineNote[]>
  agents: Agent[]
  tasks: Task[]
  nodes: Node[]
  wires: Wire[]
  mood: Record<Id, Mood>
  says: Record<Id, { id: number; text: string } | undefined>
  logs: Record<Id, Line[]>
  /** What each one is going to do, and how far it has got. */
  plans: Record<Id, Todo[]>
  /** When the person last looked at each chat. */
  seen: Record<Id, number>
  /** What each one is saying right now, as far as it has got. */
  words: Record<Id, string>
  helpers: Helper[]
  talk: Talk[]
  picked: Id[]
  wire: string | null
  /** Shows only what goes over this wire. */
  pair: [Id, Id] | null
  paused: boolean
  tool: 'pick' | 'hand'
  /** The person's terminals, which one shows, and whether the drawer with them is open. */
  terms: Term[]
  shells: Shell[]
  term: string
  drawer: boolean
  /** How wide or high the parts are that somebody pulled, by name. */
  sizes: Record<string, number>
  panel: boolean
  /** What is beside the chat. */
  side: boolean
  /** The list of chats, which is put away on a phone. */
  list: boolean
  /** With `by` it hangs on the button that opened it, and not on a point. */
  menu: { x: number; y: number; items: Item[]; title?: string; by?: Element } | null
  /** The name of this agent is being typed. */
  naming: Id | null
  /** The task that is open in the list. */
  task: number | null
  /** A task that is being dragged out of a list, in screen sizes. */
  carry: { id: number; title: string; x: number; y: number; over: Id | null } | null
  /** The agent under a wire or a task that is being dragged. */
  over: Id | null
  snap: boolean
  dots: boolean
  map: boolean
  wireStyle: WireStyle
  sounds: Sounds
  wheelZoom: boolean
  askRun: boolean
  stopAtLimit: boolean
  /** What agents change goes into the project without a look at it first. */
  keepAll: boolean
  /** New chats work right in the folder of the project. */
  inFolder: boolean
  /** What new agents run on. Empty when each one has its own. */
  mainApp: string
  /** How many may be at work at once. Zero is as many as there are. */
  atOnce: number
  /** The agents' browser has a window of its own as well. */
  browserWindow: boolean
  /** Projects whose chats are put away in the list. */
  folded: string[]
  /** Which settings are open, and of which program. */
  part: string
  harnesses: Harness[]
  /** Programs that are asked for their plan right now. */
  asking: string[]
  presets: Preset[]
  /** The one provider that everybody shares. */
  provider: Provider | null
  /** Where HarneX Agent finds its models. */
  endpoints: Endpoint[]
  servers: Server[]
  program: string | null
}

/** A phone starts without the panel, because it would cover everything. */
const wide = typeof innerWidth === 'undefined' || innerWidth > 900

let state: State = {
  page: 'chat', one: ATLAS.agents[0].id, project: ATLAS.id, listed: 0, changes: ATLAS.changes, files: ATLAS.files ?? [], file: null, place: null, facts: ATLAS.facts ?? [], tabs: [], watched: null, turns: {}, trouble: null, away: false, change: null, find: false, needs: false, planBox: null, update: null, updateBox: null, updates: true, calm: false, size: 1, tell: { outside: true, ask: true, done: true, change: true }, discord: { on: false, project: false }, notes: {},
  agents: ATLAS.agents, tasks: ATLAS.tasks, nodes: ATLAS.nodes, wires: ATLAS.wires, logs: ATLAS.logs, talk: ATLAS.talk,
  mood: {},
  says: {},
  words: {}, plans: ATLAS.plans ?? {}, helpers: [], seen: {}, harnesses: [], asking: [], presets: [], provider: null, endpoints: [], servers: [], mainApp: '', atOnce: 0, browserWindow: false, folded: [], part: 'programs', program: null,
  picked: [], wire: null, pair: null, paused: false, tool: 'pick', terms: [], shells: [], term: '', drawer: false, sizes: {}, panel: wide, side: typeof innerWidth === 'undefined' || innerWidth > 1240, list: wide, menu: null, naming: null, task: null, carry: null, over: null, wheelZoom: false,
  snap: true, dots: true, map: wide, wireStyle: 'step', sounds: SOUNDS, askRun: true, stopAtLimit: true, keepAll: false, inFolder: false,
}

const listeners = new Set<() => void>()
export const get = () => state
let holding = false
let changed = false
export function set(change: Partial<State> | ((state: State) => Partial<State>)) {
  state = { ...state, ...(typeof change === 'function' ? change(state) : change) }
  if (holding) changed = true
  else listeners.forEach((listener) => listener())
}
/** Many changes, and everybody hears of them once. */
export function together(what: () => void) {
  if (holding) { what(); return }
  holding = true
  try { what() } finally {
    holding = false
    if (changed) { changed = false; listeners.forEach((listener) => listener()) }
  }
}
export function subscribe(listener: () => void) {
  listeners.add(listener)
  return () => { listeners.delete(listener) }
}
export function useStore<T>(pick: (state: State) => T): T {
  return useSyncExternalStore(subscribe, () => pick(state))
}

/** For a list that is put together anew each time: as long as the same things are in it, it is the same list. */
export function useSame<T>(pick: (state: State) => T[]): T[] {
  const kept = useRef<T[]>(NOTHING as T[])
  return useSyncExternalStore(subscribe, () => {
    const now = pick(state)
    const old = kept.current
    return now.length === old.length && now.every((each, i) => each === old[i]) ? old : (kept.current = now)
  })
}
const NOTHING: never[] = []

/** Lists that were sorted by something once, for as long as the list is the same one. */
function sorted<T, K>(by: (each: T) => K) {
  let from: T[] | null = null
  let groups = new Map<K, T[]>()
  return (list: T[], key: K): T[] => {
    if (from !== list) {
      from = list
      groups = new Map()
      for (const each of list) { const own = by(each); const group = groups.get(own); if (group) group.push(each); else groups.set(own, [each]) }
    }
    return groups.get(key) ?? NOTHING
  }
}
const agentsBy = sorted((agent: Agent) => agent.id)
const nodesBy = sorted((node: Node) => node.id)
export const tasksOf = sorted((task: Task) => task.owner)
export const filesOf = sorted((file: SharedFile) => file.by)
export const helpersOf = sorted((helper: Helper) => helper.agent)
const asksBy = sorted((talk: Talk) => (talk.kind === 'ask' && !talk.answer ? talk.from : null))
const heardBy = sorted((talk: Talk) => ((talk.kind === 'say' || talk.kind === 'share') && talk.to === YOU ? talk.from : null))
/** It said something since the person last looked. */
export const isNew = (state: State, id: Id) => (heardBy(state.talk, id).at(-1)?.at ?? -Infinity) > (state.seen[id] ?? Infinity)
/** The question this one waits with. */
export const askOf = (talk: Talk[], id: Id) => asksBy(talk, id)[0] as Extract<Talk, { kind: 'ask' }> | undefined

let last = 100
/** Real things stay longer than one visit, so their numbers begin with the time. */
export const newId = () => (last = Math.max(last + 1, link.on ? Date.now() : 0))

/** Those who were unplugged. What they said is still in the talk. */
const gone = new Map<Id, Agent>()
export const remember = (agent: Agent) => { gone.set(agent.id, agent) }
export const agentOf = (id: Id): Agent | undefined => agentsBy(state.agents, id)[0]
export const anyOf = (id: Id) => agentOf(id) ?? gone.get(id)
export const nameOf = (id: Id) => (id === YOU ? 'You' : anyOf(id)?.name ?? 'Someone')
export const nodeOf = (id: Id): Node | undefined => nodesBy(state.nodes, id)[0]

export const setMood = (id: Id, mood: Mood) => set(({ mood: moods }) => ({ mood: { ...moods, [id]: mood } }))
export const changeTask = (id: number, change: Partial<Task>) => set(({ tasks }) => ({ tasks: tasks.map((task) => (task.id === id ? { ...task, ...change } : task)) }))
export const changeAgent = (id: Id, change: Partial<Agent>) => set(({ agents }) => ({ agents: agents.map((agent) => (agent.id === id ? { ...agent, ...change } : agent)) }))
export const changeNode = (id: Id, change: Partial<Node>) => set(({ nodes }) => ({ nodes: nodes.map((node) => (node.id === id ? { ...node, ...change } : node)) }))
/** How much of the talk stays in the page. With many chats it is more, so that each has something to show. */
export const talkKept = (chats: number) => Math.max(300, chats * 60)
export const addTalk = (talk: Talk) => set((state) => ({ talk: [...state.talk, { ...talk, at: minute() }].slice(-talkKept(state.agents.length)) }))
export const changeTalk = (id: number, change: object) => set(({ talk }) => ({ talk: talk.map((each) => (each.id === id ? ({ ...each, ...change } as Talk) : each)) }))
export const log = (id: Id, text: string, said = false) => set(({ logs }) => (logs[id]?.at(-1)?.text === text ? {} : { logs: { ...logs, [id]: [...(logs[id] ?? []), { at: minute(), text, ...(said && { said }) }].slice(-200) } }))
/** What this one and somebody else said to each other. */
export const talkOf = (talk: Talk[], id: Id) => talk.filter(({ from, to }) => from === id || to === id)

// Going back -------------------------------------------------------------------

type Step = Pick<State, 'agents' | 'nodes' | 'wires' | 'tasks'>
const past: Step[] = []
const next: Step[] = []
const step = (): Step => ({ agents: state.agents, nodes: state.nodes, wires: state.wires, tasks: state.tasks })

/** Call this before a change that somebody may want to take back. */
export function mark() {
  past.push(step())
  if (past.length > 80) past.shift()
  next.length = 0
  listeners.forEach((listener) => listener())
}
/** Another project: there is nothing to go back to. */
export function forget() { past.length = 0; next.length = 0 }
/** Nothing came of it after all. */
export function unmark() { past.pop() }

function restore(from: Step[], to: Step[]) {
  const old = from.pop()
  if (!old) return
  to.push(step())
  // Work goes on while somebody goes back: tasks keep how far they are, and who has them now unless that one is not there any more.
  const now = new Map(state.tasks.map((task) => [task.id, task]))
  if (link.on) { restoreLook(old); return }
  const here = (id: Id | null) => id === null || old.agents.some((agent) => agent.id === id)
  const tasks = old.tasks.map((task) => { const current = now.get(task.id); return current ? { ...current, owner: current.owner !== null && here(current.owner) ? current.owner : task.owner } : task })
  for (const task of state.tasks) if (!old.tasks.some(({ id }) => id === task.id) && here(task.owner) && task.owner !== null) tasks.push(task)
  const loose = new Set(tasks.filter(({ owner }) => owner === null).map(({ id }) => `task-${id}`))
  const nodes = old.nodes.filter((node) => node.kind !== 'task' || loose.has(node.id))
  set({ agents: old.agents.map((agent) => { const current = agentOf(agent.id); return current ? { ...current, name: agent.name } : agent }), nodes, wires: old.wires, tasks: tasks.filter((task) => task.owner !== null || nodes.some(({ id }) => id === `task-${task.id}`)), picked: state.picked.filter((id) => nodes.some((node) => node.id === id)), wire: null, pair: null })
}
/** With real agents, only the look of the canvas goes back. Who is there and who has what stays: that was not only drawn. */
function restoreLook(old: Step) {
  const { agents, nodes: here } = state
  const is = (id: Id) => agents.some((agent) => agent.id === id)
  const nodes = [...old.nodes.filter((node) => node.kind === 'note' || here.some(({ id }) => id === node.id)), ...here.filter((node) => node.kind !== 'note' && !old.nodes.some(({ id }) => id === node.id))]
  const fresh = state.wires.filter(({ a, b }) => ![a, b].every((id) => old.agents.some((agent) => agent.id === id)))
  set({ nodes, wires: [...old.wires.filter(({ a, b }) => is(a) && is(b)), ...fresh], picked: state.picked.filter((id) => nodes.some((node) => node.id === id)), wire: null, pair: null })
}
export const undo = () => restore(past, next)
export const redo = () => restore(next, past)
export const canUndo = () => past.length > 0
export const canRedo = () => next.length > 0
