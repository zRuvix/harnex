/** All projects on the left, and in the open one a chat for each agent. */
import { memo } from 'react'
import { ago } from '../clock'
import type { Agent } from '../crew'
import { PROJECTS } from '../data/projects'
import { chat, go, lookOf, openProject } from '../desk'
import { Icon, type IconName } from '../icons'
import { mod, nodeItems } from '../menus'
import { anyOf, isNew, set, useStore, type Page } from '../store'
import { Bare } from './Bars'
import { Nine } from './Nine'
import { menuAt } from './Ui'

export function Side() {
  const page = useStore((state) => state.page)
  const current = useStore((state) => state.project)
  const agents = useStore((state) => state.agents)
  // Goes up when a project comes or goes.
  useStore((state) => state.listed)
  return (
    <aside className="side-bar" aria-label="Projects and chats">
      <header data-tauri-drag-region="deep">
        <button type="button" className="brand" title="All projects" aria-current={page === 'home' ? 'page' : undefined} onClick={() => void go('home')}>Harnex</button>
        <Bare icon="search" label="Find anything" keys={mod('K')} size={20} onClick={() => set({ find: true })} />
        <Bare icon="side" label="Hide this list" keys={mod('B')} size={20} onClick={() => set({ list: false })} />
      </header>
      {current && <button type="button" className="new-chat" aria-current={page === 'start' ? 'page' : undefined} onClick={() => void go('start')}><Icon name="plus" size={19} />New chat<kbd>{mod('J')}</kbd></button>}
      <nav className="side-list">
        {PROJECTS.map((project) => project.id === current ? (
          <section key={project.id} className="folder" data-open>
            <button type="button" className="folder-head" title={project.path} onClick={() => void go('canvas')}><Icon name="folder" size={18} /><b>{project.name}</b><small>{agents.length || ''}</small></button>
            <ul>{agents.map((agent) => <ChatRow key={agent.id} agent={agent} />)}</ul>
            {!agents.length && <p className="folder-none">No chats yet</p>}
          </section>
        ) : <Closed key={project.id} id={project.id} />)}
        <button type="button" className="folder-head folder-new" onClick={() => void go('new')}><Icon name="plus" size={18} /><b>Add a project</b></button>
      </nav>
      <footer><Foot page="usage" name="Usage" icon="chart" /><Foot page="settings" name="Settings" icon="gear" /></footer>
    </aside>
  )
}

function Foot({ page, name, icon }: { page: Page; name: string; icon: IconName }) {
  const on = useStore((state) => state.page === page)
  return <button type="button" aria-current={on ? 'page' : undefined} onClick={() => void go(page)}><Icon name={icon} size={19} />{name}</button>
}

/** A project that is not open shows whose chats are in it. */
function Closed({ id }: { id: string }) {
  const project = lookOf(id)
  if (!project) return null
  const logos = [...new Set(project.agents.map(({ icon }) => icon))]
  return (
    <section className="folder">
      <button type="button" className="folder-head" title={project.path} onClick={() => openProject(id)}>
        <Icon name="folder" size={18} /><b>{project.name}</b>
        {project.asks ? <em>Needs you</em> : <span className="folder-logos">{logos.slice(0, 4).map((icon) => <Icon key={icon} name={icon} size={15} />)}</span>}
      </button>
    </section>
  )
}

const ChatRow = memo(function ChatRow({ agent }: { agent: Agent }) {
  const { id } = agent
  const on = useStore((state) => state.one === id && (state.page === 'chat' || (state.page === 'canvas' && state.panel)))
  const mood = useStore((state) => (agent.held || state.paused ? 'held' : state.mood[id] ?? 'idle'))
  const fresh = useStore((state) => isNew(state, id))
  // Its age only has to be right to the minute.
  const age = useStore((state) => { const last = state.logs[id]?.at(-1)?.at; return last === undefined ? '' : ago(last).replace(' ago', '') })
  return (
    <li>
      <button type="button" className="chat-row" aria-current={on ? 'page' : undefined} data-new={fresh && !on} title={`${agent.name}: ${agent.title ?? 'New chat'}`} onClick={() => chat(id)} onContextMenu={(event) => menuAt(event, nodeItems(id))}>
        <Icon name={agent.icon} size={20} />
        <span><b>{agent.title ?? 'New chat'}</b><small>{agent.name}</small></span>
        {mood === 'ask' ? <em>Needs you</em> : mood === 'held' ? <Icon name="pause" size={14} /> : mood === 'work' || mood === 'talk' || mood === 'waking' ? <Nine /> : fresh && !on ? <i className="news" aria-label="Something new" /> : <small>{age}</small>}
      </button>
    </li>
  )
})


/** A few logos in a row, for whoever is in a place. */
export const Logos = ({ ids, size = 16 }: { ids: string[]; size?: number }) => <span className="logos">{ids.map((id) => { const agent = anyOf(id); return agent && <Icon key={id} name={agent.icon} size={size} /> })}</span>
