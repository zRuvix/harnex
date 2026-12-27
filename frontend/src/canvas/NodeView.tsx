import { memo, useEffect, useLayoutEffect, useRef, useState } from 'react'
import { type Agent } from '../crew'
import { Icon } from '../icons'
import { askOf, changeAgent, changeNode, changeTask, filesOf, get, helpersOf, set, tasksOf, useSame, useStore, type Node, type SharedFile, type Task } from '../store'
import { Answers } from '../parts/Answers'
import { HelperRow } from '../parts/Helpers'
import { isPicture, kindOf } from '../parts/Picture'
import { moodName } from '../parts/Ui'
import { plain } from '../parts/Words'
import { go } from '../desk'
import { board } from './board'
import { Live } from '../parts/Live'
import { close, take } from '../tabs'
import { ownerOf } from './pages'
import { Screen } from './Screen'
import type { Side } from './ways'

const SIDES: Side[] = ['left', 'right', 'top', 'bottom']

/** The wires go to the real edges, so heights are measured. All that changed at once is told at once. */
const heights = new ResizeObserver((entries) => {
  const now = new Map(entries.map(({ target, borderBoxSize }) => [(target as HTMLElement).dataset.node!, Math.round(borderBoxSize[0].blockSize)]))
  if (get().nodes.some(({ id, h }) => now.get(id) && now.get(id) !== h)) set(({ nodes }) => ({ nodes: nodes.map((node) => { const h = now.get(node.id); return h && h !== node.h ? { ...node, h } : node }) }))
})

export const NodeView = memo(function NodeView({ node }: { node: Node }) {
  const root = useRef<HTMLElement>(null)
  const picked = useStore((state) => state.picked.includes(node.id))
  const over = useStore((state) => state.over === node.id)
  const agent = useStore((state) => (node.kind === 'agent' ? state.agents.find(({ id }) => id === node.id) : undefined))
  const page = node.kind === 'page' ? ownerOf(node) : null
  const color = useStore((state) => state.agents.find(({ id }) => id === (page ?? node.id))?.color)
  const browses = useStore((state) => (node.kind === 'agent' || !!page) && state.tabs.some((tab) => tab.owner === (page ?? node.id) && tab.busy && !tab.taken))

  useLayoutEffect(() => {
    const element = root.current!
    heights.observe(element)
    element.toggleAttribute('data-hidden', board.hidden.has(node.id))
    return () => heights.unobserve(element)
  }, [node.id])

  return (
    <article
      ref={root}
      className="node"
      data-node={node.id}
      data-kind={node.kind}
      data-picked={picked}
      data-over={over}
      data-locked={!!node.locked}
      data-folded={!!node.folded}
      data-browses={browses}
      aria-label={agent?.name ?? { note: 'Note', task: 'Task', file: 'File', agent: 'Agent', page: 'Page' }[node.kind]}
      style={{ transform: `translate(${node.x}px, ${node.y}px)`, width: node.w, '--c': color ?? '#fff' } as React.CSSProperties}
    >
      {agent && <AgentNode agent={agent} width={node.w} more={node.more} folded={!!node.folded} />}
      {node.kind === 'task' && <LooseTask id={node.id} more={node.more} />}
      {node.kind === 'note' && <Note node={node} />}
      {page && <PageNode owner={page} />}
      {node.kind === 'file' && <FileNode id={node.id} />}
      {agent && SIDES.map((side) => <i key={side} className="port" data-port={side} />)}
      {!node.folded && node.kind !== 'file' && <i className="size" data-size />}
    </article>
  )
})

/** Moving a card changes nothing in it, so what is inside is left alone while it is dragged. */
const AgentNode = memo(function AgentNode({ agent, width, more, folded }: { agent: Agent; width: number; more: number; folded: boolean }) {
  return (
    <>
      <Head agent={agent} />
      {!folded && <>
        <Screen id={agent.id} width={width - 34} />
        <Doing id={agent.id} more={more} />
        <Helpers id={agent.id} />
        <Asks id={agent.id} />
        <Made id={agent.id} />
        <Rows id={agent.id} />
      </>}
      <div className="far"><Icon name={agent.icon} size={46} /><b>{agent.name}</b></div>
    </>
  )
})

