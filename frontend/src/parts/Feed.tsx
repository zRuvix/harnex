/** One chat: what the person and an agent said, what it did in between, and what came from the others. */
import { memo, useDeferredValue, useEffect, useMemo, useRef, useState } from 'react'
import { ago, long } from '../clock'
import { YOU, type Id } from '../crew'
import { chat, go } from '../desk'
import { Icon, type IconName } from '../icons'
import { agentOf, anyOf, helpersOf, nameOf, useSame, useStore, type Helper, type Line, type Talk } from '../store'
import { Answers } from './Answers'
import { HelperRow } from './Helpers'
import { Media, seenAs } from './Look'
import { Shared } from './Picture'
import { Nine } from './Nine'
import { Copy, Words } from './Words'
import { Info, Key } from './Ui'
import { startFresh } from '../live/sync'

type Part =
  | { kind: 'talk'; key: string; at: number; talk: Talk }
  | { kind: 'said'; key: string; at: number; text: string }
  | { kind: 'steps'; key: string; at: number; lines: Line[] }
  | { kind: 'helpers'; key: string; at: number; ids: string[] }

/** Everything in the order it happened. Steps in a row are one part, and so are helpers that started together. */
function partsOf(talk: Talk[], log: Line[], helpers: { id: string; at: number }[]): Part[] {
  const all: { at: number; order: number; put: (parts: Part[]) => void }[] = []
  for (const each of talk) all.push({ at: each.at ?? 0, order: each.kind === 'say' && each.from === YOU ? 0 : 3, put: (parts) => parts.push({ kind: 'talk', key: `t${each.id}`, at: each.at ?? 0, talk: each }) })
  log.forEach((line, i) => all.push({ at: line.at, order: 1, put: (parts) => {
    const last = parts.at(-1)
    if (line.said) parts.push({ kind: 'said', key: `s${line.at}${i}`, at: line.at, text: line.text })
    else if (last?.kind === 'steps') last.lines.push(line)
    else parts.push({ kind: 'steps', key: `l${line.at}`, at: line.at, lines: [line] })
  } }))
  for (const { id, at } of helpers) all.push({ at, order: 2, put: (parts) => { const last = parts.at(-1); if (last?.kind === 'helpers') last.ids.push(id); else parts.push({ kind: 'helpers', key: `h${id}`, at, ids: [id] }) } })
  all.sort((a, b) => a.at - b.at || a.order - b.order)
  const parts: Part[] = []
  for (const { put } of all) put(parts)
  return parts
}

const NONE: Line[] = []
export function Feed({ id, slim }: { id: Id; slim?: boolean }) {
  const talk = useSame((state) => state.talk.filter(({ from, to }) => from === id || to === id))
  const log = useStore((state) => state.logs[id] ?? NONE)
  const born = useStore((state) => helpersOf(state.helpers, id).map((helper) => `${helper.id} ${helper.at}`).join('\n'))
  const busy = useStore((state) => state.mood[id] === 'work' || state.mood[id] === 'talk' || state.mood[id] === 'waking')
  const parts = useMemo(() => partsOf(talk, log, born ? born.split('\n').map((each) => { const [id, at] = each.split(' '); return { id, at: Number(at) } }) : []), [talk, log, born])
  const box = useRef<HTMLDivElement>(null)
  const inner = useRef<HTMLDivElement>(null)
  const [up, setUp] = useState(false)
  // The newest stays in sight, unless somebody reads further up.
  useEffect(() => {
    const element = box.current!
    let low = true
    const down = () => { element.scrollTop = element.scrollHeight }
    let last = 0
    // Only going up leaves the newest. A picture that arrives late makes the chat longer, and that is nobody's wish.
    const onScroll = () => { const top = element.scrollTop; if (element.scrollHeight - top - element.clientHeight < 90) low = true; else if (top < last - 1) low = false; last = top; setUp(!low) }
    element.addEventListener('scroll', onScroll, { passive: true })
    const watch = new ResizeObserver(() => { if (low) down() })
    watch.observe(inner.current!)
    watch.observe(element)
    down()
    return () => { element.removeEventListener('scroll', onScroll); watch.disconnect() }
  }, [id])
  // Whoever writes wants to see it.
  const mine = talk.findLast(({ from }) => from === YOU)?.id
  useEffect(() => { box.current!.scrollTop = box.current!.scrollHeight }, [mine])
  return (
    <div className="feed-box">
      <div ref={box} className="feed" data-slim={slim} role="log" aria-label={`The chat with ${nameOf(id)}`}>
        <div ref={inner} className="feed-in">
          {!parts.length && <Hello id={id} />}
          {parts.map((part, i) => part.kind === 'steps' ? <Steps key={part.key} lines={part.lines} live={busy && i === parts.length - 1} />
            : part.kind === 'said' ? <div key={part.key} className="said"><Words text={part.text} by={id} /></div>
            : part.kind === 'helpers' ? <Helpers key={part.key} agent={id} ids={part.ids} />
            : <One key={part.key} talk={part.talk} id={id} />)}
          <Now id={id} busy={busy} />
          <Changed id={id} busy={busy} />
        </div>
      </div>
      {up && <button type="button" className="down-key" aria-label="To the newest" title="To the newest" onClick={() => { box.current!.scrollTo({ top: box.current!.scrollHeight, behavior: 'smooth' }) }}><Icon name="down" size={18} /></button>}
    </div>
  )
}

