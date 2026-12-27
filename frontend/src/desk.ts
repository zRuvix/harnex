/** Moving around in the app: from page to page, from chat to chat, and from one project to another. */
import { FOUND, YOU, foundOf, makeAgent, type Agent, type Id } from './crew'
import { board } from './canvas/board'
import { fit } from './canvas/camera'
import { minute } from './clock'
import { calm } from './fx'
import { PROJECTS, chain, projectOf, type Project } from './data/projects'
import { load as open, projects } from './live/hear'
import { ask, link } from './live/link'
import { flush, trouble } from './live/sync'
import { addTalk, forget, get, mark, newId, set, type Page, type State } from './store'
import { pick, place } from './actions'
import { dropAll, free, resume, tell } from './story'
import { sfx } from './sound'

/** Goes to another page. What else should change with it is given along. */
export async function go(page: Page, change: Partial<State> = {}, between?: () => void) {
  between?.()
  set({ ...change, page, menu: null, find: false, needs: false, ...(innerWidth <= 900 && { list: false }) })
  if (page === 'canvas') arrive()
}

/** From one chat to another nothing has to change: it is the same page with somebody else in it. */
export function chat(id: Id) {
  const seen = { ...get().seen, [get().one]: minute(), [id]: minute() }
  if (get().page === 'canvas' && get().panel) { set({ seen, one: id, ...(innerWidth <= 900 && { list: false }) }); pick([id]); return }
  if (get().page === 'chat') { set({ seen, one: id, ...(innerWidth <= 900 && { list: false }) }); return }
  void go('chat', { seen, one: id })
}

/** On the first look at a canvas, its nodes come out of the dots one after the other. */
const met = new Set<string>()
export function arrive() {
  const { project, nodes } = get()
  if (met.has(project)) return
  met.add(project)
  fit(nodes, 1, true)
  const quick = calm()
  if (nodes[0] && !quick) board.ring(nodes[0].x + nodes[0].w / 2, nodes[0].y + nodes[0].h / 2, '#ffffff', 1500)
  nodes.forEach((node, i) => setTimeout(() => {
    if (quick) board.reveal(node.id)
    else void board.build(node.id)
  }, quick ? 0 : 60 + i * 80))
}
export const hideNew = () => { for (const { id } of get().nodes) board.hidden.add(id) }

// Projects ---------------------------------------------------------------------

/** How each one was left. */
const kept = new Map<string, Partial<Project>>()
const held = () => { const { agents, nodes, wires, tasks, talk, logs, plans, changes, files, facts } = get(); return { agents, nodes, wires, tasks, talk, logs, plans, changes, files, facts } }
export const lookOf = (id: string): Project | undefined => {
  const project = projectOf(id)
  if (!project) return undefined
  if (id === get().project) return { ...project, ...held(), review: undefined, asks: undefined }
  return { ...project, ...kept.get(id) }
}

export function openProject(id: string, page: Page = 'chat', more: Partial<State> = {}) {
  if (id === get().project) { if (page === 'chat' && more.one) chat(more.one); else void go(page, more); return }
  if (link.on) { void openLive(id, page, more); return }
  const load = () => {
    kept.set(get().project, { ...held(), when: minute(), state: 'paused' })
    const next = lookOf(id)
    if (!next) return
    dropAll()
    forget()
    set({ project: id, agents: next.agents, nodes: next.nodes, wires: next.wires, tasks: next.tasks, talk: next.talk, logs: next.logs, plans: next.plans ?? {}, helpers: [], words: {}, changes: next.changes, files: next.files ?? [], facts: next.facts ?? [], tabs: [], file: null, place: null, watched: null, says: {}, mood: {}, seen: Object.fromEntries(next.agents.map((agent) => [agent.id, minute()])), picked: [], wire: null, pair: null, change: null, task: null, one: next.agents[0]?.id ?? '', paused: false, ...more })
    if (!met.has(id)) hideNew()
    for (const agent of next.agents) free(agent.id)
    resume()
    if (met.has(id) && page === 'canvas') setTimeout(() => fit(get().nodes, 1, true), 40)
  }
  void go(page, more, load)
}

