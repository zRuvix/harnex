import { useEffect, useRef, useState } from 'react'
import { ago } from '../clock'
import type { Change, Part } from '../data/changes'
import { calm, crumble } from '../fx'
import { Icon } from '../icons'
import { Bare } from '../parts/Bars'
import { Key, Name, menuAt, tint } from '../parts/Ui'
import { agentOf, anyOf, get, nameOf, set, useStore } from '../store'
import { give, tell } from '../story'
import { link } from '../live/link'
import { act, at as here } from '../live/sync'

const edit = (id: string, change: (old: Change) => Change) => set(({ changes }) => ({ changes: changes.map((each) => (each.id === id ? change(each) : each)) }))
const choose = (id: string, part: string, choice: Part['choice']) => edit(id, (old) => ({ ...old, files: old.files.map((file) => ({ ...file, parts: file.parts.map((each) => (each.id === part ? { ...each, choice } : each)) })) }))
const chooseAll = (id: string, choice: Part['choice']) => edit(id, (old) => ({ ...old, files: old.files.map((file) => ({ ...file, parts: file.parts.map((each) => ({ ...each, choice: each.choice ?? choice })) })) }))
const partsOf = (change: Change) => change.files.flatMap(({ parts }) => parts)
const count = (change: Change, sign: string) => partsOf(change).reduce((sum, { lines }) => sum + lines.filter((line) => line.startsWith(sign)).length, 0)

/** Reads what agents changed, and says yes or no to every part of it. */
export function Review() {
  const changes = useStore((state) => state.changes)
  const wanted = useStore((state) => state.change)
  const [reads, setReads] = useState(innerWidth > 900 || !!wanted)
  const open = changes.filter(({ state }) => state === 'open')
  const past = changes.filter(({ state }) => state !== 'open')
  const change = changes.find(({ id }) => id === wanted) ?? open[0] ?? past[0]
  const show = (id: string) => { set({ change: id }); setReads(true) }
  if (!change) return <div className="page scroll"><h1>Review</h1><p className="none">Nothing to look at. What agents change shows up here before it stays.</p></div>
  return (
    <div className="page review" data-reads={reads}>
      <nav className="chats" aria-label="Changes">
        <h2>To look at</h2>
        {open.map((each) => <Row key={each.id} change={each} on={each.id === change.id} onOpen={show} />)}
        {!open.length && <p className="none">You have seen everything.</p>}
        {past.length > 0 && <h2>Seen</h2>}
        {past.map((each) => <Row key={each.id} change={each} on={each.id === change.id} onOpen={show} />)}
      </nav>
      <Reading key={change.id} change={change} onBack={() => setReads(false)} />
    </div>
  )
}

function Row({ change, on, onOpen }: { change: Change; on: boolean; onOpen: (id: string) => void }) {
  return (
    <button type="button" className="chat chat-tall" aria-pressed={on} onClick={() => onOpen(change.id)} onContextMenu={(event) => menuAt(event, { title: change.title, items: [{ label: 'Look at it', icon: 'review', run: () => onOpen(change.id) }, { label: 'Keep all of it', icon: 'check', disabled: change.state !== 'open', run: () => keep(change) }] })}>
      <span><b>{change.title}</b><small><Name id={change.by} size={15} />{change.state === 'open' ? ago(change.at) : change.state === 'kept' ? 'You kept it' : 'You sent it back'}</small></span>
      <span className="plus-minus"><i>+{count(change, '+')}</i><s>-{count(change, '-')}</s></span>
    </button>
  )
}

