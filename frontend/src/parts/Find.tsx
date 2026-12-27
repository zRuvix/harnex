/** One field that finds everything: pages, agents, tasks, projects, and what can be done. */
import { showPlans } from './Plans'
import { openTerm, toggleDrawer } from '../terms'
import { useEffect, useMemo, useRef, useState } from 'react'
import { pick, tidy } from '../actions'
import { lookAt } from '../canvas/Canvas'
import { PROJECTS } from '../data/projects'
import { FOUND } from '../crew'
import { chat, go, openProject } from '../desk'
import { Icon, type IconName } from '../icons'
import { mod } from '../menus'
import { get, set, useStore } from '../store'
import { PAGES } from './Bars'
import { kindOf } from './Picture'

interface Hit { name: string; kind: string; icon: IconName; color?: string; run: () => void }

function all(): Hit[] {
  const { agents, tasks, paused, changes, files, project } = get()
  return [
    ...agents.map((agent): Hit => ({ name: agent.title ?? 'New chat', kind: agent.name, icon: agent.icon, run: () => chat(agent.id) })),
    ...agents.map((agent): Hit => ({ name: `Show ${agent.name} on the canvas`, kind: 'Go there', icon: agent.icon, run: () => void go('canvas').then(() => { pick([agent.id]); lookAt(agent.id) }) })),
    { name: 'Projects', kind: 'Page', icon: 'home', run: () => void go('home') },
    ...(project ? PAGES : []).map(({ page, name, icon }): Hit => ({ name, kind: 'Page', icon, run: () => void go(page) })),
    { name: 'Settings', kind: 'Page', icon: 'gear', run: () => void go('settings') },
    ...(project ? [{ name: paused ? 'Let everyone go on' : 'Pause everyone', kind: 'Do it now', icon: (paused ? 'play' : 'pause') as IconName, run: () => set({ paused: !paused }) }] : []),
    { name: 'Open a project', kind: 'Do it now', icon: 'plus', run: () => void go('new') },
    ...(project ? [{ name: 'New chat', kind: 'Do it now', icon: 'plus' as const, run: () => void go('start') }] : []),
    { name: 'New terminal', kind: 'Do it now', icon: 'terminal', run: () => void openTerm() },
    { name: 'Usage', kind: 'Page', icon: 'chart', run: () => void go('usage') },
    { name: 'Your plans', kind: 'Page', icon: 'speed', run: showPlans },
    ...FOUND.filter(({ missing }) => !missing).map((found): Hit => ({ name: `Settings of ${found.app}`, kind: 'Program', icon: found.icon, run: () => void go('settings', { part: 'programs', program: found.id }) })),
    ...(project ? [{ name: 'Tidy up the canvas', kind: 'Do it now', icon: 'sort' as const, run: () => void go('canvas').then(tidy) }] : []),
    ...tasks.map((task): Hit => ({ name: task.title, kind: task.done >= 1 ? 'Finished task' : 'Task', icon: 'tasks', run: () => void go('tasks', { task: task.id }) })),
    ...files.map((file): Hit => ({ name: file.name, kind: 'Shared file', icon: kindOf(file.mime), run: () => void go('shared', { file: file.id }) })),
    ...changes.map((change): Hit => ({ name: change.title, kind: 'Change', icon: 'review', run: () => void go('review', { change: change.id }) })),
    ...PROJECTS.map((project): Hit => ({ name: project.name, kind: project.about, icon: 'folder', run: () => openProject(project.id) })),
  ]
}

/** Every letter has to be there, in order. The closer together, the better. */
function score(name: string, wanted: string) {
  const text = name.toLowerCase()
  const at = text.indexOf(wanted)
  if (at >= 0) return at === 0 ? 100 : text[at - 1] === ' ' ? 80 : 60
  let from = 0
  let gaps = 0
  for (const letter of wanted) { const next = text.indexOf(letter, from); if (next < 0) return 0; gaps += next - from; from = next + 1 }
  return Math.max(1, 40 - gaps)
}

export function Find() {
  const open = useStore((state) => state.find)
  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === 'k') { event.preventDefault(); set({ find: !get().find, menu: null, needs: false }) }
      if ((event.ctrlKey || event.metaKey) && !event.shiftKey && !event.altKey && event.key.toLowerCase() === 'b') { event.preventDefault(); set({ list: !get().list }) }
      if ((event.ctrlKey || event.metaKey) && !event.shiftKey && !event.altKey && event.key.toLowerCase() === 'j' && get().project) { event.preventDefault(); void go('start') }
      if ((event.ctrlKey || event.metaKey) && !event.altKey && event.code === 'Backquote') { event.preventDefault(); toggleDrawer() }
      const page = event.altKey && !event.ctrlKey && /^Digit[1-6]$/.test(event.code) ? PAGES[Number(event.code.slice(5)) - 1] : undefined
      if (page && get().project) { event.preventDefault(); void go(page.page) }
    }
    addEventListener('keydown', onKey)
    return () => removeEventListener('keydown', onKey)
  }, [])
  return open ? <Box /> : null
}

function Box() {
  const [text, setText] = useState('')
  const [at, setAt] = useState(0)
  const list = useRef<HTMLUListElement>(null)
  const wanted = text.trim().toLowerCase()
  const hits = useMemo(() => {
    const found = all()
    if (!wanted) return found.filter(({ kind }) => kind !== 'Go there' && kind !== 'Finished task' && kind !== 'Program').slice(0, 30)
    return found.map((hit) => ({ hit, points: Math.max(score(hit.name, wanted), score(hit.kind, wanted) * 0.4) })).filter(({ points }) => points > 8).sort((a, b) => b.points - a.points).map(({ hit }) => hit).slice(0, 30)
  }, [wanted])
  useEffect(() => { list.current?.children[at]?.scrollIntoView({ block: 'nearest' }) }, [at])
  const run = (hit?: Hit) => { if (!hit) return; set({ find: false }); hit.run() }
  return (
    <div className="find-back" onPointerDown={(event) => { if (event.target === event.currentTarget) set({ find: false }) }}>
      <div className="find" role="dialog" aria-label="Find anything">
        <label className="find-field"><Icon name="search" size={21} /><input autoFocus value={text} placeholder="Find an agent, a task or a page" aria-label="Find" autoComplete="off" onChange={(event) => { setText(event.target.value); setAt(0) }} onKeyDown={(event) => {
          if (event.key === 'ArrowDown') setAt((at + 1) % Math.max(1, hits.length))
          else if (event.key === 'ArrowUp') setAt((at - 1 + hits.length) % Math.max(1, hits.length))
          else if (event.key === 'Enter') run(hits[at])
          else if (event.key === 'Escape') set({ find: false })
          else return
          event.preventDefault()
          event.stopPropagation()
        }} /><kbd>{mod('K')}</kbd></label>
        <ul ref={list} role="listbox" aria-label="Found">
          {hits.map((hit, i) => <li key={`${hit.kind}${hit.name}${i}`} role="option" aria-selected={i === at}><button type="button" tabIndex={-1} onPointerMove={() => setAt(i)} onClick={() => run(hit)}><span style={{ color: hit.color }}><Icon name={hit.icon} size={19} /></span><b>{hit.name}</b><small>{hit.kind}</small></button></li>)}
          {!hits.length && <li className="none">Nothing is called that. Try fewer letters.</li>}
        </ul>
      </div>
    </div>
  )
}
