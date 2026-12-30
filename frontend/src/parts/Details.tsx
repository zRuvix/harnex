/** Beside a chat: what the agent plans, who helps it, what it has open, and what it may do. */
import { connect, cut, hold, remove, wired } from '../actions'
import { RIGHTS, type Agent, type Id } from '../crew'
import { go } from '../desk'
import { Icon } from '../icons'
import { agentItems, shareItems } from '../menus'
import { link } from '../live/link'
import { workHere } from '../live/sync'
import { changeAgent, filesOf, helpersOf, nodeOf, useSame, useStore } from '../store'
import { bring } from '../story'
import { Bare } from './Bars'
import { Where } from './Compose'
import { HelperRow } from './Helpers'
import { isPicture, kindOf } from './Picture'
import { Info, Key, Toggle, menuAt, menuUnder, tint } from './Ui'

export function Details({ id }: { id: Id }) {
  const agent = useStore((state) => state.agents.find((each) => each.id === id))
  if (!agent) return null
  return (
    <aside className="details" aria-label={`About ${agent.name}`} style={tint(agent.color)}>
      <Plan id={id} />
      <Helped id={id} />
      <OnTheWeb id={id} />
      <Work id={id} />
      <Files id={id} />
      <With agent={agent} />
      <May agent={agent} />
      {link.on && !agent.race && <Place agent={agent} />}
      <OnServer agent={agent} />
      <Rules key={id} agent={agent} />
      <div className="details-end">
        <Key icon={agent.held ? 'play' : 'pause'} onClick={() => hold([id], !agent.held)}>{agent.held ? 'Let it go on' : 'Pause it'}</Key>
        <Key icon="trash" disabled={!!nodeOf(id)?.locked} onClick={() => void remove([id])}>Remove</Key>
      </div>
    </aside>
  )
}

function Plan({ id }: { id: Id }) {
  const plan = useStore((state) => state.plans[id])
  if (!plan?.length) return null
  const next = plan.findIndex(({ done }) => !done)
  return (
    <section>
      <h2>Its plan<b>{plan.filter(({ done }) => done).length} of {plan.length}</b></h2>
      <ol className="plan">{plan.map((step, i) => <li key={i} data-done={step.done} data-next={i === next}>{step.done ? <Icon name="check" size={15} /> : <i />}<span>{step.text}</span></li>)}</ol>
    </section>
  )
}

function Helped({ id }: { id: Id }) {
  const helpers = useStore((state) => helpersOf(state.helpers, id))
  if (!helpers.length) return null
  return <section><h2>Its helpers<b>{helpers.length}</b></h2><ul className="helpers">{helpers.slice(-6).map((helper) => <HelperRow key={helper.id} helper={helper} />)}</ul></section>
}

function OnTheWeb({ id }: { id: Id }) {
  const tab = useStore((state) => state.tabs.find(({ owner }) => owner === id))
  if (!tab) return null
  return (
    <section>
      <h2>In the browser{tab.taken ? <b>You</b> : tab.busy && <b>In use</b>}</h2>
      <button type="button" className="mini-page" data-busy={!!tab.busy && !tab.taken} onClick={() => void go('browser', { watched: id })}>
        {tab.shot && <img src={tab.shot} alt="" draggable={false} />}
        <span><Icon name="globe" size={16} />{tab.title || tab.url || 'An empty page'}</span>
      </button>
    </section>
  )
}

function Work({ id }: { id: Id }) {
  const change = useStore((state) => state.changes.findLast(({ by, state }) => by === id && state === 'open'))
  if (!change) return null
  return (
    <section>
      <h2>Changed<b>{change.files.length}</b></h2>
      <ul className="paths">{change.files.slice(0, 7).map(({ path }) => <li key={path}><button type="button" title={path} onClick={() => void go('review', { change: change.id })}><Icon name="file" size={15} /><span><bdi>{path}</bdi></span></button></li>)}</ul>
      {change.files.length > 7 && <p className="soft">{change.files.length - 7} more</p>}
    </section>
  )
}