/** To the next one that is still open. */
const goOn = (id: string) => { const next = get().changes.find((each) => each.state === 'open' && each.id !== id); if (next) set({ change: next.id }) }
function keep(change: Change) {
  if (link.on) {
    const undo = partsOf(change).filter(({ choice }) => choice === 'undo').map(({ id }) => id)
    // It shows as kept once it is in the folder. Somebody may have changed the same lines there.
    void act('POST', here(`/changes/${change.id}`), { do: 'keep', undo }).then((done) => { if (done) { chooseAll(change.id, 'keep'); edit(change.id, (old) => ({ ...old, state: 'kept' })); goOn(change.id) } })
    return
  }
  chooseAll(change.id, 'keep')
  edit(change.id, (old) => ({ ...old, state: 'kept' }))
  const undone = partsOf(get().changes.find(({ id }) => id === change.id)!).filter(({ choice }) => choice === 'undo')
  if (agentOf(change.by)) void tell(change.by, undone.length ? `I kept "${change.title}", but not this: ${undone.map(({ about }) => about.toLowerCase()).join(', ')}.` : `I kept "${change.title}". Thanks.`)
  goOn(change.id)
}

function Reading({ change, onBack }: { change: Change; onBack: () => void }) {
  const parts = partsOf(change)
  const [at, setAt] = useState(0)
  const [note, setNote] = useState<string | null>(null)
  const box = useRef<HTMLDivElement>(null)
  const open = change.state === 'open'
  const left = parts.filter(({ choice }) => !choice).length
  const now = parts[Math.min(at, parts.length - 1)]
  const see = (index: number) => { const next = Math.min(parts.length - 1, Math.max(0, index)); setAt(next); box.current?.querySelector(`[data-part="${parts[next].id}"]`)?.scrollIntoView({ block: 'nearest' }) }
  const decide = (part: Part, choice: 'keep' | 'undo') => {
    if (choice === 'undo') crumble(box.current?.querySelector(`[data-part="${part.id}"] .code`), '#3a3a3a')
    choose(change.id, part.id, part.choice === choice ? undefined : choice)
    const next = parts.findIndex((each, i) => i > parts.indexOf(part) && !each.choice)
    // What falls apart keeps its place until it is gone.
    if (next >= 0 && part.choice !== choice) { setAt(next); setTimeout(() => see(next), choice === 'undo' && !calm() ? 380 : 0) }
  }
  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      if ((event.target as Element).closest?.('input, textarea, .menu, .find') || event.ctrlKey || event.metaKey || event.altKey || get().find || get().menu) return
      const key = event.key.toLowerCase()
      if (key === 'j' || key === 'arrowdown') see(at + 1)
      else if (key === 'k' || key === 'arrowup') see(at - 1)
      else if (key === 'y' && open) decide(now, 'keep')
      else if (key === 'x' && open) decide(now, 'undo')
      else return
      event.preventDefault()
    }
    addEventListener('keydown', onKey)
    return () => removeEventListener('keydown', onKey)
  })
  const back = () => {
    const text = note?.trim()
    if (!text) return
    edit(change.id, (old) => ({ ...old, state: 'back' }))
    if (link.on) void act('POST', here(`/changes/${change.id}`), { do: 'back', text })
    else if (agentOf(change.by)) void give(change.by, text)
    setNote(null)
    goOn(change.id)
  }
  return (
    <section className="reading diff" style={tint(anyOf(change.by)?.color ?? '#fff')}>
      <header>
        <Bare icon="back" label="All changes" size={20} onClick={onBack} />
        <div><h1>{change.title}</h1><p>{change.why}</p>
          <p className="checks"><Name id={change.by} size={16} />{change.checks.map(({ name, ok }) => <span key={name} data-ok={ok}><Icon name={ok ? 'check' : 'close'} size={15} />{name}</span>)}</p></div>
      </header>
      <div className="diff-body">
        <div className="files" ref={box}>
          {change.files.map((file) => (
            <article key={file.path}>
              <h2><Icon name={file.how === 'gone' ? 'trash' : 'file'} size={17} />{file.path}{file.how === 'new' ? <small>New</small> : file.how === 'gone' ? <small>Goes away</small> : null}</h2>
              {file.parts.map((part) => {
                const index = parts.indexOf(part)
                return (
                  <div key={part.id} className="part" data-part={part.id} data-now={open && part.id === now?.id} data-choice={part.choice} onClick={() => setAt(index)}
                    onContextMenu={(event) => menuAt(event, { title: part.about, items: [{ label: 'Keep it', icon: 'check', keys: 'Y', disabled: !open, checked: part.choice === 'keep', run: () => decide(part, 'keep') }, { label: 'Undo it', icon: 'undo', keys: 'X', disabled: !open, checked: part.choice === 'undo', run: () => decide(part, 'undo') }, { label: 'Ask about it', icon: 'chat', run: () => setNote(`About "${part.about.toLowerCase()}": `) }] })}>
                    <div className="part-head-row"><b>{part.about}</b>
                      {open ? <span className="keys"><Key icon="check" on={part.choice === 'keep'} onClick={() => decide(part, 'keep')}>Keep</Key><Key icon="undo" on={part.choice === 'undo'} onClick={() => decide(part, 'undo')}>Undo</Key></span> : part.choice && <small>{part.choice === 'keep' ? 'Kept' : 'Undone'}</small>}</div>
                    {part.choice !== 'undo' && part.lines.length > 0 && <Code part={part} />}
                  </div>
                )
              })}
            </article>
          ))}
        </div>
        <FileMap change={change} now={now?.id} onGo={(id) => see(parts.findIndex((part) => part.id === id))} />
      </div>
      {open && (
        <footer>
          {note === null ? <>
            <small>{left ? `${left} of ${parts.length} ${parts.length === 1 ? 'part' : 'parts'} left. J and K move, Y keeps, X undoes.` : 'You went through every part.'}</small>
            <Key icon="undo" onClick={() => setNote('')}>Send back</Key><Key main icon="check" onClick={() => keep(change)}>{left === parts.length ? 'Keep everything' : left ? 'Keep the rest' : 'Finish'}</Key>
          </> : <form onSubmit={(event) => { event.preventDefault(); back() }}><input className="field small" autoFocus value={note} maxLength={4000} placeholder={`What should ${nameOf(change.by)} change?`} aria-label="What should change?" onChange={(event) => setNote(event.target.value)} onKeyDown={(event) => { if (event.key === 'Escape') setNote(null) }} /><Key onClick={() => setNote(null)}>Not now</Key><Key type="submit" main icon="send" disabled={!note.trim()}>Send back</Key></form>}
        </footer>
      )}
    </section>
  )
}

