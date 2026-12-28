import { useEffect, useRef, useState } from 'react'
import type { Agent } from '../crew'
import { SPANS, thousands, useUsage, type Span } from '../data/usage'
import { NEARLY, iconOf, loadLimits, nameFor, usedOf } from '../data/harnesses'
import { link } from '../live/link'
import { hold } from '../actions'
import { calm } from '../fx'
import { Icon } from '../icons'
import { Bare } from '../parts/Bars'
import { Loading } from '../parts/Loading'
import { Choice, Dots, Key, Name, Toggle, tint } from '../parts/Ui'
import { changeAgent, set, useStore } from '../store'
import { chat, go } from '../desk'

const sum = (all: number[]) => all.reduce((total, each) => total + each, 0)
const ROWS = 8
const UNITS = [0.01, 0.02, 0.05, 0.1, 0.2, 0.5, 1, 2, 3, 4, 5, 8, 10, 15, 20, 25, 40, 50, 60, 80, 100, 150, 200]

/** Every agent has a chart of its own, all on the same scale. One dot is always the same number of tokens. */
export function Usage() {
  const agents = useStore((state) => state.agents)
  const stop = useStore((state) => state.stopAtLimit)
  const [span, setSpan] = useState<Span>('day')
  const [table, setTable] = useState(false)
  const [over, setOver] = useState<number | null>(null)
  const spans = SPANS()
  const usage = useUsage(span)
  const { count, label } = spans[span]
  const box = useRef<HTMLDivElement>(null)
  const [width, setWidth] = useState(0)
  useEffect(() => { if (!box.current) return; const watch = new ResizeObserver(([entry]) => setWidth(entry.contentRect.width)); watch.observe(box.current); return () => watch.disconnect() }, [table])
  const all = agents.map((agent) => ({ agent, values: usage.of(agent.id) }))
  // How many dots fit beside each other in a column, and what each one then has to stand for, so that the highest column just fits.
  const chart = width > 760 ? width - 172 : width
  const across = Math.max(1, Math.min(8, Math.floor((chart / count - 5) / 10.5)))
  const highest = Math.max(0.01, ...all.flatMap(({ values }) => values))
  const dot = UNITS.find((unit) => highest / unit <= ROWS * across) ?? 500
  const total = sum(all.map(({ values }) => sum(values)))
  const most = all.toSorted((a, b) => sum(b.values) - sum(a.values))[0]
  return (
    <div className="page scroll usage">
      <header className="page-head"><h1>Usage</h1><Choice label="How far back" value={span} onChange={setSpan} options={(Object.keys(spans) as Span[]).map((value) => ({ value, name: spans[value].name }))} /><Key icon="table" on={table} onClick={() => setTable(!table)}>{table ? 'Show dots' : 'Show numbers'}</Key></header>
      <p className="usage-sum"><b>{thousands(total)}</b> tokens{most && total > 0 ? <>, and {most.agent.name} used the most. </> : '. '}<span>{link.on ? 'What an agent does not count itself is estimated from what it read.' : 'Sample numbers.'}</span></p>
      {table ? <Numbers all={all} span={span} /> : (
        <div className="dot-charts" ref={box}>
          <p className="soft">One dot is {dot < 1 ? `${Math.round(dot * 1000)}` : `${dot}k`} tokens.{over !== null && <> {span === 'day' ? 'At ' : ''}{label(over).replace(/^\w/, (letter) => (span === 'day' ? letter : letter.toUpperCase()))}: {thousands(sum(all.map(({ values }) => values[over] ?? 0)))} together.</>}</p>
          {all.map(({ agent, values }, i) => <DotChart key={agent.id} agent={agent} values={values} span={span} dot={dot} across={across} over={over} onOver={setOver} last={i === all.length - 1} />)}
        </div>
      )}
      <Plans />
      <h2 className="part-head">Limits for a day</h2>
      <div className="right" data-on={stop}><Icon name="pause" size={20} /><span>Pause an agent when it reaches its limit</span><Toggle on={stop} label="Pause an agent when it reaches its limit" onChange={(on) => set({ stopAtLimit: on })} /></div>
      <ul className="limits">{agents.map((agent) => <Limit key={agent.id} agent={agent} today={usage.today(agent.id)} />)}</ul>
      {!agents.length && <p className="none">Nobody is connected, so nothing is used. <button type="button" className="text-key" onClick={() => void go('start')}>Add somebody</button></p>}
    </div>
  )
}

/** What is left of what the person pays for, as the programs say it. */
function Plans() {
  const harnesses = useStore((state) => state.harnesses)
  const [looks, setLooks] = useState(true)
  const some = harnesses.length > 0
  useEffect(() => { if (!some) return; let here = true; void loadLimits().finally(() => { if (here) setLooks(false) }); return () => { here = false } }, [some])
  const all = harnesses.filter(({ told, plan }) => told?.account?.signedIn !== false && plan?.limits.length)
  if (!link.on || (!all.length && !looks)) return null
  return <>
    <h2 className="part-head">Your plans</h2>
    {!all.length && <Loading>Asking your agents</Loading>}
    <ul className="plans">{all.map(({ id, told, plan }) => (
      <li key={id}>
        <span className="plan-of"><Icon name={iconOf(id)} size={20} /><b>{nameFor(id)}</b><small>{told?.account?.plan}</small></span>
        <span className="plan-in">{plan!.limits.map((limit) => { const used = Math.round(usedOf(limit)); return (
          <span key={limit.name} className="plan-one" data-full={used >= NEARLY} title={told?.account?.who}>
            <b>{limit.name}</b><Dots part={used / 100} count={20} /><span>{used}% used</span><small>{resets(limit)}</small>
          </span>) })}</span>
      </li>
    ))}</ul>
  </>
}
function resets({ resets, when }: { resets: number | null; when: string }) {
  if (!resets) return when && `Starts again ${when}`
  const minutes = Math.round((resets - Date.now()) / 60_000)
  if (minutes <= 0) return 'Just started again'
  if (minutes < 60) return `Starts again in ${minutes} min`
  if (minutes < 24 * 60) return `Starts again in ${Math.floor(minutes / 60)} h ${minutes % 60} min`
  return `Starts again ${new Date(resets).toLocaleString('en', { weekday: 'short', month: 'short', day: 'numeric', hour: 'numeric', minute: '2-digit' })}`
}