/** Opens a real project. Its agents go on with what they had open. */
async function openLive(id: string, page: Page, more: Partial<State>) {
  try {
    await open(id, more)
    if (!met.has(id)) hideNew()
    set({ page, menu: null, find: false, needs: false, ...(innerWidth <= 900 && { list: false }) })
    await new Promise((resolve) => requestAnimationFrame(() => setTimeout(resolve)))
    if (page === 'canvas') { if (met.has(id)) fit(get().nodes, 1, true); else arrive() }
  } catch (why) { trouble(why) }
  void projects()
}

/** Opens a folder as a project, ready for the first message. One that is here already is only opened. */
export async function makeProject(folder: string) {
  const plain = (path: string) => path.replace(/[/\\]+$/, '').toLowerCase()
  const known = PROJECTS.find(({ path }) => plain(path) === plain(folder))
  if (known) { openProject(known.id, known.agents.length ? 'chat' : 'start'); return }
  if (link.on) {
    try {
      const made = await ask<{ id: string }>('POST', '/projects', { path: folder, about: '', agents: [], canvas: { nodes: [], wires: [] } })
      await projects()
      await openLive(made.id, 'start', {})
    } catch (why) { trouble(why) }
    return
  }
  const id = `new-${newId()}`
  PROJECTS.unshift({ id, name: folder.split(/[/\\]/).filter(Boolean).at(-1) ?? folder, path: folder, about: folder, state: 'running', when: minute(), agents: [], wires: [], nodes: [], tasks: [], talk: [], logs: {}, changes: [] })
  openProject(id, 'start')
}

export function removeProject(id: string) {
  const at = PROJECTS.findIndex((project) => project.id === id)
  if (at < 0 || (id === get().project && !link.on)) return
  PROJECTS.splice(at, 1)
  if (link.on) void ask('DELETE', `/projects/${id}`).catch(trouble)
  set(({ listed }) => ({ listed: listed + 1 }))
}

// Agents -----------------------------------------------------------------------

/** Whoever a new chat is with, unless somebody else is chosen. */
export const usual = () => { const here = FOUND.filter(({ missing }) => !missing); return here.find(({ id }) => id === get().mainApp) ?? here.find(({ id }) => id === get().agents.at(-1)?.app) ?? here[0] }

/** The same for several at once, each alone. The person keeps the best of what they make. */
export async function newRace(all: { app: string; more: Partial<Agent> }[], text: string, files: number[] = []) {
  mark()
  const race = `race-${newId()}`
  const agents: Agent[] = []
  for (const { app, more } of all) {
    const found = foundOf(app)
    if (found && !found.missing) agents.push(makeAgent(found, `${app}-${newId()}`, [...get().agents, ...agents], { ...more, race }))
  }
  if (!agents.length) return
  for (const { id } of agents) {
    const at = place()
    board.hidden.add(id)
    set(({ nodes }) => ({ nodes: [...nodes, { id, kind: 'agent', ...at, w: 288, h: 204, more: 0 }] }))
  }
  set((state) => ({ agents: [...state.agents, ...agents], one: agents[0].id, seen: { ...state.seen, ...Object.fromEntries(agents.map(({ id }) => [id, minute()])) } }))
  sfx.plug()
  setTimeout(() => agents.forEach(({ id }) => board.reveal(id)), 60)
  await go('chat')
  if (link.on) await flush()
  for (const { id } of agents) void tell(id, text.trim(), files)
}

/** A new chat with one of the programs. It can share with the others in this project from the start. */
export async function newChat(app: string, text: string, more: Partial<Agent> = {}, files: number[] = []) {
  const found = foundOf(app)
  if (!found || found.missing) return
  mark()
  const id = `${app}-${newId()}`
  const agent = makeAgent(found, id, get().agents, more)
  const other = get().agents.at(-1)
  const at = place()
  board.hidden.add(id)
  set((state) => ({ agents: [...state.agents, agent], nodes: [...state.nodes, { id, kind: 'agent', ...at, w: 288, h: 204, more: 0 }], wires: other ? [...state.wires, ...chain([other.id, id])] : state.wires, one: id, seen: { ...state.seen, [id]: minute() } }))
  sfx.plug()
  if (get().page !== 'canvas') setTimeout(() => board.reveal(id), 60)
  if (!text.trim() && !files.length) addTalk({ id: newId(), kind: 'note', from: id, to: YOU, text: `${agent.name} is here` })
  await go('chat')
  if (link.on) await flush()
  if (text.trim() || files.length) void tell(id, text.trim(), files)
}