function Head({ agent }: { agent: Agent }) {
  const { id } = agent
  const mood = useStore((state) => state.mood[id])
  const paused = useStore((state) => state.paused)
  const naming = useStore((state) => state.naming === id)
  return (
    <header>
      <Icon name={agent.icon} size={22} />
      {naming ? <Naming value={agent.name} onDone={(name) => { if (name) changeAgent(id, { name }); set({ naming: null }) }} /> : <span className="node-name"><b>{agent.name}</b><small>{agent.title ?? 'Nothing yet'}</small></span>}
      <span className="node-mood" data-state={mood === 'ask' ? 'ask' : undefined}>{moodName(agent, mood, paused)}</span>
    </header>
  )
}

/** What it says or does right now: its words as they come, or its last lines. */
function Doing({ id, more }: { id: string; more: number }) {
  const says = useStore((state) => state.says[id])
  const words = useStore((state) => state.words[id])
  const count = 3 + Math.floor(more / 20)
  const lines = useSame((state) => (state.logs[id] ?? []).slice(-count))
  return (
    <div className="node-text" style={{ height: 62 + more }}>
      {words ? <p className="node-words">{plain(words.slice(-90 * count)).slice(-34 * count).replace(/^\S*\s/, '')}</p> : says ? <Typed key={says.id} text={plain(says.text)} /> : lines.map((line, i) => <code key={i} data-new={i === lines.length - 1}>{plain(line.text)}</code>)}
    </div>
  )
}

/** The page an agent has open, as a window. The person can use it right here. */
function PageNode({ owner }: { owner: string }) {
  const tab = useStore((state) => state.tabs.find((each) => each.owner === owner))
  const name = useStore((state) => state.agents.find(({ id }) => id === owner)?.name)
  const icon = useStore((state) => state.agents.find(({ id }) => id === owner)?.icon)
  // The canvas is under every page. Pictures only come while somebody sees it.
  const seen = useStore((state) => state.page === 'canvas')
  // Whoever leaves gives the mouse back, or the agent would wait forever.
  useEffect(() => () => { const taken = seen && get().tabs.find((each) => each.owner === owner && each.taken); if (taken) take(taken.id, false) }, [owner, seen])
  const taken = !!tab?.taken
  return (
    <>
      <header>
        <Icon name={icon ?? 'globe'} size={20} />
        <span className="node-name"><b>{tab?.title || tab?.url || 'A page'}</b><small>{taken ? `${name} waits for you` : tab?.busy ? `${name} is using it` : tab?.url || name}</small></span>
        {tab && <>
          <button type="button" className="page-key" data-on={taken} onClick={() => take(tab.id, !taken)}>{taken ? 'Hand it back' : 'Take control'}</button>
          <button type="button" className="page-key" aria-label="Open it large" title="Open it large" onClick={() => void go('browser', { watched: tab.id })}><Icon name="full" size={16} /></button>
          <button type="button" className="page-key" aria-label="Close the page" title="Close the page" onClick={() => close(tab.id)}><Icon name="close" size={16} /></button>
        </>}
      </header>
      {/* While the person uses the page, the canvas leaves the mouse and the wheel alone. */}
      <div className="page-view" data-taken={taken} data-ui={taken || undefined}>{seen && tab && <Live key={tab.id} tab={tab} />}</div>
    </>
  )
}

function Helpers({ id }: { id: string }) {
  const going = useSame((state) => helpersOf(state.helpers, id).filter(({ state }) => state === 'going'))
  if (!going.length) return null
  return <ul className="node-helpers">{going.slice(-3).map((helper) => <HelperRow key={helper.id} helper={helper} />)}{going.length > 3 && <li className="helper-more">{going.length - 3} more</li>}</ul>
}

function Asks({ id }: { id: string }) {
  const ask = useStore((state) => askOf(state.talk, id))
  if (!ask) return null
  return <div className="node-ask"><p>{ask.text}</p><Answers ask={ask} /></div>
}

