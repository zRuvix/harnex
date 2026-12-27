/** Every page an agent has open is a window beside it on the canvas. It comes and goes with the page. */
import { clear } from '../actions'
import type { Id } from '../crew'
import { NO_TABS, agentOf, get, nodeOf, set, subscribe, type Node } from '../store'
import { board } from './board'

export const pageId = (owner: Id) => `page-${owner}`
export const ownerOf = (node: Node) => node.id.slice(5)
const W = 528
/** The bar over the page, and what is around it. */
const BAR = 64
/** Where each one lay last. An agent that opens a page again gets it back there. */
const spots = new Map<Id, { x: number; y: number; w: number }>()
const going = new Set<Id>()

function open(owner: Id) {
  const agent = nodeOf(owner)
  if (!agent) return
  const id = pageId(owner)
  const { w, ...old } = spots.get(id) ?? { x: agent.x + agent.w + 72, y: agent.y, w: W }
  const h = Math.round((w - 14) * 0.625) + BAR
  const spot = clear(old.x, old.y, w, h)
  board.hidden.add(id)
  set(({ nodes }) => ({ nodes: [...nodes, { id, kind: 'page', ...spot, w, h, more: 0 }] }))
  board.ringAt(owner, agentOf(owner)?.color, 420)
  setTimeout(() => void board.build(id), 40)
}

async function shut(node: Node) {
  going.add(node.id)
  await board.scatter(node.id)
  going.delete(node.id)
  // It may have been opened again meanwhile.
  if (get().tabs.some(({ owner }) => pageId(owner) === node.id)) { board.reveal(node.id); return }
  set(({ nodes, picked }) => ({ nodes: nodes.filter(({ id }) => id !== node.id), picked: picked.filter((id) => id !== node.id) }))
}

let soon = false
function settle() {
  soon = false
  const { tabs, nodes } = get()
  if (tabs === NO_TABS) return
  for (const { owner } of tabs) if (agentOf(owner) && !nodeOf(pageId(owner))) open(owner)
  for (const node of nodes) {
    if (node.kind !== 'page') continue
    spots.set(node.id, { x: node.x, y: node.y, w: node.w })
    if (!going.has(node.id) && !tabs.some(({ owner }) => pageId(owner) === node.id && agentOf(owner))) void shut(node)
  }
}

let was = get()
subscribe(() => {
  const now = get()
  const old = was
  was = now
  // After everybody has heard of it, because more changes come of it.
  if (!soon && (now.tabs !== old.tabs || now.nodes !== old.nodes || now.agents !== old.agents)) { soon = true; queueMicrotask(settle) }
})
