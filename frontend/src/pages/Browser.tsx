import { useEffect, useRef, useState } from 'react'
import { chat } from '../desk'
import { Icon } from '../icons'
import { browserHere } from '../live/hear'
import { Bare } from '../parts/Bars'
import { Live } from '../parts/Live'
import { Key, menuAt, menuUnder, tint } from '../parts/Ui'
import { agentOf, get, nameOf, set, useStore, type Tab } from '../store'
import { DOES, close, step, take, visit } from '../tabs'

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
            <Live tab={tab} />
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
