import { useEffect, useRef, useState } from 'react'
import { addTask, below } from '../actions'
import { ago, long, minute } from '../clock'
import { YOU, type Agent, type Id } from '../crew'
import { crumble } from '../fx'
import { Icon } from '../icons'
import { Bare } from '../parts/Bars'
import { Answers } from '../parts/Answers'
import { openAsks } from '../parts/Needs'
import { Choice, Key, menuUnder, moodName, tint } from '../parts/Ui'
import { agentOf, anyOf, get, nameOf, set, useStore, type Task } from '../store'
import { assign, finish, isWorking, leftOf } from '../story'
import { Relay } from './Relay'
import { OneTask } from './OneTask'
import { giveItems, useHandOver } from './handOver'
export { taskMenu } from './handOver'

type Group = 'you' | 'now' | 'next' | 'loose' | 'done'
const GROUPS: { group: Group; name: string }[] = [{ group: 'you', name: 'Needs you' }, { group: 'now', name: 'Working on it' }, { group: 'next', name: 'Next up' }, { group: 'loose', name: 'Not given yet' }, { group: 'done', name: 'Done' }]

/** Draws again twice a second, because the times on the page go on. */
export function useTick() { const [, tick] = useState(0); useEffect(() => { const timer = setInterval(() => tick((n) => n + 1), 500); return () => clearInterval(timer) }, []) }

/** What an agent asks about is the task it got last. */
const askOf = (task: Task) => {
  const { talk, tasks } = get()
  const ask = openAsks(talk).find(({ from }) => from === task.owner)
  if (!ask) return undefined
  const mine = tasks.filter(({ owner, done }) => owner === task.owner && done < 1)
  return mine.toSorted((a, b) => (b.trail.at(-1)?.at ?? 0) - (a.trail.at(-1)?.at ?? 0))[0]?.id === task.id ? ask : undefined
}
const groupOf = (task: Task): Group => (task.done >= 1 ? 'done' : task.owner === null ? 'loose' : askOf(task) ? 'you' : isWorking(task.id) ? 'now' : 'next')

export function Tasks() {
  useTick()
  const [view, setView] = useState<'now' | 'relay'>('now')
  const [only, setOnly] = useState<Id | null>(null)
  const [scale, setScale] = useState(() => (innerWidth < 700 ? 30 : 44))
  const [find, setFind] = useState('')
  const tasks = useStore((state) => state.tasks)
  const agents = useStore((state) => state.agents)
  const open = tasks.find(({ id }) => id === get().task)
  useStore((state) => state.task)
  const wanted = find.trim().toLowerCase()
  // Whoever is chosen may have been unplugged since.
  const who = only && agentOf(only) ? only : null
  const shown = tasks.filter((task) => (!wanted || task.title.toLowerCase().includes(wanted)) && (!who || task.owner === who || (view === 'relay' && task.trail.some(({ to }) => to === who))))
  return (
    <div className="page tasks-page" data-open={!!open}>
      <section className="board">
        <header className="page-head">
          <h1>Tasks</h1>
          <Choice label="How to show them" value={view} onChange={setView} options={[{ value: 'now', name: 'Now', icon: 'tasks' }, { value: 'relay', name: 'Relay', icon: 'swap' }]} />
          {view === 'relay' && <span className="zoom"><Bare icon="minus" label="Show more time" size={18} onClick={() => setScale((old) => Math.max(6, old / 1.4))} /><Bare icon="plus" label="Show less time" size={18} onClick={() => setScale((old) => Math.min(160, old * 1.4))} /></span>}
          <label className="find-in"><Icon name="search" size={17} /><input value={find} placeholder="Find a task" aria-label="Find a task" onChange={(event) => setFind(event.target.value)} /></label>
        </header>
        <Dock agents={agents} tasks={tasks} only={who} onOnly={setOnly} />
        {view === 'relay' ? <Relay tasks={shown} only={who} scale={scale} setScale={setScale} /> : <Now tasks={shown} filtered={!!wanted || !!who} />}
        <Add to={who} />
      </section>
      {open && <OneTask key={open.id} task={open} />}
    </div>
  )
}

