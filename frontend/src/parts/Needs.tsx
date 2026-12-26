/** What waits for the person: questions from agents, and changes nobody has looked at. */
import { useEffect, useRef, useState } from 'react'
import { go } from '../desk'
import { crumble } from '../fx'
import { Icon } from '../icons'
import { get, set, useStore, type Talk } from '../store'
import { Answers } from './Answers'
import { ago, minute } from '../clock'
import { link } from '../live/link'
import { Name } from './Ui'

export const openAsks = (talk: Talk[]) => talk.filter((each) => each.kind === 'ask' && !each.answer) as Extract<Talk, { kind: 'ask' }>[]
export const useNeeds = () => useStore((state) => openAsks(state.talk).length + (state.tell.change ? state.changes.filter(({ state }) => state === 'open').length : 0))

export function NeedsKey() {
  const count = useNeeds()
  const open = useStore((state) => state.needs)
  return <button type="button" className="bare needs-key" aria-label={`${count} waiting for you`} title="What waits for you" aria-expanded={open} data-some={count > 0} onClick={() => set({ needs: !open })}><Icon name="bell" size={21} />{count > 0 && <b>{count}</b>}</button>
}

/** Pops up under the bell. */
export function NeedsBox() {
  const open = useStore((state) => state.needs)
  const box = useRef<HTMLDivElement>(null)
  useEffect(() => {
    if (!open) return
    const onPress = (event: PointerEvent) => { if (!(event.target as Element).closest('.needs-box, .needs-key')) set({ needs: false }) }
    const onKey = (event: KeyboardEvent) => { if (event.key === 'Escape') set({ needs: false }) }
    addEventListener('pointerdown', onPress, true)
    addEventListener('keydown', onKey)
    box.current?.focus({ preventScroll: true })
    return () => { removeEventListener('pointerdown', onPress, true); removeEventListener('keydown', onKey) }
  }, [open])
  if (!open) return null
  return <div ref={box} className="needs-box" role="dialog" aria-label="What waits for you" tabIndex={-1}><Needs /></div>
}

export function Needs() {
  const talk = useStore((state) => state.talk)
  const changes = useStore((state) => state.changes)
  const asks = openAsks(talk)
  const open = changes.filter(({ state }) => state === 'open')
  if (!asks.length && !open.length) return <p className="none">Nothing waits for you. The agents go on by themselves.</p>
  return (
    <ul className="needs">
      {asks.map((ask) => (
        <li key={ask.id} className="need">
          <span className="need-head"><Name id={ask.from} /><small>{ago(ask.at ?? 0)}</small></span>
          <p>{ask.text}</p>
          <Answers ask={ask} onYes={(key) => crumble(key.closest('.need'))} />
        </li>
      ))}
      {open.map((change) => (
        <li key={change.id}>
          <button type="button" className="need need-change" onClick={() => void go('review', { change: change.id })}>
            <span className="need-head"><Name id={change.by} /><small>{ago(change.at)}</small></span>
            <span>{change.title}</span>
            <small>{change.files.length} {change.files.length === 1 ? 'file' : 'files'} to look at</small>
          </button>
        </li>
      ))}
    </ul>
  )
}

/** The task that was just finished, for a few seconds. */
function useFinished() {
  const task = useStore((state) => (state.page !== 'canvas' && state.page !== 'home' && state.page !== 'tasks' && state.tell.done ? state.tasks.findLast(({ done, end }) => done >= 1 && end !== undefined && minute() - end < (link.on ? 0.08 : 0.8)) : undefined))
  const [, again] = useState(0)
  useEffect(() => { if (!task) return; const timer = setTimeout(() => again((n) => n + 1), 4500); return () => clearTimeout(timer) }, [task])
  return task
}

/** On any page but the canvas, a question comes up from below. */
export function Toast() {
  const ask = useStore((state) => openAsks(state.talk).at(-1))
  // Whoever has that chat open sees it there.
  const here = useStore((state) => state.page === 'chat' && state.one === ask?.from)
  const show = useStore((state) => state.page !== 'canvas' && state.page !== 'home' && !state.needs && state.tell.ask)
  const done = useFinished()
  const trouble = useStore((state) => state.trouble)
  const away = useStore((state) => state.away)
  useEffect(() => { if (!trouble) return; const timer = setTimeout(() => set({ trouble: null }), 9000); return () => clearTimeout(timer) }, [trouble])
  if (away) return <div className="toast toast-trouble" role="alert"><p>Harnex does not answer. This goes on by itself once it runs again.</p></div>
  if (trouble) return <div className="toast toast-trouble" role="alert"><p>{trouble}</p><button type="button" className="bare" aria-label="Close" onClick={() => set({ trouble: null })}><Icon name="close" size={18} /></button></div>
  if (!ask || !show || here) return done ? <button type="button" className="toast toast-done" onClick={() => void go('tasks', { task: done.id })}><Icon name="check" size={19} /><p>{done.title}</p><small>Done</small></button> : null
  return (
    <div className="toast" role="status">
      <Name id={ask.from} /><p>{ask.text}</p>
      <Answers ask={ask} onYes={(key) => crumble(key.closest('.toast'), '#fff')} />
    </div>
  )
}
export const waiting = () => openAsks(get().talk).length