function Code({ part }: { part: Part }) {
  let line = part.at
  return <pre className="code"><code>{part.lines.map((text, i) => { const sign = text[0]; const number = sign === '-' ? '' : line++; return <span key={i} data-sign={sign}><i>{number}</i><u>{sign.trim()}</u>{text.slice(1) || ' '}</span> })}</code></pre>
}

/** The files as dots: a dot for every line, lit where something changed. */
function FileMap({ change, now, onGo }: { change: Change; now?: string; onGo: (id: string) => void }) {
  return (
    <div className="file-map" aria-hidden="true">
      {change.files.map((file) => (
        <div key={file.path}>
          {Array.from({ length: Math.ceil(file.size / 3) }, (_, i) => {
            const part = file.parts.find(({ at, lines }) => i >= Math.floor(at / 3) && i <= Math.floor((at + lines.length) / 3))
            const wide = 3 + ((i * 7 + file.size) % 5)
            const minus = part ? part.lines.filter((line) => line[0] === '-').length : 0
            return <span key={i} onClick={() => part && onGo(part.id)} data-part={!!part} data-now={!!part && part.id === now} data-gone={part?.choice === 'undo'}>{Array.from({ length: wide }, (_, j) => <i key={j} data-lit={part ? (minus && j === wide - 1 ? '-' : '+') : undefined} />)}</span>
          })}
        </div>
      ))}
    </div>
  )
}
