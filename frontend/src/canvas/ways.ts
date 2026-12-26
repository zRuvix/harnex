/** The way a wire takes from one node to another. */
import type { Node, WireStyle } from '../store'

export interface Point { x: number; y: number }
export type Side = 'left' | 'right' | 'top' | 'bottom'

export const port = (node: Node, side: Side): Point => side === 'left' ? { x: node.x, y: node.y + node.h / 2 } : side === 'right' ? { x: node.x + node.w, y: node.y + node.h / 2 } : side === 'top' ? { x: node.x + node.w / 2, y: node.y } : { x: node.x + node.w / 2, y: node.y + node.h }

/** The sides that face each other. */
function sides(a: Node, b: Node): [Side, Side] {
  const across = Math.max(b.x - (a.x + a.w), a.x - (b.x + b.w))
  const down = Math.max(b.y - (a.y + a.h), a.y - (b.y + b.h))
  if (across >= down) return b.x + b.w / 2 >= a.x + a.w / 2 ? ['right', 'left'] : ['left', 'right']
  return b.y + b.h / 2 >= a.y + a.h / 2 ? ['bottom', 'top'] : ['top', 'bottom']
}

export function wayBetween(from: Point, side: Side | null, to: Point, style: WireStyle): Point[] {
  const flat = side === null ? Math.abs(to.x - from.x) > Math.abs(to.y - from.y) : side === 'left' || side === 'right'
  if (style === 'straight') return [from, to]
  if (style === 'step') {
    if (flat ? Math.abs(from.y - to.y) < 1 : Math.abs(from.x - to.x) < 1) return [from, to]
    if (flat) { const x = Math.round((from.x + to.x) / 2); return [from, { x, y: from.y }, { x, y: to.y }, to] }
    const y = Math.round((from.y + to.y) / 2)
    return [from, { x: from.x, y }, { x: to.x, y }, to]
  }
  const pull = Math.max(40, (flat ? Math.abs(to.x - from.x) : Math.abs(to.y - from.y)) * 0.5)
  const ahead = flat ? { x: Math.sign(to.x - from.x || 1) * pull, y: 0 } : { x: 0, y: Math.sign(to.y - from.y || 1) * pull }
  const points: Point[] = []
  for (let i = 0; i <= 28; i++) {
    const t = i / 28
    const u = 1 - t
    const c1 = 3 * u * u * t
    const c2 = 3 * u * t * t
    points.push({ x: u ** 3 * from.x + c1 * (from.x + ahead.x) + c2 * (to.x - ahead.x) + t ** 3 * to.x, y: u ** 3 * from.y + c1 * (from.y + ahead.y) + c2 * (to.y - ahead.y) + t ** 3 * to.y })
  }
  return points
}

export function way(a: Node, b: Node, style: WireStyle): Point[] {
  const [one, two] = sides(a, b)
  return wayBetween(port(a, one), one, port(b, two), style)
}

export const lengthOf = (points: Point[]) => points.reduce((sum, point, i) => (i ? sum + Math.hypot(point.x - points[i - 1].x, point.y - points[i - 1].y) : 0), 0)

/** The point this far along, and whether the way runs across there. */
export function along(points: Point[], far: number): Point & { flat: boolean } {
  let left = far
  for (let i = 1; i < points.length; i++) {
    const a = points[i - 1]
    const b = points[i]
    const length = Math.hypot(b.x - a.x, b.y - a.y)
    if (left <= length || i === points.length - 1) {
      const t = length ? Math.min(1, Math.max(0, left / length)) : 0
      return { x: a.x + (b.x - a.x) * t, y: a.y + (b.y - a.y) * t, flat: Math.abs(b.x - a.x) >= Math.abs(b.y - a.y) }
    }
    left -= length
  }
  return { ...points[0], flat: true }
}

export function distanceTo(points: Point[], x: number, y: number) {
  let best = Infinity
  for (let i = 1; i < points.length; i++) {
    const a = points[i - 1]
    const b = points[i]
    const dx = b.x - a.x
    const dy = b.y - a.y
    const t = Math.min(1, Math.max(0, ((x - a.x) * dx + (y - a.y) * dy) / (dx * dx + dy * dy || 1)))
    best = Math.min(best, Math.hypot(x - a.x - dx * t, y - a.y - dy * t))
  }
  return best
}
