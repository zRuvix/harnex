import { useEffect, useRef, useState } from 'react'
import type { Id } from '../crew'
import { chat } from '../desk'
import { Icon } from '../icons'
import { browserHere } from '../live/hear'
import { link, socket } from '../live/link'
import { act, at } from '../live/sync'
import { Bare } from '../parts/Bars'
import { Key, menuAt, menuUnder, tint } from '../parts/Ui'
import { agentOf, get, nameOf, set, useStore, type Doing, type Tab } from '../store'

const W = 1280
const H = 800
const change = (owner: Id, what: Partial<Tab>) => set(({ tabs }) => ({ tabs: tabs.map((tab) => (tab.owner === owner ? { ...tab, ...what } : tab)) }))
/** The person takes the mouse from the agent, or gives it back. */
const take = (owner: Id, taken: boolean) => { change(owner, { taken }); if (link.on) void act('POST', at(`/tabs/${owner}`), { do: taken ? 'take' : 'give' }) }
function visit(owner: Id, typed: string) {
  const url = /^[a-z]+:\/\//i.test(typed) ? typed : /^(localhost|127\.|\[::1\])/.test(typed) ? `http://${typed}` : `https://${typed}`
  set({ watched: owner })
  if (link.on) { void act('POST', at(`/tabs/${owner}`), { do: 'go', url }); return }
  set(({ tabs }) => ({ tabs: [...tabs.filter((tab) => tab.owner !== owner), { owner, url, title: url.replace(/^\w+:\/\//, ''), loading: false, taken: false }] }))
}
function close(owner: Id) { if (link.on) void act('DELETE', at(`/tabs/${owner}`)); set(({ tabs }) => ({ tabs: tabs.filter((tab) => tab.owner !== owner) })) }

/** What agents see on the web, live. The page glows while an agent uses it, and the person can take control at any time. */
export function Browser() {
  const tabs = useStore((state) => state.tabs)
  const watched = useStore((state) => state.watched)
  const tab = tabs.find(({ owner }) => owner === watched) ?? tabs.find(({ busy }) => busy) ?? tabs[0]
  // Whoever is watched stays watched while others come and go.
  useEffect(() => { if (tab && tab.owner !== get().watched) set({ watched: tab.owner }) }, [tab?.owner])
  if (!browserHere()) return <div className="page scroll"><h1>Browser</h1><p className="none">There is no Chrome, Edge or Chromium on this computer. Install one of them, and agents can use the web.</p></div>
  return (
    <div className="page browser-page">
      <div className="browser-tabs" role="tablist" aria-label="Pages">
        {tabs.map((each) => {
          const agent = agentOf(each.owner)
          return (
            <button key={each.owner} type="button" role="tab" className="browser-tab" aria-selected={each === tab} data-busy={!!each.busy && !each.taken} style={tint(agent?.color ?? '#fff')} title={each.title || each.url} onClick={() => set({ watched: each.owner })} onContextMenu={(event) => menuAt(event, { title: `The page of ${nameOf(each.owner)}`, items: [{ label: each.taken ? 'Hand it back' : 'Take control', icon: 'pointer', run: () => take(each.owner, !each.taken) }, { label: 'Load it again', icon: 'reload', run: () => step(each.owner, 'reload') }, '-', { label: 'Close the page', icon: 'trash', danger: true, run: () => close(each.owner) }] })}>
              <Icon name={agent?.icon ?? 'globe'} size={18} /><span>{each.title || each.url || 'An empty page'}</span>{each.taken ? <b>You</b> : each.busy && <i className="live" aria-label="In use" />}
            </button>
          )
        })}
      </div>
      {tab ? <Page key={tab.owner} tab={tab} /> : <None />}
    </div>
  )
}

function None() {
  const agents = useStore((state) => state.agents)
  const owners = agents.filter(({ may }) => may.web).map(({ id }) => id)
  const [owner, setOwner] = useState(owners[0])
  const [text, setText] = useState('')
  const agent = agentOf(owner ?? '')
  return (
    <div className="browser-none">
      <p>No agent has a page open. They open one when they need it, or you open one for them.</p>
      {agent ? <form className="composer" onSubmit={(event) => { event.preventDefault(); if (text.trim()) visit(agent.id, text.trim()) }}>
        <button type="button" className="to" aria-haspopup="menu" aria-label={`For ${agent.name}. Choose somebody else`} style={tint(agent.color)} onClick={(event) => menuUnder(event.currentTarget, { title: 'Who is it for?', items: owners.map((id) => { const each = agentOf(id)!; return { label: each.name, icon: each.icon, checked: id === owner, run: () => setOwner(id) } }) })}><Icon name={agent.icon} size={21} /><b>{agent.name}</b><Icon name="down" size={13} /></button>
        <input value={text} placeholder="An address, like localhost:3000" aria-label="The address" autoComplete="off" spellCheck={false} onChange={(event) => setText(event.target.value)} />
        <Key type="submit" main={!!text.trim()} icon="globe" disabled={!text.trim()}>Open</Key>
      </form> : <p className="none">Nobody here may use the web. You can change that beside a chat.</p>}
    </div>
  )
}

const step = (owner: Id, what: 'back' | 'forward' | 'reload') => { if (link.on) void act('POST', at(`/tabs/${owner}`), { do: what }) }
const DOES: Record<string, string> = { open: 'opens the page', look: 'looks at the page', read: 'reads the page', press: 'presses something', type: 'types', key: 'presses a key', scroll: 'scrolls', wait: 'waits for the page', picture: 'takes a picture', pick: 'chooses something' }

function Page({ tab }: { tab: Tab }) {
  const { owner, taken, busy, doing } = tab
  const agent = useStore((state) => state.agents.find(({ id }) => id === owner))
  const [url, setUrl] = useState(tab.url)
  const field = useRef<HTMLInputElement>(null)
  useEffect(() => { if (document.activeElement !== field.current) setUrl(tab.url) }, [tab.url])
  // Whoever leaves the page gives the mouse back, or the agent would wait forever.
  useEffect(() => () => { if (get().tabs.find((each) => each.owner === owner)?.taken) take(owner, false) }, [owner])
  const name = nameOf(owner)
  const uses = !!busy && !taken
  return (
    <div className="browser" style={tint(agent?.color ?? '#fff')} data-taken={taken} data-uses={uses}>
      <form className="browser-bar" onSubmit={(event) => { event.preventDefault(); field.current?.blur(); if (url.trim()) visit(owner, url.trim()) }}>
        <Bare icon="back" label="Back" size={18} onClick={() => step(owner, 'back')} />
        <Bare icon="right" label="Forward" size={18} onClick={() => step(owner, 'forward')} />
        <Bare icon="reload" label="Load it again" size={18} onClick={() => step(owner, 'reload')} />
        <label className="find-in"><input ref={field} value={url} aria-label="The address" spellCheck={false} autoComplete="off" onChange={(event) => setUrl(event.target.value)} onFocus={(event) => event.target.select()} />{tab.loading && <small>Loading</small>}</label>
        <Bare icon="chat" label={`Open the chat with ${name}`} size={19} onClick={() => chat(owner)} />
        <Bare icon="close" label="Close the page" size={19} onClick={() => close(owner)} />
      </form>
      <div className="browser-floor">
        <div className="browser-frame">
          <i className="aura" aria-hidden="true" />
          <div className="browser-view">
            {link.on ? <View owner={owner} taken={taken} /> : <Shot tab={tab} />}
            {uses && doing && <Pointer doing={doing} name={name} />}
          </div>
          <div className="browser-pill" role="status">
            {taken ? <Icon name="user" size={19} /> : <Icon name={agent?.icon ?? 'cpu'} size={19} />}
            <span><b>{taken ? 'You have control' : uses ? `${name} is using this page` : `${name} is through with this page for now`}</b><small>{taken ? `${name} waits until you hand it back` : uses ? `It ${DOES[doing?.what ?? ''] ?? 'works on it'}` : 'You can use it too'}</small></span>
            <Key icon={taken ? 'undo' : 'hand'} main onClick={() => take(owner, !taken)}>{taken ? 'Hand it back' : 'Take control'}</Key>
          </div>
        </div>
      </div>
      <p className="browser-note soft">This browser has none of your sign-ins. {taken ? `Sign in here yourself when a page wants it. ${name} then goes on signed in, but never sees your password.` : `When a page wants a sign-in, take control and do it yourself.`}</p>
    </div>
  )
}

/** Where the agent is on the page. A ring runs out from it with every press. */
function Pointer({ doing, name }: { doing: Doing; name: string }) {
  const { what, x, y, count } = doing
  // In parts of the page, so that it only has to be moved and never laid out.
  return <span className="browser-point" style={{ transform: `translate(${(x / W) * 100}%, ${(y / H) * 100}%)` }}><span>{/press|key|type|pick/.test(what) && <i key={count} />}<Icon name="pointer" size={24} /><b>{name}</b></span></span>
}

/** The page itself, picture by picture. */
function View({ owner, taken }: { owner: Id; taken: boolean }) {
  const canvas = useRef<HTMLCanvasElement>(null)
  const line = useRef<WebSocket | null>(null)
  const [there, setThere] = useState(false)
  useEffect(() => {
    let over = false
    let again = 0
    const open = () => {
      const live = socket(`/live/${owner}`)
      live.binaryType = 'blob'
      line.current = live
      let busy = false
      let next: Blob | null = null
      const draw = async (blob: Blob) => {
        if (busy) { next = blob; return }
        busy = true
        try {
          const picture = await createImageBitmap(blob)
          const element = canvas.current
          if (element) { if (element.width !== picture.width || element.height !== picture.height) { element.width = picture.width; element.height = picture.height } element.getContext('2d')!.drawImage(picture, 0, 0); setThere(true) }
          picture.close()
        } catch { /* Half a picture. The next one is whole. */ }
        busy = false
        if (next) { const blob = next; next = null; void draw(blob) }
      }
      live.onmessage = ({ data }) => void draw(data as Blob)
      live.onclose = () => { if (!over) again = window.setTimeout(open, 1200) }
    }
    open()
    return () => { over = true; clearTimeout(again); line.current?.close() }
  }, [owner])
  const send = (what: object) => { if (taken && line.current?.readyState === 1) line.current.send(JSON.stringify(what)) }
  const place = (event: { clientX: number; clientY: number }) => { const box = canvas.current!.getBoundingClientRect(); return { x: Math.round(((event.clientX - box.left) / box.width) * W), y: Math.round(((event.clientY - box.top) / box.height) * H) } }
  const moved = useRef(0)
  useEffect(() => {
    const element = canvas.current!
    const onWheel = (event: WheelEvent) => { if (!taken) return; event.preventDefault(); send({ do: 'wheel', ...place(event), dx: event.deltaX, dy: event.deltaY }) }
    element.addEventListener('wheel', onWheel, { passive: false })
    if (taken) element.focus()
    return () => element.removeEventListener('wheel', onWheel)
  }, [taken])
  return (
    <>
      <canvas ref={canvas} width={W} height={H} tabIndex={taken ? 0 : -1} aria-label={`What ${nameOf(owner)} sees`}
        onPointerDown={(event) => { if (!taken || event.button) return; event.currentTarget.focus(); event.currentTarget.setPointerCapture(event.pointerId); send({ do: 'down', ...place(event) }) }}
        onPointerUp={(event) => { if (!event.button) send({ do: 'up', ...place(event) }) }}
        onPointerMove={(event) => { if (event.timeStamp - moved.current > 30) { moved.current = event.timeStamp; send({ do: 'move', ...place(event) }) } }}
        onPaste={(event) => { const text = event.clipboardData.getData('text'); if (text) send({ do: 'text', text }) }}
        onKeyDown={(event) => {
          if (!taken || event.nativeEvent.isComposing) return
          if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === 'v') return
          event.stopPropagation()
          event.preventDefault()
          if (event.key.length === 1 && !event.ctrlKey && !event.metaKey && !event.altKey) send({ do: 'text', text: event.key })
          else if (!['Shift', 'Control', 'Alt', 'Meta', 'CapsLock'].includes(event.key)) send({ do: 'key', key: `${event.ctrlKey || event.metaKey ? 'Control+' : ''}${event.altKey ? 'Alt+' : ''}${event.shiftKey && event.key.length > 1 ? 'Shift+' : ''}${event.key}` })
        }} />
      {!there && <p className="browser-wait">Waiting for the first picture</p>}
    </>
  )
}

/** The sample has drawn pages. */
const Shot = ({ tab }: { tab: Tab }) => (tab.shot ? <img src={tab.shot} alt={tab.title} draggable={false} /> : <p className="browser-wait">This is a sample, so no real page opens here.</p>)
