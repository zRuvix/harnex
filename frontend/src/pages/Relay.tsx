import { useEffect, useMemo, useRef, useState } from 'react'
import { long, minute } from '../clock'
import type { Id } from '../crew'
import { chat } from '../desk'
import { Icon } from '../icons'
import { Key, tint } from '../parts/Ui'
import { agentOf, nameOf, set, useStore, type Task } from '../store'
import { useHandOver } from './handOver'

/** One stretch of a task: with this agent, from then until then. */
interface Stretch { task: Task; owner: Id; by: Id; from: number; to: number; last: boolean; live: boolean; left: number; right: number; text: number; row: number }

const ROW = 52
const DOTS = 32
let ruler: CanvasRenderingContext2D | null = null
const widths = new Map<string, number>()
const widthOf = (text: string) => { const known = widths.get(text); if (known) return known; ruler ??= document.createElement('canvas').getContext('2d')!; ruler.font = "600 14.5px 'Onest Variable', sans-serif"; const width = Math.ceil(ruler.measureText(text).width) + 4; widths.set(text, width); return width }

/** Who had what, and when. Every agent has a lane, and a task that is handed on drops from one lane into the next. Its name is always there in full. */
export function Relay({ tasks, only, scale, setScale }: { tasks: Task[]; only: Id | null; scale: number; setScale: (next: (old: number) => number) => void }) {
  const everyone = useStore((state) => state.agents)
  const over = useStore((state) => state.over)
  const agents = only ? everyone.filter(({ id }) => id === only) : everyone
  const [now, setNow] = useState(minute)
  const [back, setBack] = useState(0)
  const [width, setWidth] = useState(0)
  const box = useRef<HTMLDivElement>(null)
  const drag = useRef<{ x: number; back: number } | null>(null)
  useEffect(() => { const timer = setInterval(() => setNow(minute()), 100); return () => clearInterval(timer) }, [])
  useEffect(() => {
    const element = box.current!
    const watch = new ResizeObserver(() => setWidth(element.clientWidth))
    watch.observe(element)
    const onWheel = (event: WheelEvent) => {
      if (event.ctrlKey || event.metaKey) { event.preventDefault(); setScale((old) => Math.min(160, Math.max(6, old * (event.deltaY > 0 ? 0.87 : 1.15)))); return }
      const by = Math.abs(event.deltaX) > Math.abs(event.deltaY) ? event.deltaX : event.shiftKey ? event.deltaY : 0
      if (by) { event.preventDefault(); setScale((s) => { setBack((old) => Math.max(0, old - by / s)); return s }) }
    }
    element.addEventListener('wheel', onWheel, { passive: false })
    return () => { watch.disconnect(); element.removeEventListener('wheel', onWheel) }
  }, [])
  const edge = width < 700 ? 40 : 110
  const x = (at: number) => width - edge - (now - back - at) * scale

  const { all, rows } = useMemo(() => {
    const all: Stretch[] = []
    for (const task of tasks) task.trail.forEach((step, i) => {
      const next = task.trail[i + 1]
      const live = !next && task.owner === step.to && task.done < 1
      const to = next?.at ?? (live ? now : task.end ?? now)
      const left = x(step.at)
      const right = Math.max(left + 8, x(to))
      // A name never runs off the right side, and stays in sight when its start has gone off to the left.
      const wide = widthOf(task.title)
      const text = Math.max(Math.min(left, width - wide - 8), Math.min(10, right - wide))
      all.push({ task, owner: step.to, by: step.by, from: step.at, to, last: !next, live, left, right, text, row: 0 })
    })
    const rows = new Map<Id, number>()
    const ends = new Map<Id, number[]>()
    for (const each of all.sort((a, b) => a.from - b.from)) {
      if (each.right < -10 || each.left > width + 10) { each.row = -1; continue }
      const mine = ends.get(each.owner) ?? []
      const start = Math.min(each.left, each.text)
      let row = mine.findIndex((end) => end <= start - 14)
      if (row < 0) row = mine.length
      mine[row] = Math.max(each.right, each.text + widthOf(each.task.title))
      each.row = row
      ends.set(each.owner, mine)
      rows.set(each.owner, mine.length)
    }
    return { all, rows }
  }, [tasks, now, scale, back, width])

  let top = 0
  const lanes = agents.map((agent) => { const lane = { agent, top, height: 42 + Math.max(1, rows.get(agent.id) ?? 1) * ROW + 6 }; top += lane.height + 4; return lane })
  const laneOf = (id: Id) => lanes.find(({ agent }) => agent.id === id)
  const yOf = (each: Stretch) => { const lane = laneOf(each.owner); return lane && each.row >= 0 ? lane.top + 40 + each.row * ROW : null }
  const step = [1, 2, 5, 10, 15, 30, 60, 120].find((each) => each * scale > 84) ?? 240
  const marks = Array.from({ length: 40 }, (_, i) => now - (i + 1) * step).filter((at) => x(at) > 24 && x(at) < width - 24)
  return (
    <>
      <div className="relay" ref={box} style={{ backgroundPositionX: x(0) }}
        onPointerDown={(event) => { if (event.button > 1 || (event.pointerType !== 'touch' && (event.target as Element).closest('button'))) return; drag.current = { x: event.clientX, back } }}
        onPointerMove={(event) => { if (!drag.current || Math.abs(event.clientX - drag.current.x) < 6) return; if (!event.currentTarget.hasPointerCapture(event.pointerId)) event.currentTarget.setPointerCapture(event.pointerId); setBack(Math.max(0, drag.current.back + (event.clientX - drag.current.x) / scale)) }}
        onPointerUp={() => { drag.current = null }} onPointerCancel={() => { drag.current = null }}>
        <div className="relay-in" style={{ height: top + 40 }}>
          {lanes.map(({ agent, top, height }) => (
            <div key={agent.id} className="lane" data-lane={agent.id} data-over={over === agent.id} style={{ top, height, ...tint(agent.color) }}>
              <button type="button" className="lane-name" onClick={() => chat(agent.id)}><Icon name={agent.icon} size={18} />{agent.name}</button>
            </div>
          ))}
          {width > 0 && all.map((each) => {
            // The way to who gets it next. It starts where the task was, or at the lane of who gave it.
            const y = yOf(each)
            const lane = laneOf(each.by)
            if (y === null || !lane || each.left < 0 || each.left > width) return null
            const before = all.find((other) => other.task.id === each.task.id && other.owner === each.by && Math.abs(other.to - each.from) < 0.001)
            const start = (before && yOf(before) !== null ? yOf(before)! + DOTS : lane.top + 22)
            const end = y + DOTS
            return <i key={`${each.task.id}-${each.from}-way`} className="hand-way" style={{ left: each.left, top: Math.min(start, end), height: Math.abs(end - start), ...tint(agentOf(each.by)?.color ?? '#888') }} />
          })}
          {width > 0 && all.map((each) => { const y = yOf(each); return y === null ? null : <Bar key={`${each.task.id}-${each.from}`} each={each} top={y} /> })}
          {marks.map((at) => <small key={at} className="relay-mark" style={{ left: x(at) }}>{long(at, now)}</small>)}
          {x(now) < width && <i className="relay-now" style={{ left: x(now) }}><small>now</small></i>}
        </div>
      </div>
      <div className="relay-keys">
        {back > 0.5 && <Key main icon="right" onClick={() => setBack(0)}>Back to now</Key>}
      </div>
    </>
  )
}

/** A line of dots, as long as it took, with the name over it. */
function Bar({ each: { task, owner, last, live, left, right, text }, top }: { each: Stretch; top: number }) {
  const hand = useHandOver(task)
  const open = useStore((state) => state.task === task.id)
  const color = useStore((state) => state.agents.find(({ id }) => id === owner)?.color ?? '#888')
  const start = Math.min(left, text)
  const done = task.done >= 1 && last
  return (
    <button type="button" className="bar" data-live={live} data-done={done} data-past={!last} data-open={open} aria-label={`${task.title}, with ${nameOf(owner)}`} style={{ left: start, width: Math.max(right, text + widthOf(task.title)) - start, top, ...tint(color) }} {...hand} onKeyDown={(event) => { if (event.key === 'Enter') set({ task: task.id }) }}>
      <b style={{ left: text - start }}>{task.title}</b>
      <span className="bar-dots" style={{ left: left - start, width: right - left }} />
      {done && <span className="bar-end" style={{ left: right - start - 8 }}><Icon name="check" size={14} /></span>}
      {live && <span className="bar-end bar-head" style={{ left: right - start - 5 }} />}
    </button>
  )
}
