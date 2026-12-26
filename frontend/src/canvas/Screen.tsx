import { useEffect, useLayoutEffect, useRef, useState } from 'react'
import type { Id } from '../crew'
import { agentOf, get, nodeOf } from '../store'
import { camera } from './camera'

/** How many rows of dots there are. */
const ROWS = 7

type Draw = () => void
const screens = new Set<Draw>()
let timer = 0
/** All of them change at the same moment, eleven times a second. Nothing in between. */
function start() { timer ||= window.setInterval(() => { if (!document.hidden) screens.forEach((draw) => draw()) }, 90) }

/** A dot that was drawn once is copied from then on. */
const dots = new Map<string, HTMLCanvasElement>()
function dot(color: string, cell: number, r: number) {
  const key = `${color} ${cell} ${r}`
  const old = dots.get(key)
  if (old) return old
  const canvas = document.createElement('canvas')
  canvas.width = canvas.height = cell
  const paint = canvas.getContext('2d')!
  paint.fillStyle = color
  paint.beginPath(); paint.arc(cell / 2, cell / 2, r, 0, 6.3); paint.fill()
  dots.set(key, canvas)
  return canvas
}

/** What an agent is doing, on a small screen of dots. */
export function Screen({ id, width, pitch: PITCH = 6 }: { id: Id; width: number; pitch?: number }) {
  const canvas = useRef<HTMLCanvasElement>(null)
  const columns = Math.floor(width / PITCH)

  useEffect(() => {
    const element = canvas.current!
    const onCanvas = !!element.closest('.world')
    // Whole pixels for each dot, so that copies fit without a blur.
    const cell = Math.round(PITCH * Math.min(devicePixelRatio || 1, 2) * (onCanvas ? 1.5 : 1))
    element.width = columns * cell
    element.height = ROWS * cell
    const paint = element.getContext('2d')!
    const still = get().calm || matchMedia('(prefers-reduced-motion: reduce)').matches
    const middle = Math.floor(columns / 2)
    let bars = Array.from({ length: columns }, () => 0)
    let shown = new Uint8Array(columns * ROWS).fill(9)
    let count = 0
    let was = ''
    let over = false
    const draw = () => {
      const agent = agentOf(id)
      if (!agent || (onCanvas && !inSight(id))) return
      const { mood: moods, paused } = get()
      const mood = paused || agent.held ? 'held' : moods[id] ?? 'idle'
      const key = `${mood}${agent.color}`
      if (key !== was) { was = key; count = 0; over = false; shown.fill(9) }
      // These don't move, so once is enough.
      if (over) return
      count++
      if (still || mood === 'held' || (mood === 'done' && count > columns)) over = true
      if (mood === 'idle' && count > 1 && count % 3) return
      const on = dot(mood === 'held' ? '#9a9a9a' : agent.color, cell, cell * 0.367)
      const off = dot('#4a4a4a', cell, cell * 0.183)
      let from = 0
      if (mood === 'work') {
        const next = Math.max(1, Math.min(ROWS, (bars[columns - 1] || 3) + Math.round((Math.random() - 0.5) * 5)))
        bars = [...bars.slice(1), next]
        // Everything moves one to the left, so only the last column is new.
        if (count > 1) { paint.globalCompositeOperation = 'copy'; paint.drawImage(element, -cell, 0); paint.globalCompositeOperation = 'source-over'; from = columns - 1 }
      }
      if (mood === 'talk') bars = bars.map((_, i) => Math.round((Math.abs(Math.sin(i * 0.33 + count * 0.8)) * 0.6 + Math.random() * 0.4) * ROWS))
      for (let i = from; i < columns; i++) for (let j = 0; j < ROWS; j++) {
        const lit = mood === 'work' ? ROWS - 1 - j < bars[i]
          : mood === 'talk' ? Math.abs(j - 3) <= bars[i] / 2 - 0.5
          : mood === 'ask' ? (i + j + count) % 8 < 3
          : mood === 'done' ? i <= count * 3
          : mood === 'held' ? j > 0 && j < 6 && (i === middle - 3 || i === middle - 2 || i === middle + 1 || i === middle + 2)
          : mood === 'waking' ? ((i * 37 + j * 91) % 23) / 23 < count / 12
          : j === 3 && i === Math.floor(count / 3) % columns
        const at = i * ROWS + j
        if (mood !== 'work' && shown[at] === Number(lit)) continue
        shown[at] = Number(lit)
        paint.clearRect(i * cell, j * cell, cell, cell)
        paint.drawImage(lit ? on : off, i * cell, j * cell)
      }
    }
    screens.add(draw)
    start()
    draw()
    return () => { screens.delete(draw) }
  }, [id, columns, PITCH])

  return <canvas ref={canvas} className="screen" style={{ width: columns * PITCH, height: ROWS * PITCH }} aria-hidden="true" />
}

/** What nobody can see is not drawn: another page, far away, or beyond the edge. */
function inSight(id: Id) {
  const { x, y, z, width, height } = camera
  const node = nodeOf(id)
  if (get().page !== 'canvas' || !node || z < 0.5 || node.folded) return false
  const left = node.x * z + x
  const top = node.y * z + y
  return left < width && top < height && left + node.w * z > 0 && top + node.h * z > 0
}

/** As wide as the place it is in. */
export function WideScreen({ id, pitch }: { id: Id; pitch?: (width: number) => number }) {
  const box = useRef<HTMLSpanElement>(null)
  const [width, setWidth] = useState(0)
  useLayoutEffect(() => {
    const watch = new ResizeObserver(() => setWidth(box.current?.clientWidth ?? 0))
    watch.observe(box.current!)
    return () => watch.disconnect()
  }, [])
  return <span ref={box} className="wide-screen">{width > 0 && <Screen id={id} width={width} pitch={pitch?.(width)} />}</span>
}
