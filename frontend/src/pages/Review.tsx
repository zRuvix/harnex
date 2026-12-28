import { useEffect, useMemo, useRef, useState } from 'react'
import { flushSync } from 'react-dom'
import { ago, minute } from '../clock'
import { FOUND, foundOf } from '../crew'
import type { Change, Changed, Part } from '../data/changes'
import { calm, crumble } from '../fx'
import { Icon } from '../icons'
import { Bare } from '../parts/Bars'
import { Edge } from '../parts/Edge'
import { Key, Name, Toggle, menuAt, menuUnder, tint } from '../parts/Ui'
import { agentOf, anyOf, get, nameOf, set, useStore } from '../store'
import { give, tell } from '../story'
import { ask, link } from '../live/link'
import { filesFrom, type RawChange } from '../live/shape'
import { Media, openPath } from '../parts/Look'
import { Words, plain } from '../parts/Words'
import { harnessOf } from '../data/harnesses'
import type { Harbor } from '../data/git'
import { Code, dropNotes, wordsOf } from '../parts/Code'
import { Later } from '../parts/Later'
import { Ship, ShipRow, useHarbor } from './Ship'
import { act, at as here } from '../live/sync'

const edit = (id: string, change: (old: Change) => Change) => set(({ changes }) => ({ changes: changes.map((each) => (each.id === id ? change(each) : each)) }))
const choose = (id: string, part: string, choice: Part['choice']) => edit(id, (old) => ({ ...old, files: old.files.map((file) => ({ ...file, parts: file.parts.map((each) => (each.id === part ? { ...each, choice } : each)) })) }))
const chooseAll = (id: string, choice: Part['choice']) => edit(id, (old) => ({ ...old, files: old.files.map((file) => ({ ...file, parts: file.parts.map((each) => ({ ...each, choice: each.choice ?? choice })) })) }))
const partsOf = (change: Change) => change.files.flatMap(({ parts }) => parts)
/** Lines stay the same as long as they are the same list, so each list is counted once. */
const counted = new WeakMap<string[], { '+': number; '-': number }>()
function tally({ lines }: Part) {
  let sum = counted.get(lines)
  if (!sum) { sum = { '+': 0, '-': 0 }; for (const { 0: sign } of lines) if (sign === '+' || sign === '-') sum[sign]++; counted.set(lines, sum) }
  return sum
}
const count = (change: Change, sign: '+' | '-') => partsOf(change).reduce((sum, part) => sum + tally(part)[sign], 0)

/** Reads what agents changed, and says yes or no to every part of it. */
export function Review() {
  return link.on ? <WithShip /> : <Changes />
}
function WithShip() {
  const [now, look] = useHarbor()
  return <Changes now={now} look={look} />
}
function Changes({ now, look }: { now?: Harbor | null; look?: () => Promise<unknown> }) {
  const changes = useStore((state) => state.changes)
  const wanted = useStore((state) => state.change)
  const keepAll = useStore((state) => state.keepAll)
  const [reads, setReads] = useState(innerWidth > 900 || !!wanted)
  const open = changes.filter(({ state }) => state === 'open')
  const past = changes.filter(({ state }) => state !== 'open')
  const git = !!now?.git
  const picked = changes.find(({ id }) => id === wanted)
  // When nothing waits any more, what was kept goes on from here.
  const ships = git && (wanted === 'ship' || (!picked && !open.length))
  const change = picked ?? open[0] ?? past[0]
  const show = (id: string) => { set({ change: id }); setReads(true) }
  if (!change && !ships) return <div className="page scroll"><h1>Review</h1><p className="none">{keepAll ? 'Nothing yet. What agents change is kept by itself and shows up here.' : 'Nothing to look at. What agents change shows up here before it stays.'}</p><KeepAll /></div>
  return (
    <div className="page review" data-reads={reads}>
      <nav className="chats" aria-label="Changes">
        {git && <ShipRow now={now} on={ships} onOpen={() => show('ship')} />}
        <KeepAll />
        <h2>To look at</h2>
        {open.map((each) => <Row key={each.id} change={each} on={!ships && each.id === change?.id} onOpen={show} />)}
        {!open.length && <p className="none">{keepAll ? 'What agents change is kept by itself.' : 'You have seen everything.'}</p>}
        {past.length > 0 && <h2>Seen</h2>}
        {past.map((each) => <Row key={each.id} change={each} on={!ships && each.id === change?.id} onOpen={show} />)}
      </nav>
      <Edge of="changes" at="left" />
      {ships ? <Ship now={now} look={look!} onBack={() => setReads(false)} /> : <Reading key={change.id} change={change} onBack={() => setReads(false)} />}
    </div>
  )
}

