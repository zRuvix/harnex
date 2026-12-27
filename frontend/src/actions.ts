/** Everything that can be done to what is on the canvas. The menus, the keys and the mouse all come here. */
import { YOU, makeAgent, type Agent, type Found, type Id } from './crew'
import { board } from './canvas/board'
import { GRID, camera, middle, reveal } from './canvas/camera'
import { NODE_W, wide } from './data/projects'
import { agentOf, changeAgent, get, mark, nameOf, newId, nodeOf, remember, set, addTalk, type Node } from './store'
import { minute } from './clock'
import { sfx } from './sound'
import { drop, free, stepsFor } from './story'
import { act, at as here, leaving } from './live/sync'
import { link } from './live/link'
import { close } from './tabs'
import { newTask as liveTask, titled } from './live/story'

export const onGrid = (value: number) => (get().snap ? Math.round(value / GRID) * GRID : Math.round(value))

export function pick(ids: Id[]) {
  const one = ids.length === 1 && agentOf(ids[0]) ? ids[0] : null
  // What is picked is drawn over the rest, and its chat is beside the canvas.
  set(({ nodes, seen }) => ({ picked: ids, wire: null, nodes: [...nodes.filter(({ id }) => !ids.includes(id)), ...nodes.filter(({ id }) => ids.includes(id))], ...(one && { one, seen: { ...seen, [one]: minute() } }), pair: null }))
}

/** A place where nothing is yet, as near as can be. */
export function clear(x: number, y: number, w: number, h: number) {
  const hits = (x: number, y: number) => get().nodes.some((node) => x < node.x + node.w + 24 && x + w + 24 > node.x && y < node.y + node.h + 24 && y + h + 24 > node.y)
  for (let ring = 0; ring < 14; ring++) for (let i = -ring; i <= ring; i++) for (const [dx, dy] of [[ring, i], [i, ring], [-ring, i], [i, -ring]]) if (!hits(x + dx * 96, y + dy * 96)) return { x: onGrid(x + dx * 96), y: onGrid(y + dy * 96) }
  return { x: onGrid(x), y: onGrid(y) }
}

/** Where the next card goes. */
export function place() {
  const nodes = get().nodes.filter(({ kind }) => kind === 'agent')
  if (!nodes.length) return { x: 0, y: 0 }
  const right = Math.max(...nodes.map(({ x, w }) => x + w)) + GRID * 5
  const top = Math.min(...nodes.map(({ y }) => y))
  const left = Math.min(...nodes.map(({ x }) => x))
  // To the right as long as it stays about as wide as a screen, and then below.
  return wide && right - left < 1100 ? clear(right, top, NODE_W, 230) : clear(left, Math.max(...nodes.map(({ y, h }) => y + h)) + GRID * 4, NODE_W, 230)
}

/** Puts a program on the canvas, connected to one that is there. */
export async function addAgent(found: Found, at?: { x: number; y: number }, wiredTo?: Id) {
  if (found.missing) return
  mark()
  const id = `${found.id}-${newId()}`
  const spot = at ? { x: onGrid(at.x), y: onGrid(at.y) } : clear(middle().x - NODE_W / 2, middle().y - 110, NODE_W, 230)
  const agent = makeAgent(found, id, get().agents)
  const other = wiredTo ?? get().agents.at(-1)?.id
  board.hidden.add(id)
  set(({ agents, nodes, wires }) => ({
    agents: [...agents, agent],
    nodes: [...nodes, { id, kind: 'agent', ...spot, w: NODE_W, h: 204, more: 0 }],
    wires: other && nodeOf(other) ? [...wires, { id: `${other}-${id}`, a: other, b: id }] : wires,
  }))
  sfx.plug()
  board.ring(spot.x + NODE_W / 2, spot.y + 108, agent.color, 520)
  // Its height is known once it has been laid out.
  await new Promise((resolve) => setTimeout(resolve, 40))
  const made = nodeOf(id)
  if (made) reveal(made)
  await board.build(id)
  board.hidden.delete(id)
  free(id)
  pick([id])
}

/** Lays a file from the shelf on the canvas, where it can be given to anybody. */
export function putFile(file: number, at?: { x: number; y: number }) {
  const id = `file-${file}`
  if (nodeOf(id)) { pick([id]); return }
  mark()
  const spot = at ? { x: onGrid(at.x), y: onGrid(at.y) } : clear(middle().x - 96, middle().y - 84, 192, 168)
  board.hidden.add(id)
  set(({ nodes }) => ({ nodes: [...nodes, { id, kind: 'file', ...spot, w: 192, h: 168, more: 0 }] }))
  setTimeout(() => void board.build(id), 40)
}

