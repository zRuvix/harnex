import { ago } from '../clock'
import { FOUND } from '../crew'
import { PROJECTS, type Project } from '../data/projects'
import { go, lookOf, openProject, removeProject } from '../desk'
import { crumble } from '../fx'
import { Icon } from '../icons'
import { link } from '../live/link'
import { DotMap } from '../parts/DotMap'
import { Needs, useNeeds } from '../parts/Needs'
import { Key, menuAt, moodName } from '../parts/Ui'
import { useStore } from '../store'

const items = (project: Project, now: boolean, element: Element) => ({ title: project.name, items: [
  { label: 'Open', icon: 'chat' as const, run: () => openProject(project.id) },
  { label: 'Open its canvas', icon: 'sort' as const, run: () => openProject(project.id, 'canvas') },
  { label: 'Open its changes', icon: 'review' as const, run: () => openProject(project.id, 'review') },
  '-' as const,
  // What agents changed and nobody kept is lost with it, so this is asked once more.
  { label: 'Take off this list', icon: 'trash' as const, danger: true, disabled: now && !link.on, ...(link.on ? { sub: [{ label: 'Take it off', detail: 'Its folder stays as it is', icon: 'trash' as const, danger: true, run: () => { crumble(element); removeProject(project.id) } }] } : { run: () => { crumble(element); removeProject(project.id) } }) },
] })

export function Home() {
  const current = useStore((state) => state.project)
  // It is drawn again whenever anything changes, so that the counts are right.
  useStore((state) => state.listed)
  const count = useNeeds()
  return (
    <div className="page home">
      <section className="home-main">
        <header className="page-head"><h1>Projects</h1>{PROJECTS.length > 0 && <Key main icon="plus" onClick={() => void go('new')}>Add a project</Key>}</header>
        {PROJECTS.length ? <ul className="cards">{PROJECTS.map((project) => <li key={project.id}><Card project={lookOf(project.id)!} here={project.id === current} /></li>)}</ul> : <Empty />}
      </section>
      {PROJECTS.length > 0 && <aside className="side" aria-label="For you"><section><h2>Needs you{count > 0 && <b>{count}</b>}</h2><Needs /></section></aside>}
    </div>
  )
}

/** The first time, with real agents. */
function Empty() {
  const here = FOUND.filter(({ missing }) => !missing)
  return (
    <div className="empty">
      <h2>Which project should they work on?</h2>
      <p>Choose a folder and the agents you want in it. Each one works in a copy of its own, and nothing changes in your folder before you have looked at it.</p>
      <p className="empty-found">{here.map((found) => <span key={found.id}><Icon name={found.icon} size={24} />{found.app}</span>)}</p>
      {here.every(({ id }) => id === 'demo') && <p>None of the agents Harnex knows is on this computer yet. The demo agent shows you around until you install one. Settings says how.</p>}
      <Key main icon="folder" onClick={() => void go('new')}>Choose a folder</Key>
    </div>
  )
}

function Card({ project, here }: { project: Project; here: boolean }) {
  const mood = useStore((state) => (here ? state.mood : null))
  const paused = useStore((state) => state.paused) && here
  const waits = project.review ?? project.changes.filter(({ state }) => state === 'open').length
  const asks = here ? project.agents.some(({ id }) => mood?.[id] === 'ask') : !!project.asks
  return (
    <article className="card" onContextMenu={(event) => menuAt(event, items(project, here, event.currentTarget))}>
      <button type="button" className="card-map" aria-label={`Open the canvas of ${project.name}`} onClick={() => openProject(project.id, 'canvas')}><DotMap agents={project.agents} nodes={project.nodes} wires={project.wires} live={here} pitch={7} /></button>
      <button type="button" className="card-name" onClick={() => openProject(project.id)}><b>{project.name}</b><small>{project.about}</small></button>
      <ul>
        {project.agents.slice(0, 4).map((agent) => <li key={agent.id}><button type="button" onClick={() => openProject(project.id, 'chat', { one: agent.id })}><Icon name={agent.icon} size={17} /><span>{agent.title ?? agent.name}</span>{here && ['work', 'talk', 'ask'].includes(mood?.[agent.id] ?? '') && <small>{moodName(agent, mood?.[agent.id], paused)}</small>}</button></li>)}
        {project.agents.length > 4 && <li className="soft">{project.agents.length - 4} more</li>}
      </ul>
      <p className="soft">{asks ? 'Needs you' : waits ? `${waits} to look at` : 'Nothing waits'}, {ago(project.when)}</p>
    </article>
  )
}