/** For who does not want to press the same key every time. */
function KeepAll() {
  const on = useStore((state) => state.keepAll)
  if (!link.on) return null
  return <div className="keep-all" title="Counts from the next time an agent is done. What it has waiting here is kept with it."><span>Keep everything by itself</span><Toggle on={on} label="Keep everything by itself" onChange={(keepAll) => set({ keepAll })} /></div>
}

function Row({ change, on, onOpen }: { change: Change; on: boolean; onOpen: (id: string) => void }) {
  return (
    <button type="button" className="chat chat-tall" aria-pressed={on} onClick={() => onOpen(change.id)} onContextMenu={(event) => menuAt(event, { title: change.title, items: [{ label: 'Look at it', icon: 'review', run: () => onOpen(change.id) }, { label: 'Keep all of it', icon: 'check', disabled: change.state !== 'open', run: () => keep(change) }, ...(canTurn(change) ? [{ label: change.state === 'kept' ? 'Undo keep' : 'Keep it again', icon: change.state === 'kept' ? 'undo' as const : 'check' as const, run: () => void turn(change) }] : [])] })}>
      <span><b>{change.title}</b><small><Name id={change.by} size={15} />{change.state === 'open' ? ago(change.at) : SEEN[change.state]}</small></span>
      {change.files.length > 0 && <span className="plus-minus"><i>+{count(change, '+')}</i><s>-{count(change, '-')}</s></span>}
    </button>
  )
}

const SEEN = { kept: 'Kept', back: 'You sent it back', undone: 'You undid it', dropped: 'Another one was better' }
/** What was kept can go out of the folder again, and what was undone can come back. */
const canTurn = ({ state, wrote }: Change) => (state === 'kept' || state === 'undone') && !!wrote?.length
async function turn(change: Change) {
  const kept = change.state === 'kept'
  if (link.on && !await act('POST', here(`/changes/${change.id}`), { do: kept ? 'undo' : 'again' })) return
  edit(change.id, (old) => ({ ...old, state: kept ? 'undone' : 'kept' }))
}

/** To the next one that is still open. */
const goOn = (id: string, ends: ReturnType<typeof triesOf> = []) => { const next = get().changes.find((each) => each.state === 'open' && each.id !== id && !ends.some((tried) => tried.change?.id === each.id)); set({ change: next?.id ?? null }) }
/** All that came out of the same race and can still be chosen from, this one too. */
const triesOf = (change: Change) => {
  const { agents, changes } = get()
  const race = change.state === 'open' && agents.find(({ id }) => id === change.by)?.race
  return race ? agents.filter((agent) => agent.race === race).map((agent) => ({ agent, change: changes.findLast(({ by, state }) => by === agent.id && state === 'open') })) : []
}
function keep(change: Change) {
  const tries = triesOf(change)
  const best = tries.length > 1
  if (link.on) {
    const undo = partsOf(change).filter(({ choice }) => choice === 'undo').map(({ id }) => id)
    // It shows as kept once it is in the folder. Somebody may have changed the same lines there.
    void act('POST', here(`/changes/${change.id}`), { do: 'keep', undo, best }).then((done) => { if (done) { chooseAll(change.id, 'keep'); edit(change.id, (old) => ({ ...old, state: 'kept' })); goOn(change.id, tries) } })
    return
  }
  chooseAll(change.id, 'keep')
  edit(change.id, (old) => ({ ...old, state: 'kept', wrote: old.files.filter(({ parts }) => parts.some(({ choice }) => choice !== 'undo')) }))
  if (best) {
    const race = agentOf(change.by)?.race
    set(({ agents, changes }) => ({ changes: changes.map((each) => (each.state === 'open' && agents.find(({ id }) => id === each.by)?.race === race ? { ...each, state: 'dropped' as const, files: [] } : each)), agents: agents.map((agent) => (agent.race === race ? { ...agent, race: undefined } : agent)) }))
  }
  const undone = partsOf(get().changes.find(({ id }) => id === change.id)!).filter(({ choice }) => choice === 'undo')
  if (agentOf(change.by)) void tell(change.by, undone.length ? `I kept "${change.title}", but not this: ${undone.map(({ about }) => about.toLowerCase()).join(', ')}.` : `I kept "${change.title}". Thanks.`)
  goOn(change.id, tries)
}