function Hello({ id }: { id: Id }) {
  const agent = agentOf(id)
  return agent ? <div className="feed-none"><Icon name={agent.icon} size={46} /><h2>{agent.name}</h2><p>Ask for something below<Info>{agent.here ? 'It works right in your folder, and you can undo what it changes under Changes.' : 'It works in a copy of the project, and nothing changes in yours before you have looked at it.'}</Info></p></div> : null
}

/** What somebody said, gave or wants to know. */
const One = memo(function One({ talk, id }: { talk: Talk; id: Id }) {
  const { from, to } = talk
  if (talk.kind === 'note') return <p className="feed-note">{talk.text}</p>
  if (talk.kind === 'ask') return <div className="feed-ask" data-open={!talk.answer}><p>{talk.text}</p><Answers ask={talk} /></div>
  if (from === YOU) return (
    <div className="mine">
      {talk.kind === 'share' ? <Shared id={talk.file} name={talk.name} mime={talk.mime} /> : talk.kind === 'hand' ? <Slip title={talk.title} task={talk.task} /> : <p>{talk.text}</p>}
    </div>
  )
  if (to === YOU && talk.kind === 'say') return (
    <div className="theirs"><Words text={talk.text} by={from} /><footer><span>{ago(talk.at ?? 0)}</span>{talk.model && <span className="said-with">{talk.model}</span>}<Copy text={talk.text} label="Copy" /></footer></div>
  )
  // Between two agents: who it is with, and what it was.
  const other = from === id ? to : from
  return (
    <div className="across">
      <button type="button" className="across-who" disabled={!agentOf(other)} onClick={() => chat(other)}>{other === YOU ? <b>For you</b> : <>{from === id ? 'To' : 'From'}<Icon name={anyOf(other)?.icon ?? 'cpu'} size={16} /><b>{nameOf(other)}</b></>}</button>
      {talk.kind === 'hand' ? <Slip title={talk.title} task={talk.task} /> : talk.text && <Words text={talk.text} by={from === YOU ? undefined : from} />}
      {talk.kind === 'share' && <Shared id={talk.file} name={talk.name} mime={talk.mime} />}
    </div>
  )
})

const Slip = ({ title, task }: { title: string; task: number }) => <button type="button" className="slip" onClick={() => void go('tasks', { task })}><Icon name="tasks" size={17} /><span>{title}</span></button>

const KINDS: [RegExp, IconName][] = [[/^(Read|Looked|Searched|Listed|Found|Compared)/, 'review'], [/^(Changed|Wrote|Made|Deleted|Moved|Created|Edited)/, 'pen'], [/^(Ran|Started|Starting)/, 'terminal'], [/^(Opened|Clicked|Typed|Took a picture|Scrolled|Went)/, 'globe'], [/^You /, 'user']]
export const iconFor = (text: string): IconName => KINDS.find(([kind]) => kind.test(text))?.[1] ?? 'right'