export function copy(ids = get().picked) {
  const agents = ids.map(agentOf).filter((agent): agent is Agent => !!agent)
  const rest = ids.map(nodeOf).filter((node): node is Node => node?.kind === 'note' || node?.kind === 'task')
  if (!agents.length && !rest.length) return
  mark()
  const made: Id[] = []
  for (const agent of agents) {
    const node = nodeOf(agent.id)!
    const id = `copy-${newId()}`
    const fresh = makeAgent({ id: agent.app ?? '', app: agent.runsOn, icon: agent.icon }, id, get().agents)
    made.push(id)
    set(({ agents, nodes, wires }) => ({
      agents: [...agents, { ...fresh, rules: agent.rules, most: agent.most, options: agent.options, may: { ...agent.may } }],
      nodes: [...nodes, { ...node, id, x: node.x + GRID * 2, y: node.y + GRID * 2, locked: false }],
      wires: [...wires, ...wires.filter(({ a, b }) => a === agent.id || b === agent.id).map(({ a, b }) => (a === agent.id ? { id: `${id}-${b}`, a: id, b } : { id: `${a}-${id}`, a, b: id }))],
    }))
    free(id)
    void board.build(id)
  }
  for (const node of rest) {
    const number = newId()
    const task = get().tasks.find(({ id }) => `task-${id}` === node.id)
    if (task && link.on) { void addTask(task.title, { x: node.x + GRID * 2, y: node.y + GRID * 2 }, { note: task.note }); continue }
    const id = task ? `task-${number}` : `note-${number}`
    made.push(id)
    set(({ nodes, tasks }) => ({ nodes: [...nodes, { ...node, id, x: node.x + GRID * 2, y: node.y + GRID * 2, locked: false }], tasks: task ? [...tasks, { ...task, id: number, trail: [] }] : tasks }))
  }
  pick(made)
}

/** Those the person was told about before. */
const warned = new Set<Id>()

/** Takes away what is picked: agents are unplugged, their open tasks stay on the canvas. */
export async function remove(ids = get().picked) {
  const wire = get().wire
  if (!ids.length && wire) { cut(wire); return }
  // A page goes from the canvas when it is closed, see `canvas/pages.ts`.
  for (const id of ids) if (nodeOf(id)?.kind === 'page' && !nodeOf(id)!.locked) close(id.slice(5))
  const gone = ids.filter((id) => nodeOf(id) && !nodeOf(id)!.locked && nodeOf(id)!.kind !== 'page')
  if (!gone.length) return
  // Its own copy goes with it, and everything in there that nobody has kept.
  const unseen = link.on ? gone.find((id) => !warned.has(id) && get().changes.some(({ by, state }) => by === id && state === 'open')) : undefined
  if (unseen) {
    warned.add(unseen)
    set({ trouble: `${nameOf(unseen)} changed something you have not looked at yet. Look at it in Changes, or remove it once more to throw that away.` })
    return
  }
  mark()
  sfx.unplug()
  if (link.on) for (const id of gone) takeAway(id)
  const agents = gone.map(agentOf).filter((agent): agent is Agent => !!agent)
  for (const agent of agents) { remember(agent); drop(agent.id); addTalk({ id: newId(), kind: 'note', from: agent.id, to: YOU, text: `${agent.name} was removed` }) }
  const loose = get().tasks.filter(({ owner, done }) => done < 1 && agents.some(({ id }) => id === owner))
  const places = loose.map((task, i) => { const node = nodeOf(task.owner!)!; return { id: `task-${task.id}`, kind: 'task' as const, x: node.x, y: node.y + i * GRID * 4, w: 240, h: 72, more: 0 } })
  set(({ wires, picked }) => ({ wires: wires.filter(({ a, b }) => !gone.includes(a) && !gone.includes(b)), picked: picked.filter((id) => !gone.includes(id)), wire: null, pair: null }))
  await Promise.all(gone.map((id) => board.scatter(id)))
  set(({ agents, nodes, tasks, one }) => {
    const left = agents.filter(({ id }) => !gone.includes(id))
    return {
      agents: left,
      nodes: [...nodes.filter(({ id }) => !gone.includes(id)), ...places],
      tasks: tasks.filter((task) => !gone.includes(`task-${task.id}`) && (link.on || !(task.done >= 1 && gone.includes(task.owner ?? '')))).map((task) => (task.owner && gone.includes(task.owner) && task.done < 1 ? { ...task, owner: null, end: minute() } : task)),
      one: gone.includes(one) ? left[0]?.id ?? '' : one,
    }
  })
}

// Wires -------------------------------------------------------------------------

export const wired = (a: Id, b: Id) => get().wires.find((wire) => (wire.a === a && wire.b === b) || (wire.a === b && wire.b === a))