/** What an agent said about it, in one piece. Its lists were put into one line. */
const whyOf = (why: string) => plain(why).replace(/: - /g, ': ').replace(/ - (?=\p{Lu})/gu, ', ')

function Reading({ change: raw, onBack }: { change: Change; onBack: () => void }) {
  // What was decided already comes without its lines, so they are fetched to be read again.
  const [later, setLater] = useState<Changed[] | null>(null)
  const past = link.on && !raw.files.length && !!raw.wrote?.length
  useEffect(() => {
    if (!past) return
    let on = true
    ask<RawChange['files']>('GET', here(`/changes/${raw.id}`)).then((files) => { if (on) setLater(filesFrom(files)) }, () => {})
    return () => { on = false }
  }, [past, raw.id])
  const change = past && later ? { ...raw, files: later } : raw
  const parts = partsOf(change)
  const places = new Map(parts.map((part, i) => [part, i]))
  const [at, setAt] = useState(0)
  const [note, setNote] = useState<string | null>(null)
  const box = useRef<HTMLDivElement>(null)
  const open = change.state === 'open'
  const notes = useStore((state) => state.notes[change.id])
  const count = notes?.length ?? 0
  // It went on working meanwhile, and these lines are not there any more.
  const lost = notes?.filter((each) => !parts.some(({ id }) => id === each.part)) ?? []
  const left = parts.filter(({ choice }) => !choice).length
  const now = parts[Math.min(at, parts.length - 1)]
  // Those around it are there before it scrolls. Otherwise they push it away when they get their real height.
  const see = (index: number) => { const next = Math.min(parts.length - 1, Math.max(0, index)); flushSync(() => setAt(next)); box.current?.querySelector(`[data-part="${parts[next].id}"]`)?.scrollIntoView({ block: 'nearest' }) }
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
    const text = [note?.trim(), count > 0 && wordsOf(notes)].filter(Boolean).join('\n\n')
    if (!text) return
    edit(change.id, (old) => ({ ...old, state: 'back' }))
    if (link.on) void act('POST', here(`/changes/${change.id}`), { do: 'back', text })
    else if (agentOf(change.by)) void give(change.by, text)
    setNote(null)
    dropNotes(change.id)
    goOn(change.id)
  }
  return (
    <section className="reading diff" style={tint(anyOf(change.by)?.color ?? '#fff')}>
      <header>
        <Bare icon="back" label="All changes" size={20} onClick={onBack} />
        <div><h1>{change.title}</h1><p>{whyOf(change.why)}</p>
          <p className="checks"><Name id={change.by} size={16} />{change.checks.map(({ name, ok }) => <span key={name} data-ok={ok}><Icon name={ok ? 'check' : 'close'} size={15} />{name}</span>)}</p></div>
      </header>
      <Tries change={change} />
      {open && <SecondLook change={change} onUse={(text) => setNote(text)} />}
      <div className="diff-body">
        <div className="files" ref={box}>
          {lost.length > 0 && <div className="notes-lost"><b>Your notes on lines that are different now</b>{lost.map((each) => <p key={each.id}><small>{each.path}, {each.place}</small>{each.text}</p>)}</div>}
          {/* The lines are only there as long as there is something to decide. */}
          {!change.files.length && change.wrote?.map(({ path }) => <article key={path}><h2><Icon name="file" size={17} />{path}</h2></article>)}
          {change.files.map((file) => (
            <article key={file.path}>
              <h2><Icon name={file.how === 'gone' ? 'trash' : 'file'} size={17} />{link.on && file.how !== 'gone' ? <button type="button" className="to-file" title="Open it in Files" onClick={() => openPath(file.path, open ? change.by : undefined)}>{file.path}</button> : file.path}{file.how === 'new' ? <small>New</small> : file.how === 'gone' ? <small>Goes away</small> : null}</h2>
              {file.parts.map((part) => {
                const index = places.get(part)!
                return (
                  <Later key={part.id} first={index < 8 || Math.abs(index - at) < 12} stays height={`${Math.min(part.lines.length, 300) * 21 + 70}px`} className="part" data-part={part.id} data-now={open && part.id === now?.id} data-choice={part.choice} onClick={() => setAt(index)}
                    onContextMenu={(event) => menuAt(event, { title: part.about, items: [{ label: 'Keep it', icon: 'check', keys: 'Y', disabled: !open, checked: part.choice === 'keep', run: () => decide(part, 'keep') }, { label: 'Undo it', icon: 'undo', keys: 'X', disabled: !open, checked: part.choice === 'undo', run: () => decide(part, 'undo') }, { label: 'Ask about it', icon: 'chat', run: () => setNote(`About "${part.about.toLowerCase()}": `) }] })}>{() => <>
                    <div className="part-head-row"><b>{part.about}</b>
                      {open ? <span className="keys"><Key icon="check" on={part.choice === 'keep'} onClick={() => decide(part, 'keep')}>Keep</Key><Key icon="undo" on={part.choice === 'undo'} onClick={() => decide(part, 'undo')}>Undo</Key></span> : part.choice && <small>{part.choice === 'keep' ? 'Kept' : 'Undone'}</small>}</div>
                    {part.choice !== 'undo' && file.binary && file.how !== 'gone' && <Media key={change.at} path={file.path} by={open ? change.by : undefined} />}
                    {part.choice !== 'undo' && part.lines.length > 0 && <Code part={part} path={file.path} change={open ? change.id : undefined} />}
                  </>}</Later>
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
            <small>{triesOf(change).length > 1 ? 'Keep one, and what the others made of it goes. Their chats stay.' : left ? `${left} of ${parts.length} ${parts.length === 1 ? 'part' : 'parts'} left. J and K move, Y keeps, X undoes. Press + beside a line to write something to it.` : 'You went through every part.'}</small>
            {!change.look && !change.looking && <Key icon="eye" onClick={(event) => askForLook(event.currentTarget, change)}>Second look</Key>}<Key icon="undo" onClick={() => setNote('')}>Send back</Key>{count > 0 && <Key main icon="send" onClick={back}>{count === 1 ? 'Send your note' : `Send ${count} notes`}</Key>}<Key main={!count} icon="check" onClick={() => keep(change)}>{triesOf(change).length > 1 ? 'Keep this one' : left === parts.length ? 'Keep everything' : left ? 'Keep the rest' : 'Finish'}</Key>
          </> : <form onSubmit={(event) => { event.preventDefault(); back() }}><textarea className="field small" rows={note.includes('\n') ? 5 : 1} autoFocus value={note} maxLength={12000} placeholder={`What should ${nameOf(change.by)} change?`} aria-label="What should change?" onChange={(event) => setNote(event.target.value)} onKeyDown={(event) => { if (event.key === 'Escape') setNote(null); else if (event.key === 'Enter' && !event.shiftKey) { event.preventDefault(); back() } }} /><Key onClick={() => setNote(null)}>Not now</Key><Key type="submit" main icon="send" disabled={!note.trim()}>Send back</Key></form>}
        </footer>
      )}
      {canTurn(change) && <Turn change={change} />}
    </section>
  )
}

/** What each of a race made of the same task, side by side. */
function Tries({ change }: { change: Change }) {
  const mood = useStore((state) => state.mood)
  useStore((state) => state.agents)
  const tries = triesOf(change)
  if (tries.length < 2) return null
  return (
    <div className="tries" role="group" aria-label="All tries">
      {tries.map(({ agent, change: made }) => {
        const works = ['work', 'talk', 'waking', 'ask'].includes(mood[agent.id] ?? '')
        const bad = made?.checks.filter(({ ok }) => !ok).length
        return (
          <button key={agent.id} type="button" aria-pressed={made?.id === change.id} disabled={!made} onClick={() => made && set({ change: made.id })}>
            <span><Icon name={agent.icon} size={18} /><b>{agent.name}</b>{made && <span className="plus-minus"><i>+{count(made, '+')}</i><s>-{count(made, '-')}</s></span>}</span>
            <small>{works ? 'Still at it' : !made ? 'Changed nothing' : [agent.runsOn, made.checks.length > 0 && (bad ? `${bad} ${bad === 1 ? 'check fails' : 'checks fail'}` : 'checks pass'), made.look && (made.look.fine ? 'looks fine' : 'has problems')].filter(Boolean).join(', ')}</small>
          </button>
        )
      })}
    </div>
  )
}

/** Another program reads it before the person decides. Two that think differently miss different things. */
function askForLook(at: Element, change: Change) {
  const by = agentOf(change.by)?.app
  const look = (app: string, options: Record<string, string> = {}) => {
    if (link.on) { void act('POST', here(`/changes/${change.id}/look`), { app, options }); return }
    const { app: name, icon } = foundOf(app)!
    edit(change.id, (old) => ({ ...old, looking: name }))
    setTimeout(() => edit(change.id, (old) => ({ ...old, looking: undefined, look: { by: name, icon, fine: true, text: 'I followed every changed line to where it is used, and nothing breaks.', at: minute() } })), 2400)
  }
  // Those that did not write it come first.
  const all = FOUND.filter(({ missing }) => !missing).sort((a, b) => Number(a.id === by) - Number(b.id === by))
  menuUnder(at, { title: 'Who should read it', items: all.map(({ id, app, icon }) => {
    const model = harnessOf(id)?.seen?.options.find(({ kind, choices }) => kind === 'model' && choices.length > 1)
    return { label: app, icon, detail: id === by ? 'Wrote it' : undefined, ...(model ? { sub: model.choices.map((choice) => ({ label: choice.name, detail: choice.about, run: () => look(id, { [model.id]: choice.value }) })) } : { run: () => look(id) }) }
  }) })
}
function SecondLook({ change, onUse }: { change: Change; onUse: (text: string) => void }) {
  const { look, looking } = change
  if (looking) return <div className="second-look" role="status"><p><Icon name="eye" size={18} /><b>{looking} is reading it</b></p></div>
  if (!look) return null
  return (
    <div className="second-look" data-fine={look.fine}>
      <p><Icon name={look.fine ? 'check' : 'alert'} size={18} /><b>{look.by} {look.fine ? 'found nothing wrong' : 'found something'}</b><small>{ago(look.at)}</small>
        <span>{!look.fine && <Key icon="send" onClick={() => onUse(look.text)}>Let it fix this</Key>}<Key icon="eye" onClick={(event) => askForLook(event.currentTarget, change)}>Ask another</Key></span></p>
      {look.text && <div className="second-words"><Words text={look.text} /></div>}
    </div>
  )
}

/** Under what was kept: a way back. */
function Turn({ change }: { change: Change }) {
  const [busy, setBusy] = useState(false)
  const kept = change.state === 'kept'
  const press = () => { setBusy(true); void turn(change).finally(() => setBusy(false)) }
  return (
    <footer>
      <small>{kept ? 'It is in your project. Undo takes it out again, and leaves alone what changed since then.' : 'It is not in your project any more.'}</small>
      <Key icon={kept ? 'undo' : 'check'} disabled={busy} onClick={press}>{kept ? 'Undo keep' : 'Keep it again'}</Key>
    </footer>
  )
}

/** The files as dots: a dot for every few lines, lit where something changed. However long the files are, all of them fit. */
const ROWS = 160
function FileMap({ change, now, onGo }: { change: Change; now?: string; onGo: (id: string) => void }) {
  const files = useMemo(() => {
    const step = Math.max(3, Math.ceil(change.files.reduce((sum, { size }) => sum + size, 0) / ROWS))
    return change.files.map((file) => {
      const rows = Array.from<unknown, Part[]>({ length: Math.ceil(file.size / step) }, () => [])
      for (const part of file.parts) for (let i = Math.floor(part.at / step), to = Math.min(rows.length - 1, Math.floor((part.at + part.lines.length) / step)); i <= to; i++) rows[i].push(part)
      return { ...file, rows }
    })
  }, [change.files])
  return (
    <div className="file-map" aria-hidden="true">
      {files.map((file) => (
        <div key={file.path}>
          {file.rows.map((here, i) => {
            const part = here.find(({ id }) => id === now) ?? here[0]
            const wide = 3 + ((i * 7 + file.size) % 5)
            const minus = here.some((each) => tally(each)['-'])
            return <span key={i} onClick={() => part && onGo(part.id)} data-part={!!part} data-now={!!part && part.id === now} data-gone={part?.choice === 'undo'}>{Array.from({ length: wide }, (_, j) => <i key={j} data-lit={part ? (minus && j === wide - 1 ? '-' : '+') : undefined} />)}</span>
          })}
        </div>
      ))}
    </div>
  )
}
