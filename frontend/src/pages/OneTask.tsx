import { useState } from 'react'
import { below, loosen, removeTask } from '../actions'
import { ago, long, minute } from '../clock'
import { go } from '../desk'
import { crumble } from '../fx'
import { Icon } from '../icons'
import { Bare } from '../parts/Bars'
import { Edge } from '../parts/Edge'
import { Key, Name, tint } from '../parts/Ui'
import { agentOf, anyOf, changeTask, nameOf, set, useStore, type Task } from '../store'
import { finish, leftOf } from '../story'
import { giveTo } from './handOver'

/** Everything about one task. On a phone it comes up over the list. */
export function OneTask({ task }: { task: Task }) {
  const agents = useStore((state) => state.agents)
  const logs = useStore((state) => (task.owner ? state.logs[task.owner] : undefined)) ?? []
  const changes = useStore((state) => state.changes)
  const talk = useStore((state) => state.talk)
  const [step, setStep] = useState('')
  const done = task.done >= 1
  const color = anyOf(task.owner ?? '')?.color ?? '#8a8a8a'
  const steps = task.steps ?? []
  const left = leftOf(task.id)
  const change = changes.find(({ by, state }) => by === task.owner && state === 'open')
  const since = task.trail.at(-1)?.at ?? 0
  const said = talk.filter((each) => each.kind === 'say' && !each.typing && (each.from === task.owner || each.to === task.owner) && (each.at ?? 0) >= since).slice(-2)
  const setSteps = (next: typeof steps) => changeTask(task.id, { steps: next })
  const close = () => set({ task: null })
  return (
    <>
      <div className="side-back" onPointerDown={close} />
      <aside className="side one-task" aria-label={task.title} style={tint(color)}>
        <div className="side-top">
          <span>{done ? 'Done' : task.owner ? <Name id={task.owner} size={18} /> : 'Not given yet'}{!done && left && <small>{left} min left</small>}</span>
          <span><Bare icon="flag" label={task.first ? 'Goes first' : 'Let it go first'} size={19} on={!!task.first} disabled={done} onClick={() => changeTask(task.id, { first: !task.first })} /><Bare icon="close" label="Close" size={20} onClick={close} /></span>
        </div>
        <label className="sr" htmlFor="task-title">Title</label>
        <textarea id="task-title" className="title-field" rows={task.title.length > 26 ? 2 : 1} value={task.title} maxLength={80} onChange={(event) => changeTask(task.id, { title: event.target.value.replace('\n', ' ') })} />
        <label className="sr" htmlFor="task-note">What it should know</label>
        <textarea id="task-note" className="note-field" rows={task.note && task.note.length > 44 ? 2 : 1} value={task.note ?? ''} placeholder="Add what it should know" maxLength={200} onChange={(event) => changeTask(task.id, { note: event.target.value })} />
        {!done && task.owner && <div className="big-far"><span className="leg-dots"><i style={{ width: `${Math.max(3, task.done * 100)}%` }} /></span><b>{Math.round(task.done * 100)}%</b></div>}

        <h2>Steps<b>{steps.filter((each) => each.done).length} of {steps.length}</b></h2>
        <ul className="todo">
          {steps.map((each, i) => (
            <li key={i} data-done={each.done}>
              <button type="button" role="checkbox" aria-checked={each.done} aria-label={each.text} onClick={() => setSteps(steps.map((old, j) => (j === i ? { ...old, done: !old.done } : old)))}><i>{each.done && <Icon name="check" size={13} />}</i><span>{each.text}</span></button>
              <Bare icon="close" label={`Take out ${each.text}`} size={15} onClick={(event) => { crumble(event.currentTarget.closest('li')); setSteps(steps.filter((_, j) => j !== i)) }} />
            </li>
          ))}
        </ul>
        <form className="todo-add" onSubmit={(event) => { event.preventDefault(); if (step.trim()) { setSteps([...steps, { text: step.trim(), done: false }]); setStep('') } }}><Icon name="plus" size={16} /><input value={step} placeholder="Add a step" aria-label="Add a step" maxLength={60} onChange={(event) => setStep(event.target.value)} /></form>

        {!done && <>
          <h2>{task.owner ? 'Hand it to' : 'Give it to'}</h2>
          <div className="hand-to">{agents.filter(({ id }) => id !== task.owner).map((agent) => <button key={agent.id} type="button" className="key" style={tint(agent.color)} onClick={() => giveTo(task, agent.id)}><Icon name={agent.icon} size={17} />{agent.name}</button>)}</div>
        </>}

        {!done && task.owner && logs.length > 0 && <>
          <h2>Right now</h2>
          <ol className="log log-few">{logs.slice(-4).map((line, i) => <li key={i}>{line.text}</li>)}</ol>
          {said.map((each) => <p key={each.id} className="said-few"><b>{nameOf(each.from)}</b> {'text' in each && each.text}</p>)}
        </>}

        {task.trail.length > 0 && <>
          <h2>Where it went</h2>
          <ol className="steps">
            {task.trail.map((each, i) => <li key={i} style={tint(anyOf(each.to)?.color ?? '#8a8a8a')}><i /><b>{nameOf(each.to)}</b><small>from {nameOf(each.by) === 'You' ? 'you' : nameOf(each.by)}, {ago(each.at)}{i < task.trail.length - 1 || done ? `, for ${long(each.at, task.trail[i + 1]?.at ?? task.end ?? minute())}` : ''}</small></li>)}
            {done && <li style={tint('#fff')}><i /><b>Done</b><small>{task.end !== undefined && ago(task.end)}</small></li>}
          </ol>
        </>}
        <div className="side-end">
          {!done && task.owner && <Key main icon="check" onClick={() => finish(task.id)}>Mark as done</Key>}
          {change && <Key icon="review" onClick={() => void go('review', { change: change.id })}>Look at the changes</Key>}
          {task.owner && !done && agentOf(task.owner) && <Key icon="undo" onClick={() => loosen(task.id, below())}>Take it back</Key>}
          <Key icon="trash" onClick={(event) => { crumble(event.currentTarget.closest('.one-task'), '#1c1c1c'); removeTask(task.id); close() }}>Delete</Key>
        </div>
      </aside>
      <Edge of="task" at="right" />
    </>
  )
}
