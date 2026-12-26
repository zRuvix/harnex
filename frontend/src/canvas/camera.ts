/** Where the person looks: what is at the upper left, and how large. On the screen a point is `world * z + (x, y)`. */
import { get, type Node } from '../store'

export const GRID = 24
export const LEAST = 0.15
export const MOST = 3

export const camera = { x: 80, y: 120, z: 1, width: 0, height: 0 }

const listeners = new Set<() => void>()
export const onCamera = (listener: () => void) => { listeners.add(listener); return () => { listeners.delete(listener) } }
const tell = () => listeners.forEach((listener) => listener())

const still = () => matchMedia('(prefers-reduced-motion: reduce)').matches
let frame = 0

export function look(x: number, y: number, z = camera.z) {
  cancelAnimationFrame(frame)
  camera.x = x; camera.y = y; camera.z = Math.min(MOST, Math.max(LEAST, z))
  tell()
}

export const pan = (dx: number, dy: number) => look(camera.x + dx, camera.y + dy)

/** Zooms so that what is at this point of the screen stays there. */
export function zoomAt(x: number, y: number, z: number) {
  const to = Math.min(MOST, Math.max(LEAST, z))
  const part = to / camera.z
  look(x - (x - camera.x) * part, y - (y - camera.y) * part, to)
}

/** A short, straight move to another place. */
export function fly(x: number, y: number, z: number) {
  const to = Math.min(MOST, Math.max(LEAST, z))
  if (still()) { look(x, y, to); return }
  cancelAnimationFrame(frame)
  const from = { ...camera }
  const start = performance.now()
  const run = (time: number) => {
    const t = Math.min(1, (time - start) / 170)
    const part = 1 - (1 - t) ** 3
    camera.x = from.x + (x - from.x) * part
    camera.y = from.y + (y - from.y) * part
    camera.z = from.z + (to - from.z) * part
    tell()
    if (t < 1) frame = requestAnimationFrame(run)
  }
  frame = requestAnimationFrame(run)
}

export const zoomTo = (z: number) => {
  const part = z / camera.z
  const x = camera.width / 2
  const y = camera.height / 2
  fly(x - (x - camera.x) * part, y - (y - camera.y) * part, z)
}

export const toWorld = (x: number, y: number) => ({ x: (x - camera.x) / camera.z, y: (y - camera.y) / camera.z })
export const middle = () => toWorld(camera.width / 2, camera.height / 2)

export function bounds(nodes: Node[]) {
  const left = Math.min(...nodes.map(({ x }) => x))
  const top = Math.min(...nodes.map(({ y }) => y))
  return { left, top, width: Math.max(...nodes.map(({ x, w }) => x + w)) - left, height: Math.max(...nodes.map(({ y, h }) => y + h)) - top }
}

/** Brings these into sight, or everything. */
export function fit(nodes = get().nodes, most = 1, quick = false) {
  if (!nodes.length || !camera.width) return
  const box = bounds(nodes)
  // The tools float over one edge: the left one, or the lower one on a phone.
  const small = innerWidth <= 900
  const edge = Math.min(40, camera.width * 0.05)
  const left = small ? 0 : 48
  const below = small ? 60 : 0
  const z = Math.max(LEAST, Math.min(most, (camera.width - edge * 2 - left) / box.width, (camera.height - edge * 2 - below) / box.height))
  const x = (camera.width + left - box.width * z) / 2 - box.left * z
  const y = (camera.height - below - box.height * z) / 2 - box.top * z
  if (quick) look(x, y, z); else fly(x, y, z)
}

/** Moves just far enough to have all of this node in view. */
export function reveal(node: Node) {
  const { x, y, z, width, height } = camera
  const left = node.x * z + x
  const top = node.y * z + y
  const by = (from: number, size: number, least: number, most: number) => (from < least ? least - from : from + size > most ? Math.max(least - from, most - from - size) : 0)
  const dx = by(left, node.w * z, 16, width - 16)
  const dy = by(top, node.h * z, 16, height - 96)
  if (dx || dy) fly(x + dx, y + dy, z)
}
