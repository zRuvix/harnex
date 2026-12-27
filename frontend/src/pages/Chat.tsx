import { useEffect, useState } from 'react'
import { minute } from '../clock'
import type { Id } from '../crew'
import { go } from '../desk'
import { Icon } from '../icons'
import { nodeItems } from '../menus'
import { Bare } from '../parts/Bars'
import { Composer } from '../parts/Compose'
import { Details } from '../parts/Details'
import { Feed } from '../parts/Feed'
import { Shared } from '../parts/Picture'
import { Logos } from '../parts/Side'
import { Edge } from '../parts/Edge'
import { Name, menuAt, menuUnder, moodName, tint } from '../parts/Ui'
import { Words } from '../parts/Words'
import { changeAgent, nameOf, set, useSame, useStore } from '../store'
import { Start } from './Start'

export function Chat() {
  const one = useStore((state) => (state.agents.some(({ id }) => id === state.one) ? state.one : state.agents[0]?.id))
  const side = useStore((state) => state.side)
  if (!one) return <Start />
  return (
    <div className="page chat-page" data-side={side}>
      <ChatIn id={one} head />
      {side && <><Details id={one} /><Edge of="details" at="right" /></>}
    </div>
  )
}

/** The chat itself. The same one is on its page and beside the canvas. */
export function ChatIn({ id, head, slim }: { id: Id; head?: boolean; slim?: boolean }) {
  // What comes in while it is open counts as read.
  useEffect(() => () => set(({ seen }) => ({ seen: { ...seen, [id]: minute() } })), [id])
  return (
    <section className="chat-main" data-slim={slim}>
      {head && <Head id={id} />}
      <Feed id={id} slim={slim} />
      <div className="chat-foot"><OnTop id={id} /><Composer id={id} focus={!slim} /></div>
    </section>
  )
}

export function Head({ id }: { id: Id }) {
  const agent = useStore((state) => state.agents.find((each) => each.id === id))
  const mood = useStore((state) => state.mood[id])
  const paused = useStore((state) => state.paused)
  const [naming, setNaming] = useState(false)
  if (!agent) return null
  return (
    <header className="chat-head" onContextMenu={(event) => menuAt(event, nodeItems(id))}>
      <Icon name={agent.icon} size={24} />
      {naming ? <input className="naming" autoFocus aria-label="What it is about" defaultValue={agent.title ?? ''} maxLength={90} onFocus={(event) => event.target.select()} onBlur={(event) => { changeAgent(id, { title: event.target.value.trim() || undefined }); setNaming(false) }} onKeyDown={(event) => { if (event.key === 'Enter') event.currentTarget.blur(); if (event.key === 'Escape') { event.currentTarget.value = agent.title ?? ''; event.currentTarget.blur() } }} />
        : <button type="button" className="chat-title" title="Change what it is about" onClick={() => setNaming(true)}><b>{agent.title ?? 'New chat'}</b><small>{agent.name}</small></button>}
      <span className="chat-mood" data-ask={mood === 'ask'} style={tint(agent.color)}>{moodName(agent, mood, paused)}</span>
      <Bare icon="more" label="More" menu size={20} onClick={(event) => menuUnder(event.currentTarget, nodeItems(id))} />
    </header>
  )
}

/** Over the field: the step it is on, and the page it has open. */
function OnTop({ id }: { id: Id }) {
  const plan = useStore((state) => state.plans[id])
  const busy = useStore((state) => state.mood[id] === 'work' || state.mood[id] === 'ask')
  const tab = useStore((state) => state.tabs.find(({ owner, busy, taken }) => owner === id && (busy || taken)))
  const agent = useStore((state) => state.agents.find((each) => each.id === id))
  const [open, setOpen] = useState(false)
  const step = plan?.find(({ done }) => !done)
  if (!(busy && step) && !tab) return null
  return (
    <div className="on-top">
      {busy && step && <div className="on-plan" data-open={open}>
        <button type="button" aria-expanded={open} onClick={() => setOpen(!open)}><b>{plan.filter(({ done }) => done).length + 1} of {plan.length}</b><span>{step.text}</span><Icon name={open ? 'down' : 'right'} size={12} /></button>
        {open && <ol className="plan">{plan.map((each, i) => <li key={i} data-done={each.done} data-next={each === step}>{each.done ? <Icon name="check" size={15} /> : <i />}<span>{each.text}</span></li>)}</ol>}
      </div>}
      {tab && <button type="button" className="on-page" style={tint(agent?.color ?? '#fff')} onClick={() => void go('browser', { watched: id })}><Icon name="globe" size={17} /><span>{tab.taken ? 'You have the mouse in' : `${agent?.name} is using`} {tab.title || tab.url}</span><b>Watch</b></button>}
    </div>
  )
}

/** The chat of whoever is picked, beside the canvas. */
export function Panel() {
  const one = useStore((state) => (state.agents.some(({ id }) => id === state.one) ? state.one : state.agents[0]?.id))
  const pair = useStore((state) => state.pair)
  return (
    <aside className="panel" aria-label="Chat">
      {pair ? <Between pair={pair} /> : one ? <ChatIn key={one} id={one} head slim /> : <p className="none">Connect an agent, and its chat is here.</p>}
    </aside>
  )
}

/** Only what went over one wire. */
function Between({ pair }: { pair: [Id, Id] }) {
  const talk = useSame((state) => state.talk.filter(({ from, to }) => pair.includes(from) && pair.includes(to)))
  return (
    <section className="chat-main" data-slim>
      <header className="chat-head"><Logos ids={pair} size={22} /><span className="chat-title"><b>{nameOf(pair[0])} and {nameOf(pair[1])}</b><small>What they gave each other</small></span><Bare icon="close" label="Back to the chat" size={20} onClick={() => set({ pair: null, wire: null })} /></header>
      <ol className="between">
        {talk.map((each) => <li key={each.id}>{each.kind === 'note' ? <p className="feed-note">{each.text}</p> : <><Name id={each.from} />{each.kind === 'share' ? <>{each.text && <Words text={each.text} by={each.from} />}<Shared id={each.file} name={each.name} mime={each.mime} /></> : each.kind === 'hand' ? <p>{each.title}</p> : <Words text={each.text} by={each.from} />}</>}</li>)}
        {!talk.length && <li className="none">Nothing went between these two yet.</li>}
      </ol>
    </section>
  )
}