function DotChart({ agent, values, span, dot, across, over, onOver, last }: { agent: Agent; values: number[]; span: Span; dot: number; across: number; over: number | null; onOver: (index: number | null) => void; last: boolean }) {
  const canvas = useRef<HTMLCanvasElement>(null)
  const { count, label, mark } = SPANS()[span]
  const total = sum(values)
  // The columns grow when the span changes, a row at a time.
  const grown = useRef(0)
  useEffect(() => { grown.current = calm() ? 99 : 0 }, [span])
  useEffect(() => {
    const element = canvas.current!
    let timer = 0
    const draw = () => {
      const w = element.clientWidth
      const h = element.clientHeight
      const ratio = Math.min(devicePixelRatio || 1, 2)
      element.width = Math.round(w * ratio)
      element.height = Math.round(h * ratio)
      const paint = element.getContext('2d')!
      paint.scale(ratio, ratio)
      const column = w / count
      const pitch = h / ROWS
      const step = Math.min(pitch, (column - 3) / across)
      for (let i = 0; i < count; i++) {
        // Wide columns hold several dots side by side.
        const dots = Math.min(ROWS * across, Math.round(values[i] / dot))
        for (let j = 0; j < ROWS; j++) for (let k = 0; k < across; k++) {
          const lit = j * across + k < dots && j < grown.current
          paint.fillStyle = lit ? agent.color : over === i ? '#5a5a5a' : '#2f2f2f'
          paint.globalAlpha = lit && over !== null && over !== i ? 0.5 : 1
          paint.beginPath()
          paint.arc(column * i + column / 2 + (k - (across - 1) / 2) * step, h - (j + 0.5) * pitch, lit ? pitch * 0.37 : pitch * 0.13, 0, 6.3)
          paint.fill()
        }
      }
      if (grown.current < ROWS) { grown.current++; timer = window.setTimeout(draw, 45) }
    }
    draw()
    const watch = new ResizeObserver(() => { clearTimeout(timer); draw() })
    watch.observe(element)
    return () => { clearTimeout(timer); watch.disconnect() }
  }, [values.join(), over, agent.color, span, dot, across])
  const at = (event: React.PointerEvent<HTMLElement>) => { const box = event.currentTarget.getBoundingClientRect(); return Math.min(count - 1, Math.max(0, Math.floor(((event.clientX - box.left) / box.width) * count))) }
  return (
    <div className="dot-chart" style={tint(agent.color)}>
      <button type="button" className="chart-name" onClick={() => chat(agent.id)}><Name id={agent.id} /><small>{over !== null ? `${thousands(values[over])}, ${label(over)}` : thousands(total)}</small></button>
      <div>
        <canvas ref={canvas} role="img" aria-label={`${agent.name} used ${thousands(total)} tokens`} onPointerMove={(event) => onOver(at(event))} onPointerDown={(event) => onOver(at(event))} onPointerLeave={() => onOver(null)} />
        {last && <span className="chart-marks">{Array.from({ length: count }, (_, i) => mark(i) && <small key={i} style={{ left: `${((i + 0.5) / count) * 100}%` }}>{mark(i)}</small>)}</span>}
      </div>
    </div>
  )
}

function Numbers({ all, span }: { all: { agent: Agent; values: number[] }[]; span: Span }) {
  const { count, label } = SPANS()[span]
  return (
    <div className="numbers"><table>
      <thead><tr><th scope="col">When</th>{all.map(({ agent }) => <th key={agent.id} scope="col"><Name id={agent.id} size={15} /></th>)}<th scope="col">Together</th></tr></thead>
      <tbody>{Array.from({ length: count }, (_, i) => i).filter((i) => all.some(({ values }) => values[i])).map((i) => <tr key={i}><th scope="row">{label(i)}</th>{all.map(({ agent, values }) => <td key={agent.id}>{thousands(values[i])}</td>)}<td>{thousands(sum(all.map(({ values }) => values[i])))}</td></tr>)}</tbody>
    </table></div>
  )
}

function Limit({ agent, today }: { agent: Agent; today: number }) {
  const stop = useStore((state) => state.stopAtLimit)
  const move = (by: number) => {
    const next = most + by
    changeAgent(agent.id, { most: next })
    // It stops at once when there is nothing left, and goes on when there is again.
    if (stop && (today >= next) !== (today >= most)) hold([agent.id], today >= next)
  }
  const most = agent.most ?? 400
  const part = Math.min(1, today / most)
  const COUNT = 40
  return (
    <li style={tint(agent.color)}>
      <Name id={agent.id} />
      <i className="cells" aria-hidden="true">{Array.from({ length: COUNT }, (_, i) => <i key={i} data-on={i < Math.round(part * COUNT)} />)}</i>
      <span className="limit-now">{thousands(today)} of {thousands(most)}{part >= 1 && ', full'}</span>
      <Bare icon="minus" label={`Lower the limit of ${agent.name}`} size={17} disabled={most <= 50} onClick={() => move(-50)} />
      <Bare icon="plus" label={`Raise the limit of ${agent.name}`} size={17} onClick={() => move(50)} />
    </li>
  )
}
