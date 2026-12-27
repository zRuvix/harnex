/** All projects on the left, and in the open one a chat for each agent. */
import { memo } from 'react'
import { ago } from '../clock'
import type { Agent } from '../crew'
import { PROJECTS } from '../data/projects'
import { chat, go, lookOf, openProject } from '../desk'
import { Icon, type IconName } from '../icons'
import { mod, nodeItems } from '../menus'
import { anyOf, isNew, set, useStore, type Page, type State } from '../store'
import { Bare } from './Bars'
import { Nine } from './Nine'
import { PlanKey } from './Plans'
import { menuAt } from './Ui'

/** Its chat is on the screen right now. */
const shown = (state: State, id: string) => state.one === id && (state.page === 'chat' || (state.page === 'canvas' && state.panel))

/** Shows the chats of a project, or puts them away. */
const fold = (id: string, away: boolean) => set(({ folded }) => ({ folded: [...folded.filter((each) => each !== id), ...(away ? [id] : [])] }))

export function Side() {
  const page = useStore((state) => state.page)
  const current = useStore((state) => state.project)
  const agents = useStore((state) => state.agents)
  // Goes up when a project comes or goes.
  useStore((state) => state.listed)
  const folded = useStore((state) => state.folded)
  return (
    <aside className="side-bar" aria-label="Projects and chats">
      <header data-tauri-drag-region="deep">
        <button type="button" className="brand" title="All projects" aria-current={page === 'home' ? 'page' : undefined} onClick={() => void go('home')}>Harnex</button>
        <Bare icon="search" label="Find anything" keys={mod('K')} size={20} onClick={() => set({ find: true })} />
        <Bare icon="side" label="Hide this list" keys={mod('B')} size={20} onClick={() => set({ list: false })} />
      </header>
      {current && <button type="button" className="new-chat" aria-current={page === 'start' ? 'page' : undefined} onClick={() => void go('start')}><Icon name="plus" size={19} />New chat<kbd>{mod('J')}</kbd></button>}
      <nav className="side-list">
        {PROJECTS.map((project) => {
          if (project.id !== current) return <Closed key={project.id} id={project.id} onOpen={() => fold(project.id, false)} />
          const away = folded.includes(project.id)
          return (
            <section key={project.id} className="folder" data-open>
              <button type="button" className="folder-head" title={`${away ? 'Show' : 'Hide'} the chats of ${project.path}`} aria-expanded={!away} onClick={() => fold(project.id, !away)}><Icon name="folder" size={18} /><b>{project.name}</b>{away && <Inside agents={agents} />}<small>{agents.length || ''}</small><Icon name="down" size={14} /></button>
              {!away && <ul>{agents.map((agent) => <ChatRow key={agent.id} agent={agent} />)}</ul>}
              {!away && !agents.length && <p className="folder-none">No chats yet</p>}
            </section>
          )
        })}
        <button type="button" className="folder-head folder-new" onClick={() => void go('new')}><Icon name="plus" size={18} /><b>Open a project</b></button>
      </nav>
      <footer><PlanKey up /><Foot page="usage" name="Usage" icon="chart" /><Foot page="settings" name="Settings" icon="gear" /></footer>
    </aside>
  )
}

function Foot({ page, name, icon }: { page: Page; name: string; icon: IconName }) {
  const on = useStore((state) => state.page === page)
  return <button type="button" aria-current={on ? 'page' : undefined} onClick={() => void go(page)}><Icon name={icon} size={19} />{name}</button>
}

/** What must not be missed while the chats are put away. */
function Inside({ agents }: { agents: Agent[] }) {
  const what = useStore((state) => {
    const moods = agents.map((agent) => (agent.held || state.paused ? 'held' : state.mood[agent.id] ?? 'idle'))
    if (moods.includes('ask')) return 'ask'
    if (moods.some((mood) => mood === 'work' || mood === 'talk' || mood === 'waking')) return 'work'
    return agents.some(({ id }) => isNew(state, id) && !shown(state, id)) ? 'new' : ''
  })
  return what === 'ask' ? <em>Needs you</em> : what === 'work' ? <Nine /> : what === 'new' ? <i className="news" aria-label="Something new" /> : null
}

/** A project that is not open shows whose chats are in it. */
function Closed({ id, onOpen }: { id: string; onOpen: () => void }) {
  const project = lookOf(id)
  if (!project) return null
  const logos = [...new Set(project.agents.map(({ icon }) => icon))]
  return (
    <section className="folder">
      <button type="button" className="folder-head" title={project.path} onClick={() => { onOpen(); openProject(id) }}>
        <Icon name="folder" size={18} /><b>{project.name}</b>
        {project.asks ? <em>Needs you</em> : <span className="folder-logos">{logos.slice(0, 4).map((icon) => <Icon key={icon} name={icon} size={15} />)}</span>}
      </button>
    </section>
  )
}

const ChatRow = memo(function ChatRow({ agent }: { agent: Agent }) {
  const { id } = agent
  const on = useStore((state) => shown(state, id))
  const mood = useStore((state) => (agent.held || state.paused ? 'held' : state.mood[id] ?? 'idle'))
  const fresh = useStore((state) => isNew(state, id))
  // Its age only has to be right to the minute.
  const age = useStore((state) => { const last = state.logs[id]?.at(-1)?.at; return last === undefined ? '' : ago(last).replace(' ago', '') })
  return (
    <li>
      <button type="button" className="chat-row" aria-current={on ? 'page' : undefined} data-new={fresh && !on} title={`${agent.name} on ${agent.runsOn}: ${agent.title ?? 'New chat'}`} onClick={() => chat(id)} onContextMenu={(event) => menuAt(event, nodeItems(id))}>
        <Icon name={agent.icon} size={20} />
        <span><b>{agent.title ?? 'New chat'}</b><small>{agent.name}</small></span>
        {mood === 'ask' ? <em>Needs you</em> : mood === 'held' ? <Icon name="pause" size={14} /> : mood === 'work' || mood === 'talk' || mood === 'waking' ? <Nine /> : fresh && !on ? <i className="news" aria-label="Something new" /> : <small>{age}</small>}
      </button>
    </li>
  )
})


/** A few logos in a row, for whoever is in a place. */
export const Logos = ({ ids, size = 16 }: { ids: string[]; size?: number }) => <span className="logos">{ids.map((id) => { const agent = anyOf(id); return agent && <Icon key={id} name={agent.icon} size={size} /> })}</span>