export function connect(a: Id, b: Id) {
  if (a === b || wired(a, b) || !agentOf(a) || !agentOf(b)) return
  mark()
  set(({ wires }) => ({ wires: [...wires, { id: `${a}-${b}`, a, b }] }))
  sfx.plug()
  board.ringAt(b, agentOf(a)?.color, 200)
}

export function cut(id: string) {
  if (!get().wires.some((wire) => wire.id === id)) return
  mark()
  sfx.unplug()
  set(({ wires, wire }) => ({ wires: wires.filter((each) => each.id !== id), wire: wire === id ? null : wire, pair: null }))
}

/** Shows only what the two at its ends say. */
export function listen(id: string) {
  const wire = get().wires.find((each) => each.id === id)
  if (wire) set({ pair: [wire.a, wire.b], wire: id, panel: true, picked: [] })
}

// Tasks and notes ----------------------------------------------------------------

/** Puts a new task on the canvas, or right into somebody's hands. Gives back its number once it has one. */
export async function addTask(title: string, at?: { x: number; y: number }, more: { note?: string; owner?: Id } = {}): Promise<number | null> {
  const place = at ? { x: onGrid(at.x), y: onGrid(at.y) } : clear(middle().x - 120, middle().y - 36, 240, 72)
  if (!link.on) mark()
  const id = link.on ? await liveTask({ title, ...more }) : newId()
  if (id === null || more.owner) return id
  const node: Node = { id: `task-${id}`, kind: 'task', ...place, w: 240, h: 72, more: 0 }
  // The news of it may have been here first.
  set(({ tasks, nodes }) => ({ tasks: tasks.some((task) => task.id === id) ? tasks : [...tasks, { id, ...titled(title), ...(more.note && { note: more.note }), owner: null, done: 0, steps: stepsFor(title), trail: [] }], nodes: [...nodes.filter((each) => each.id !== node.id), node] }))
  return id
}

/** A new task on the canvas, ready to be named. */
export async function newTask(at?: { x: number; y: number }) {
  const id = await addTask('New task', at)
  if (id === null) return
  pick([`task-${id}`])
  setTimeout(() => dispatchEvent(new CustomEvent('name-task', { detail: `task-${id}` })), 30)
}

/** Tells Harnex that something on the canvas is gone for good. */
function takeAway(id: Id) {
  const agent = !!agentOf(id)
  if (!agent && !id.startsWith('task-')) return
  const which = agent ? id : Number(id.slice(5))
  leaving.add(which)
  void act('DELETE', here(agent ? `/agents/${id}` : `/tasks/${which}`))
}

/** The first free row under everything on the canvas. */
export const below = () => { const { nodes } = get(); const low = Math.max(0, ...nodes.map(({ y, h }) => y + h)); const loose = nodes.filter(({ kind, y }) => kind === 'task' && y > low - 100); return { x: loose.length ? Math.max(...loose.map(({ x, w }) => x + w)) + GRID : Math.min(...nodes.map(({ x }) => x)), y: loose.length ? loose[0].y : Math.ceil(low / GRID) * GRID + GRID * 2 } }

/** Takes a task from an agent and leaves it on the canvas. */
export function loosen(id: number, at: { x: number; y: number }) {
  const task = get().tasks.find((each) => each.id === id)
  if (!task?.owner) return
  const from = task.owner
  if (link.on) void act('PATCH', here(`/tasks/${id}`), { owner: null })
  else mark()
  set(({ tasks, nodes }) => ({ tasks: tasks.map((each) => (each.id === id ? { ...each, owner: null, end: minute() } : each)), nodes: [...nodes, { id: `task-${id}`, kind: 'task', x: onGrid(at.x), y: onGrid(at.y), w: 240, h: 72, more: 0 }] }))
  free(from)
  pick([`task-${id}`])
}

export function removeTask(id: number) {
  if (nodeOf(`task-${id}`)) { void remove([`task-${id}`]); return }
  if (link.on) takeAway(`task-${id}`)
  else mark()
  const owner = get().tasks.find((task) => task.id === id)?.owner
  set(({ tasks }) => ({ tasks: tasks.filter((task) => task.id !== id) }))
  if (owner) free(owner)
}

export function addNote(at?: { x: number; y: number }) {
  mark()
  const id = `note-${newId()}`
  const place = at ? { x: onGrid(at.x), y: onGrid(at.y) } : clear(middle().x - 108, middle().y - 60, 216, 120)
  set(({ nodes }) => ({ nodes: [...nodes, { id, kind: 'note', ...place, w: 216, h: 120, more: 0, text: '' }] }))
  pick([id])
  setTimeout(() => document.querySelector<HTMLTextAreaElement>(`[data-node="${id}"] textarea`)?.focus(), 30)
}

