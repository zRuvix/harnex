import { useEffect, useRef } from 'react'
import { YOU, type Agent, type Id } from '../crew'
import { way } from '../canvas/ways'
import { get, type Node, type Wire } from '../store'

interface Props { agents: Agent[]; nodes: Node[]; wires: Wire[]; /** Moves along with what the agents do right now. */ live?: boolean; pitch?: number; label?: string }

/** A whole canvas, small, made of nothing but dots. */
export function DotMap({ agents, nodes, wires, live, pitch = 7, label }: Props) {
  const canvas = useRef<HTMLCanvasElement>(null)
  const now = useRef({ agents, nodes, wires })
  now.current = { agents, nodes, wires }

  useEffect(() => {
    const element = canvas.current!
    let grown = get().calm || matchMedia('(prefers-reduced-motion: reduce)').matches ? 99 : 0
    let key = ''
    let count = 0
    const bars = new Map<Id, number[]>()
    const draw = () => {
      const { agents, nodes, wires } = now.current
      const w = element.clientWidth
      const h = element.clientHeight
      const paint = element.getContext('2d')
      if (!paint || !w) return
      count++
      const { mood, paused } = get()
      const next = `${w},${h},${grown > 14},${agents.map(({ id, color }) => id + color).join()},${nodes.map(({ x, y }) => x + y).join()},${wires.length}`
      if (!live && next === key && grown > 14) return
      key = next
      grown++
      const ratio = Math.min(devicePixelRatio || 1, 2)
      if (element.width !== Math.round(w * ratio)) element.width = Math.round(w * ratio)
      if (element.height !== Math.round(h * ratio)) element.height = Math.round(h * ratio)
      paint.setTransform(ratio, 0, 0, ratio, 0, 0)
      paint.clearRect(0, 0, w, h)
      const shown = nodes.filter(({ kind }) => kind !== 'note' && kind !== 'task' && kind !== 'page')
      const left = Math.min(...shown.map(({ x }) => x))
      const top = Math.min(...shown.map(({ y }) => y))
      const width = Math.max(...shown.map(({ x, w }) => x + w)) - left
      const height = Math.max(...shown.map(({ y, h }) => y + h)) - top
      const scale = Math.min((w - pitch * 4) / width, (h - pitch * 4) / height, pitch / 14)
      const columns = Math.floor(w / pitch)
      const rows = Math.floor(h / pitch)
      const ox = (w - width * scale) / 2 - left * scale
      const oy = (h - height * scale) / 2 - top * scale
      const cell = (x: number, y: number): [number, number] => [Math.floor((x * scale + ox) / pitch), Math.floor((y * scale + oy) / pitch)]
      const lit = new Map<number, string>()
      const at = (i: number, j: number) => j * columns + i
      for (const wire of wires) {
        const a = nodes.find(({ id }) => id === wire.a)
        const b = nodes.find(({ id }) => id === wire.b)
        if (!a || !b) continue
        const points = way(a, b, 'step')
        const cells: number[] = []
        for (let k = 1; k < points.length; k++) {
          const [i0, j0] = cell(points[k - 1].x, points[k - 1].y)
          const [i1, j1] = cell(points[k].x, points[k].y)
          const steps = Math.max(Math.abs(i1 - i0), Math.abs(j1 - j0), 1)
          for (let s = 0; s <= steps; s++) cells.push(at(Math.round(i0 + ((i1 - i0) * s) / steps), Math.round(j0 + ((j1 - j0) * s) / steps)))
        }
        cells.forEach((index) => lit.set(index, '#6a6a6a'))
        // Somebody at one of its ends is talking.
        const speaker = live && !paused ? [wire.a, wire.b].find((id) => mood[id] === 'talk') : undefined
        if (speaker && cells.length) { const k = count % cells.length; lit.set(cells[speaker === wire.a ? k : cells.length - 1 - k], agents.find(({ id }) => id === speaker)?.color ?? '#fff') }
      }
      for (const node of shown) {
        const agent = agents.find(({ id }) => id === node.id)
        const color = node.id === YOU ? '#ffffff' : agent?.color ?? '#8a8a8a'
        const [i0, j0] = cell(node.x, node.y)
        const wide = Math.max(2, Math.round((node.w * scale) / pitch))
        const high = Math.max(2, Math.round((node.h * scale) / pitch))
        const works = live && !paused && !agent?.held && mood[node.id] === 'work'
        const asks = live && mood[node.id] === 'ask'
        let bar = bars.get(node.id)
        if (works) { bar = bar?.length === wide ? [...bar.slice(1), Math.max(1, Math.min(high, (bar.at(-1) ?? 2) + Math.round((Math.random() - 0.5) * 3)))] : Array.from({ length: wide }, () => 1 + Math.floor(Math.random() * high)); bars.set(node.id, bar) }
        for (let i = 0; i < wide; i++) for (let j = 0; j < high; j++) {
          const on = works ? high - 1 - j < bar![i] : asks ? (i + j + count) % 4 < 2 : true
          lit.set(at(i0 + i, j0 + j), on ? color : '#3d3d3d')
        }
      }
      for (let j = 0; j < rows; j++) for (let i = 0; i < columns; i++) {
        const color = lit.get(at(i, j))
        // It comes up from the left, a few columns at a time.
        const there = color && i < grown * Math.max(4, columns / 7)
        paint.fillStyle = there ? color : '#2b2b2b'
        paint.beginPath()
        paint.arc((i + 0.5) * pitch, (j + 0.5) * pitch, there ? pitch * 0.36 : pitch * 0.14, 0, 6.3)
        paint.fill()
      }
    }
    draw()
    const timer = setInterval(draw, 90)
    return () => clearInterval(timer)
  }, [live, pitch])

  return <canvas ref={canvas} className="dot-map" role="img" aria-label={label ?? `${agents.length} agents on a canvas`} />
}