/** Everybody, with what they have to do. Press one to see only theirs. Drop a task on one to hand it over. */
function Dock({ agents, tasks, only, onOnly }: { agents: Agent[]; tasks: Task[]; only: Id | null; onOnly: (id: Id | null) => void }) {
  const mood = useStore((state) => state.mood)
  const paused = useStore((state) => state.paused)
  const over = useStore((state) => state.over)
  const carry = useStore((state) => !!state.carry)
  const count = tasks.filter(({ done }) => done < 1).length
  return (
    <div className="dock" role="group" aria-label="Show the tasks of" data-carry={carry}>
      <button type="button" className="dock-one" aria-pressed={!only} onClick={() => onOnly(null)}><Icon name="team" size={22} /><span><b>Everyone</b><small>{count} open</small></span></button>
      {agents.map((agent) => {
        const mine = tasks.filter(({ owner, done }) => owner === agent.id && done < 1).length
        return (
          <button key={agent.id} type="button" className="dock-one" data-lane={agent.id} data-over={over === agent.id} aria-pressed={only === agent.id} style={tint(agent.color)} onClick={() => onOnly(only === agent.id ? null : agent.id)}>
            <Icon name={agent.icon} size={22} /><span><b>{agent.name}</b><small>{over === agent.id ? 'Let go to hand it over' : mood[agent.id] === 'ask' ? 'Needs you' : mine ? `${mine} open` : moodName(agent, mood[agent.id], paused)}</small></span>
          </button>
        )
      })}
    </div>
  )
}

function Now({ tasks, filtered }: { tasks: Task[]; filtered: boolean }) {
  const [all, setAll] = useState(false)
  // An answer moves its task to another group at once.
  useStore((state) => state.talk)
  const groups = GROUPS.map((each) => ({ ...each, tasks: tasks.filter((task) => groupOf(task) === each.group).sort((a, b) => (each.group === 'done' ? (b.end ?? 0) - (a.end ?? 0) : Number(!!b.first) - Number(!!a.first) || b.done - a.done)) })).filter(({ tasks }) => tasks.length)
  if (!groups.length) return <div className="now"><p className="none">{filtered ? 'No task fits that. Press Everyone, or search for less.' : 'No tasks yet. Write the first one below.'}</p></div>
  return (
    <div className="now">
      {groups.map(({ group, name, tasks }) => {
        const few = group === 'done' && !all ? tasks.slice(0, 3) : tasks
        return (
          <section key={group} aria-label={name}>
            <h2>{name}<b>{tasks.length}</b></h2>
            <ul>{few.map((task) => <li key={task.id}><Row task={task} group={group} /></li>)}</ul>
            {group === 'done' && tasks.length > 3 && <button type="button" className="text-key" onClick={() => setAll(!all)}>{all ? 'Show fewer' : `Show all ${tasks.length}`}</button>}
          </section>
        )
      })}
    </div>
  )
}

/** One task: its name, what happens to it right now, and the way it went. */
function Row({ task, group }: { task: Task; group: Group }) {
  const hand = useHandOver(task)
  const open = useStore((state) => state.task === task.id)
  const last = useStore((state) => (task.owner ? state.logs[task.owner]?.at(-1) : undefined))
  const paused = useStore((state) => state.paused)
  const held = useStore((state) => state.agents.find(({ id }) => id === task.owner)?.held)
  const tasks = useStore((state) => state.tasks)
  const box = useRef<HTMLDivElement>(null)
  const ask = group === 'you' ? askOf(task) : undefined
  const owner = task.owner ? anyOf(task.owner) : undefined
  const left = leftOf(task.id)
  const line = group === 'done' ? `${owner ? `${owner.name} finished it ` : 'Finished '}${task.end !== undefined ? ago(task.end) : ''}` : group === 'loose' ? task.note ?? 'Give it to somebody to start' : group === 'next' ? tasks.some((other) => other.id !== task.id && other.owner === task.owner && isWorking(other.id)) ? `${owner?.name} does something else first` : `Waits for ${owner?.name} to start` : paused || held ? 'Paused' : last?.text ?? 'Reading the task'
  return (
    <div ref={box} className="line-task" data-open={open} data-group={group} style={tint(owner?.color ?? '#fff')} tabIndex={0} role="button" aria-label={task.title} {...hand} onKeyDown={(event) => { if (event.target === event.currentTarget && /^(Enter| |Arrow(Up|Down))$/.test(event.key)) { event.preventDefault(); if (event.key.startsWith('A')) { const all = [...document.querySelectorAll<HTMLElement>('.line-task')]; all[all.indexOf(event.currentTarget) + (event.key === 'ArrowDown' ? 1 : -1)]?.focus() } else set({ task: task.id }) } }}>
      <div className="line-name">
        <b>{task.first && task.done < 1 && <Icon name="flag" size={16} />}{task.title}</b>
        {!ask && <small data-code={group === 'now' && !paused && !held}>{line}</small>}
      </div>
      <Track task={task} />
      <span className="line-left">{group === 'done' ? <small>took {long(task.trail[0]?.at ?? 0, task.end ?? minute())}</small> : group === 'loose' ? null : <><b>{Math.round(task.done * 100)}%</b><small>{left && !paused && !held ? `${left} min left` : `for ${long(task.trail.at(-1)?.at ?? 0, minute())}`}</small></>}</span>
      <span className="line-acts" data-act>
        {group !== 'done' && <Bare icon="swap" label={task.owner ? 'Hand it to somebody else' : 'Give it to somebody'} size={20} menu onClick={(event) => menuUnder(event.currentTarget, { title: task.owner ? 'Hand it to' : 'Give it to', items: giveItems(task) })} />}
        {task.owner && group !== 'done' && <Bare icon="check" label="Mark as done" size={21} onClick={() => finish(task.id)} />}
      </span>
      {ask && <div className="line-ask" data-act><p>{ask.text}</p><Answers ask={ask} onYes={() => crumble(box.current?.querySelector('.line-ask'), '#363636')} /></div>}
    </div>
  )
}