function Made({ id }: { id: string }) {
  const made = useSame((state) => filesOf(state.files, id).filter(isPicture).slice(-3))
  if (!made.length) return null
  return <div className="node-made">{made.map((file) => <button key={file.id} type="button" title={file.name} aria-label={`Open ${file.name}`} onClick={() => void go('shared', { file: file.id })}><img src={file.src} alt="" draggable={false} decoding="async" /></button>)}</div>
}

function Rows({ id }: { id: string }) {
  const open = useSame((state) => tasksOf(state.tasks, id).filter(({ done }) => done < 1))
  return <>{open.slice(0, 4).map((task) => <Row key={task.id} task={task} />)}{open.length > 4 && <p className="you-line">{open.length - 4} more</p>}</>
}

/** A task inside an agent. It can be dragged out. */
const Row = memo(function Row({ task }: { task: Task }) {
  return (
    <div className="row" data-row={task.id} data-done={false}>
      <span>{task.title}</span>
      <b>{Math.round(task.done * 100)}%</b>
      <i style={{ transform: `scaleX(${task.done})` }} />
    </div>
  )
})

const WORD = 70
/** Word by word. A word is there or it isn't. */
function Typed({ text }: { text: string }) {
  const words = text.split(' ')
  const [count, setCount] = useState(1)
  useEffect(() => {
    if (count >= words.length) return
    // Long words go faster, or nobody would wait for the end.
    const timer = setTimeout(() => setCount(count + Math.ceil(words.length / 60)), WORD)
    return () => clearTimeout(timer)
  }, [count, words.length])
  return <p className="node-words">{words.slice(0, count).join(' ')}</p>
}

function Naming({ value, onDone }: { value: string; onDone: (value: string) => void }) {
  const done = useRef(false)
  const end = (text: string) => { if (!done.current) { done.current = true; onDone(text.trim()) } }
  return <input className="naming" aria-label="Name" defaultValue={value} maxLength={40} autoFocus onFocus={(event) => event.target.select()} onBlur={(event) => end(event.target.value)} onKeyDown={(event) => { event.stopPropagation(); if (event.key === 'Enter') end(event.currentTarget.value); if (event.key === 'Escape') end(value) }} />
}

function LooseTask({ id, more }: { id: string; more: number }) {
  const task = useStore((state) => state.tasks.find((each) => `task-${each.id}` === id))
  const [naming, setNaming] = useState(false)
  useEffect(() => {
    const onName = (event: Event) => { if ((event as CustomEvent).detail === id) setNaming(true) }
    addEventListener('name-task', onName)
    return () => removeEventListener('name-task', onName)
  }, [id])
  if (!task) return null
  return (
    <>
      <header>{naming ? <Naming value={task.title} onDone={(title) => { if (title) changeTask(task.id, { title }); setNaming(false) }} /> : <b>{task.title}</b>}</header>
      <p className="you-line" style={{ minHeight: 19 + more }}>Drag onto an agent</p>
      <div className="far"><b>{task.title}</b></div>
    </>
  )
}

/** A file that lies on the canvas. Drag it onto an agent to give it to that one. */
function FileNode({ id }: { id: string }) {
  const file = useStore((state) => state.files.find((each) => `file-${each.id}` === id)) as SharedFile | undefined
  if (!file) return <p className="you-line">This file is gone</p>
  return (
    <>
      <span className="file-in">{isPicture(file) ? <img src={file.src} alt="" draggable={false} decoding="async" /> : file.words ? <code>{file.words.slice(0, 260)}</code> : <Icon name={kindOf(file.mime)} size={38} />}</span>
      <b className="file-name">{file.name}</b>
      <div className="far"><b>{file.name}</b></div>
    </>
  )
}

function Note({ node }: { node: Node }) {
  return <textarea aria-label="Note" placeholder="Write something" value={node.text} style={{ height: 88 + node.more }} spellCheck={false} onChange={(event) => changeNode(node.id, { text: event.target.value })} onKeyDown={(event) => { event.stopPropagation(); if (event.key === 'Escape') event.currentTarget.blur() }} />
}