/** What it did, folded away once it is through. */
const Steps = memo(function Steps({ lines, live }: { lines: Line[]; live: boolean }) {
  const [open, setOpen] = useState(false)
  const few = lines.length <= 3
  const shown = open || few ? lines : live ? lines.slice(-3) : []
  return (
    <div className="did">
      {!few && <button type="button" className="did-key" aria-expanded={open} onClick={() => setOpen(!open)}><Icon name={open ? 'down' : 'right'} size={12} />{lines.length} steps<small>{long(lines[0].at, lines.at(-1)!.at)}</small></button>}
      {shown.length > 0 && <ul>{shown.map((line, i) => <li key={`${line.at}${i}`} data-new={live && line === lines.at(-1)}><Icon name={iconFor(line.text)} size={15} /><code>{line.text}</code></li>)}</ul>}
    </div>
  )
})

function Helpers({ agent, ids }: { agent: Id; ids: string[] }) {
  const helpers = useSame((state) => helpersOf(state.helpers, agent).filter(({ id }) => ids.includes(id))) as Helper[]
  const going = helpers.filter(({ state }) => state === 'going').length
  return (
    <div className="feed-helpers">
      <p>{going ? `${going} ${going === 1 ? 'helper is' : 'helpers are'} at work` : `${helpers.length} ${helpers.length === 1 ? 'helper' : 'helpers'}`}</p>
      <ul>{helpers.map((helper) => <HelperRow key={helper.id} helper={helper} long />)}</ul>
    </div>
  )
}

/** The words as they come, and how long it has been at it. */
function Now({ id, busy }: { id: Id; busy: boolean }) {
  // They can come faster than a long text is drawn. Then some steps are left out.
  const words = useDeferredValue(useStore((state) => state.words[id]))
  const waking = useStore((state) => state.mood[id] === 'waking')
  const quiet = useStore((state) => !!state.logs[id]?.at(-1)?.text.startsWith('No word from it'))
  const from = useRef(0)
  if (!busy) from.current = 0
  else from.current ||= Date.now()
  return <>
    {words && <div className="theirs" data-live><Words text={words} by={id} /></div>}
    {busy && quiet && <div className="quiet"><p>It may still be thinking. It can also be stuck, when the connection is slow or the chat became very long.</p><Key icon="reload" onClick={() => startFresh(id)}>Start fresh</Key><small>Keeps the chat and what it changed. Then send your message again.</small></div>}
    {busy && <p className="at-it"><Nine />{waking ? 'Starting' : words ? 'Writing' : 'Working'}<Since from={from.current} /></p>}
  </>
}
function Since({ from }: { from: number }) {
  const [, again] = useState(0)
  useEffect(() => { const timer = setInterval(() => again((n) => n + 1), 1000); return () => clearInterval(timer) }, [])
  const seconds = Math.max(0, Math.round((Date.now() - from) / 1000))
  return <small>{seconds < 60 ? `${seconds} s` : `${Math.floor(seconds / 60)} min ${seconds % 60} s`}</small>
}

/** What came of it, once it is through. */
function Changed({ id, busy }: { id: Id; busy: boolean }) {
  const change = useStore((state) => state.changes.findLast(({ by, state }) => by === id && state === 'open'))
  const asks = useStore((state) => state.mood[id] === 'ask')
  if (!change || busy || asks) return null
  let more = 0
  let less = 0
  for (const { parts } of change.files) for (const { lines } of parts) for (const line of lines) { if (line[0] === '+') more++; else if (line[0] === '-') less++ }
  const seen = change.files.filter(({ path, how }) => how !== 'gone' && /picture|video/.test(seenAs(path) ?? '')).slice(0, 6)
  return <>
    {seen.length > 0 && <div className="thumbs">{seen.map(({ path }) => <Media key={`${path}${change.at}`} small path={path} by={id} />)}</div>}
    <button type="button" className="changed" onClick={() => void go('review', { change: change.id })}>
      <Icon name="review" size={19} />
      <span><b>{change.files.length} changed {change.files.length === 1 ? 'file' : 'files'}</b><small>{change.files.slice(0, 3).map(({ path }) => path.split('/').at(-1)).join(', ')}{change.files.length > 3 && ' and more'}</small></span>
      {more > 0 && <em>+{more}</em>}{less > 0 && <em data-less>−{less}</em>}
      <Icon name="right" size={14} />
    </button>
  </>
}