/** The way a task went, in dots: who had it, for how long, and how far the one who has it now is. */
export function Track({ task }: { task: Task }) {
  const now = minute()
  const { trail } = task
  const done = task.done >= 1
  if (!trail.length) return <span className="track" data-empty="true"><span className="leg" style={tint('#fff')}><Icon name="user" size={16} /><i className="leg-dots" /></span></span>
  const shown = trail.slice(-3)
  const spans = shown.map((step, i) => { const at = trail.length - shown.length + i; return Math.max(0.6, (trail[at + 1]?.at ?? task.end ?? now) - step.at) })
  const longest = Math.max(...spans)
  return (
    <span className="track" role="img" aria-label={`${[trail[0].by, ...trail.map(({ to }) => to)].map(nameOf).join(', then ')}. ${Math.round(task.done * 100)} percent done`}>
      {trail.length <= 3 && trail[0].by === YOU && <span className="leg leg-start" style={tint('#fff')}><Icon name="user" size={16} /></span>}
      {shown.map((step, i) => {
        const here = i === shown.length - 1 && !done && task.owner === step.to
        const agent = anyOf(step.to)
        return (
          <span key={`${step.to}${step.at}`} className="leg" data-here={here} style={{ ...tint(agent?.color ?? '#888'), flexGrow: here ? 1.5 : 0.35 + (spans[i] / longest) * 0.65 }} title={nameOf(step.to)}>
            <Icon name={agent?.icon ?? 'cpu'} size={17} />
            <i className="leg-dots"><i style={{ width: here ? `${Math.max(4, task.done * 100)}%` : '100%' }} /></i>
          </span>
        )
      })}
      {done && <span className="leg leg-start" style={tint('#fff')}><Icon name="check" size={17} /></span>}
    </span>
  )
}

/** Writes a new task, for whoever is chosen or for nobody yet. */
function Add({ to }: { to: Id | null }) {
  const [title, setTitle] = useState('')
  const [chosen, setChosen] = useState<Id | null>(to)
  useEffect(() => setChosen(to), [to])
  const agent = useStore((state) => state.agents.find(({ id }) => id === chosen))
  const add = () => {
    const text = title.trim()
    if (!text) return
    void addTask(text, below()).then((id) => { if (agent && id !== null) assign(id, agent.id) })
    setTitle('')
  }
  return (
    <form className="composer add" onSubmit={(event) => { event.preventDefault(); add() }}>
      <button type="button" className="to add-to" aria-haspopup="menu" aria-label={`For ${agent?.name ?? 'nobody yet'}. Choose somebody`} style={tint(agent?.color ?? '#a6a6a6')} onClick={(event) => { const box = event.currentTarget.getBoundingClientRect(); set({ menu: { x: box.left, y: innerHeight, title: 'Who is it for?', items: [{ label: 'Nobody yet', icon: 'user', checked: !agent, run: () => setChosen(null) }, ...get().agents.map((each) => ({ label: each.name, icon: each.icon, color: each.color, detail: each.title, checked: each.id === chosen, run: () => setChosen(each.id) }))] } }) }}><Icon name={agent?.icon ?? 'user'} size={20} /><b>{agent?.name ?? 'Nobody yet'}</b><Icon name="down" size={13} /></button>
      <input id="add" value={title} maxLength={4000} placeholder="Write a new task" aria-label="New task" autoComplete="off" onChange={(event) => setTitle(event.target.value)} />
      <Key type="submit" main={!!title.trim()} icon="plus" disabled={!title.trim()}>Add</Key>
    </form>
  )
}