function Files({ id }: { id: Id }) {
  const made = useStore((state) => filesOf(state.files, id))
  const got = useSame((state) => state.files.filter(({ to }) => to.includes(id)))
  const all = [...made, ...got].slice(-6).reverse()
  if (!all.length) return null
  return (
    <section>
      <h2>Files</h2>
      <div className="little-files">{all.map((file) => <button key={file.id} type="button" title={file.name} aria-label={`Open ${file.name}`} onClick={() => void go('shared', { file: file.id })}>{isPicture(file) ? <img src={file.src} alt="" draggable={false} decoding="async" /> : <Icon name={kindOf(file.mime)} size={22} />}</button>)}</div>
    </section>
  )
}

/** Those it can write to and share with. What others changed can be taken over from here. */
function With({ agent }: { agent: Agent }) {
  const others = useSame((state) => state.agents.filter(({ id }) => id !== agent.id))
  const changes = useStore((state) => state.changes)
  useStore((state) => state.wires)
  return (
    <section>
      <h2>Shares with<Bare icon="swap" label="Share something" size={17} menu disabled={!others.length} onClick={(event) => menuUnder(event.currentTarget, { items: shareItems(agent.id) })} /></h2>
      <ul className="with">
        {others.map((other) => {
          const wire = wired(agent.id, other.id)
          const count = changes.filter(({ by, state }) => by === other.id && state === 'open').flatMap(({ files }) => files).length
          return (
            <li key={other.id} data-on={!!wire}>
              <Icon name={other.icon} size={19} /><span><b>{other.name}</b><small>{other.title ?? 'New chat'}</small></span>
              {count > 0 && <button type="button" className="get" title={`Bring what ${other.name} changed into ${agent.name}'s copy`} onClick={() => void bring(other.id, agent.id)}>Get {count}</button>}
              <Toggle on={!!wire} label={`Share with ${other.name}`} onChange={() => (wire ? cut(wire.id) : connect(agent.id, other.id))} />
            </li>
          )
        })}
      </ul>
      {!others.length && <p className="soft">It is alone in this project. <button type="button" className="text-key" onClick={(event) => menuAt(event, { title: 'On this computer', items: agentItems(undefined, agent.id) })}>Connect another one</button></p>}
    </section>
  )
}

function May({ agent }: { agent: Agent }) {
  return (
    <section>
      <h2>Without asking you</h2>
      {RIGHTS.map(({ right, icon, text }) => <div key={right} className="right" data-on={agent.may[right]}><Icon name={icon} size={18} /><span>{text}</span><Toggle on={agent.may[right]} label={text} onChange={(on) => changeAgent(agent.id, { may: { ...agent.may, [right]: on } })} /></div>)}
    </section>
  )
}

function Place({ agent }: { agent: Agent }) {
  return (
    <section>
      <h2>Where it works</h2>
      <div className="right" data-on={!!agent.here}><Icon name="folder" size={18} /><span>In your folder<Info>When this is on, what it changes is in your folder at once, and you can undo it under Changes. When it is off, it has a copy and you look over what it changed first.</Info></span><Toggle on={!!agent.here} label="Right in your folder" onChange={(here) => workHere(agent.id, here)} /></div>
    </section>
  )
}

function OnServer({ agent }: { agent: Agent }) {
  const some = useStore((state) => state.servers.length > 0)
  return (
    <section>
      <h2>Its server</h2>
      {some ? <div className="its-server"><Where now={agent.server} onChange={(server) => changeAgent(agent.id, { server })} /></div>
        : <p className="soft">It runs everything on this computer. <button type="button" className="text-key" onClick={() => void go('settings', { part: 'servers', program: null })}>Add a server</button></p>}
    </section>
  )
}

function Rules({ agent }: { agent: Agent }) {
  const { id } = agent
  return (
    <section className="details-more">
      <h2>Its name and rules</h2>
      <label className="sr" htmlFor="its-name">Name</label>
      <input id="its-name" className="field small" value={agent.name} maxLength={40} onChange={(event) => changeAgent(id, { name: event.target.value })} />
      <label className="sr" htmlFor="its-rules">Rules</label>
      <textarea id="its-rules" className="field area" rows={3} value={agent.rules ?? ''} maxLength={4000} placeholder="Anything it should always keep to in this chat" onChange={(event) => changeAgent(id, { rules: event.target.value || undefined })} />
      <label className="limit"><span>Tokens in a day</span><input className="field small" inputMode="numeric" value={agent.most ? agent.most : ''} placeholder="No limit" onChange={(event) => { const most = Number(event.target.value.replace(/\D/g, '')); changeAgent(id, { most: most || undefined }) }} /><span>thousand</span></label>
    </section>
  )
}