// Order ---------------------------------------------------------------------------

const change = (ids: Id[], make: (node: Node) => Partial<Node>) => set(({ nodes }) => ({ nodes: nodes.map((node) => (ids.includes(node.id) ? { ...node, ...make(node) } : node)) }))

export function hold(ids: Id[], held: boolean) { for (const id of ids) if (agentOf(id)) changeAgent(id, { held }) }
export function fold(ids: Id[], folded: boolean) { mark(); change(ids, () => ({ folded })) }
export function lock(ids: Id[], locked: boolean) { mark(); change(ids, () => ({ locked })) }

export function nudge(dx: number, dy: number) {
  const ids = get().picked.filter((id) => !nodeOf(id)?.locked)
  if (!ids.length) return
  mark()
  change(ids, ({ x, y }) => ({ x: x + dx, y: y + dy }))
}

/** Moves nodes to new places in a short, straight move. */
function slide(places: Map<Id, { x: number; y: number }>) {
  const from = new Map(get().nodes.map((node) => [node.id, node]))
  const start = performance.now()
  const quick = matchMedia('(prefers-reduced-motion: reduce)').matches
  const run = (time: number) => {
    const t = quick ? 1 : Math.min(1, Math.max(0, (time - start) / 200))
    const part = 1 - (1 - t) ** 3
    set(({ nodes }) => ({ nodes: nodes.map((node) => { const to = places.get(node.id); const old = from.get(node.id); return to && old ? { ...node, x: Math.round(old.x + (to.x - old.x) * part), y: Math.round(old.y + (to.y - old.y) * part) } : node }) }))
    if (t < 1) requestAnimationFrame(run)
  }
  requestAnimationFrame(run)
}

export type Edge = 'left' | 'top' | 'across' | 'down'
export function line(how: Edge) {
  const nodes = get().picked.map(nodeOf).filter((node): node is Node => !!node && !node.locked)
  if (nodes.length < 2) return
  mark()
  const places = new Map<Id, { x: number; y: number }>()
  if (how === 'left') { const x = Math.min(...nodes.map((node) => node.x)); let y = -Infinity; for (const node of [...nodes].sort((a, b) => a.y - b.y)) { y = Math.max(y, node.y); places.set(node.id, { x, y }); y += Math.ceil((node.h + GRID) / GRID) * GRID } }
  if (how === 'top') { const y = Math.min(...nodes.map((node) => node.y)); let x = -Infinity; for (const node of [...nodes].sort((a, b) => a.x - b.x)) { x = Math.max(x, node.x); places.set(node.id, { x, y }); x += Math.ceil((node.w + GRID) / GRID) * GRID } }
  if (how === 'across' || how === 'down') {
    const flat = how === 'across'
    const sorted = [...nodes].sort((a, b) => (flat ? a.x - b.x : a.y - b.y))
    const gap = GRID * 3
    let at = flat ? sorted[0].x : sorted[0].y
    for (const node of sorted) { places.set(node.id, flat ? { x: at, y: node.y } : { x: node.x, y: at }); at += Math.ceil(((flat ? node.w : node.h) + gap) / GRID) * GRID }
  }
  slide(places)
}

/** Agents in even rows, and everything loose in a row below. */
export function tidy() {
  const { nodes } = get()
  mark()
  const agents = nodes.filter(({ kind, locked }) => kind === 'agent' && !locked).sort((a, b) => a.y - b.y || a.x - b.x)
  const across = wide ? Math.max(1, Math.ceil(Math.sqrt(agents.length))) : 1
  const places = new Map<Id, { x: number; y: number }>()
  let y = 0
  for (let i = 0; i < agents.length; i += across) {
    const row = agents.slice(i, i + across).sort((a, b) => a.x - b.x)
    let x = 0
    for (const node of row) { places.set(node.id, { x, y }); x += Math.ceil(node.w / GRID) * GRID + GRID * 5 }
    y += Math.ceil(Math.max(...row.map(({ h }) => h)) / GRID) * GRID + GRID * 4
  }
  let left = 0
  for (const node of nodes) if (!node.locked && node.kind !== 'agent') { places.set(node.id, { x: left, y }); left += Math.ceil(node.w / GRID) * GRID + GRID }
  slide(places)
}

export const everything = () => pick(get().nodes.map(({ id }) => id))
export const inView = () => { const left = -camera.x / camera.z; const top = -camera.y / camera.z; return { left, top, right: left + camera.width / camera.z, bottom: top + camera.height / camera.z } }
export const label = (id: Id) => nameOf(id)
