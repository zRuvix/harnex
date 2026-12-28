import { useEffect, useRef, useState } from 'react'
import { chat } from '../desk'
import { Icon } from '../icons'
import { browserHere } from '../live/hear'
import { Bare } from '../parts/Bars'
import { Live } from '../parts/Live'
import { Logo } from '../parts/Loading'
import { Key, menuAt, menuUnder, tint } from '../parts/Ui'
import { agentOf, get, nameOf, set, useStore, type Tab } from '../store'
import { DOES, another, close, step, take, visit } from '../tabs'

/** What agents see on the web, live. The page glows while an agent uses it, and the person can take control at any time. */
export function Browser() {
  const tabs = useStore((state) => state.tabs)
  const watched = useStore((state) => state.watched)
  const whose = watched?.split(':')[0]
  const tab = tabs.find(({ id }) => id === watched) ?? tabs.find(({ owner }) => owner === whose) ?? tabs.find(({ busy }) => busy) ?? tabs[0]
  // Whoever is watched stays watched while others come and go.
  useEffect(() => { if (tab && tab.id !== get().watched) set({ watched: tab.id }) }, [tab?.id])
  // When its agent goes on in another tab, whoever watched it work goes along.
  const front = tab && tabs.find(({ owner, front }) => front && owner === tab.owner)?.id
  const was = useRef(front)
  useEffect(() => { if (front && was.current === get().watched && was.current?.split(':')[0] === front.split(':')[0]) set({ watched: front }); was.current = front }, [front])
  const row = [...tabs].sort((a, b) => (a.owner === b.owner ? a.number - b.number : 0))
  if (!browserHere()) return <div className="page scroll"><h1>Browser</h1><p className="none">There is no Chrome, Edge or Chromium on this computer. Install one of them, and agents can use the web.</p></div>
  return (
    <div className="page browser-page">
      <div className="browser-tabs" role="tablist" aria-label="Pages">
        {row.map((each) => {
          const agent = agentOf(each.owner)
          return (
            <div key={each.id} className="browser-tab-of"><button type="button" role="tab" className="browser-tab" aria-selected={each === tab} data-busy={!!each.busy && !each.taken} style={tint(agent?.color ?? '#fff')} title={each.title || each.url} onClick={() => set({ watched: each.id })} onAuxClick={(event) => { if (event.button === 1) close(each.id) }} onContextMenu={(event) => menuAt(event, { title: `The page of ${nameOf(each.owner)}`, items: [{ label: each.taken ? 'Hand it back' : 'Take control', icon: 'pointer', run: () => take(each.id, !each.taken) }, { label: 'Load it again', icon: 'reload', run: () => step(each.id, 'reload') }, { label: 'New tab', icon: 'plus', run: () => void another(each.owner) }, '-', { label: 'Close the page', icon: 'trash', danger: true, run: () => close(each.id) }] })}>
              <Icon name={agent?.icon ?? 'globe'} size={18} /><span>{each.title || (blank(each.url) ? 'New tab' : each.url)}</span>{each.taken ? <b>You</b> : each.busy && <i className="live" aria-label="In use" />}
            </button><Bare icon="close" size={14} label={`Close ${each.title || 'this tab'}`} onClick={() => close(each.id)} /></div>
          )
        })}
        {tab && <Bare icon="plus" size={18} label={`New tab for ${nameOf(tab.owner)}`} onClick={() => void another(tab.owner)} />}
      </div>
      {tab ? <Page key={tab.id} tab={tab} /> : <None />}
    </div>
  )
}

const blank = (url: string) => !url || url === 'about:blank'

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


function Page({ tab }: { tab: Tab }) {
  const { id, owner, taken, busy, doing } = tab
  const agent = useStore((state) => state.agents.find(({ id }) => id === owner))
  const shown = blank(tab.url) ? '' : tab.url
  const [url, setUrl] = useState(shown)
  const field = useRef<HTMLInputElement>(null)
  useEffect(() => { if (document.activeElement !== field.current) setUrl(shown) }, [shown])
  // A new tab waits for an address.
  useEffect(() => { if (!shown && !busy) field.current?.focus() }, [])
  // Whoever leaves the page gives the mouse back, or the agent would wait forever.
  useEffect(() => () => { if (get().tabs.find((each) => each.id === id)?.taken) take(id, false) }, [id])
  const name = nameOf(owner)
  const uses = !!busy && !taken
  return (
    <div className="browser" style={tint(agent?.color ?? '#fff')} data-taken={taken} data-uses={uses}>
      <form className="browser-bar" onSubmit={(event) => { event.preventDefault(); field.current?.blur(); if (url.trim()) visit(id, url.trim()) }}>
        <Bare icon="back" label="Back" size={18} onClick={() => step(id, 'back')} />
        <Bare icon="right" label="Forward" size={18} onClick={() => step(id, 'forward')} />
        <Bare icon="reload" label="Load it again" size={18} onClick={() => step(id, 'reload')} />
        <label className="find-in"><input ref={field} value={url} aria-label="The address" placeholder="An address, like localhost:3000" spellCheck={false} autoComplete="off" onChange={(event) => setUrl(event.target.value)} onFocus={(event) => event.target.select()} />{tab.loading && <span role="status" aria-label="Loading"><Logo size={18} /></span>}</label>
        <Bare icon="chat" label={`Open the chat with ${name}`} size={19} onClick={() => chat(owner)} />
        <Bare icon="close" label="Close the page" size={19} onClick={() => close(id)} />
      </form>
      <div className="browser-floor">
        <div className="browser-frame">
          <i className="aura" aria-hidden="true" />
          <div className="browser-view">
            <Live tab={tab} />
          </div>
          <div className="browser-pill" role="status">
            {taken ? <Icon name="user" size={19} /> : <Icon name={agent?.icon ?? 'cpu'} size={19} />}
            <span><b>{taken ? 'You have control' : uses ? `${name} is using this page` : `${name} is through with this page for now`}</b><small>{taken ? `${name} waits until you hand it back` : uses ? `It ${DOES[doing?.what ?? ''] ?? 'works on it'}` : 'You can use it too'}</small></span>
            <Key icon={taken ? 'undo' : 'hand'} main onClick={() => take(id, !taken)}>{taken ? 'Hand it back' : 'Take control'}</Key>
          </div>
        </div>
      </div>
      <p className="browser-note soft">This browser has none of your sign-ins. {taken ? `Sign in here yourself when a page wants it. ${name} then goes on signed in, but never sees your password.` : `When a page wants a sign-in, take control and do it yourself.`}</p>
    </div>
  )
}
