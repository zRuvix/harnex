/** The bar at the top, and the tools and the map that lie on the canvas. */
import { useEffect, useRef, useState, type PointerEvent } from 'react'
import { addNote, newTask, remove } from '../actions'
import { board } from '../canvas/board'
import { camera, fit, look, onCamera, zoomTo } from '../canvas/camera'
import { projectOf } from '../data/projects'
import { go } from '../desk'
import { Icon, type IconName } from '../icons'
import { agentItems, mod, viewItems } from '../menus'
import { canRedo, canUndo, get, redo, set, undo, useStore, type Page } from '../store'
import { toggleDrawer } from '../terms'
import type { Item } from './Menu'
import { NeedsKey } from './Needs'
import { PlanKey } from './Plans'
import { menuUnder } from './Ui'
import { UpdateKey } from './Update'

interface BareProps { icon: IconName; label: string; keys?: string; size?: number; on?: boolean; disabled?: boolean; menu?: boolean; onClick: (event: React.MouseEvent<HTMLButtonElement>) => void }

/** Only an icon, with nothing behind it. */
export function Bare({ icon, label, keys, size = 22, on, disabled, menu, onClick }: BareProps) {
  return <button type="button" className="bare" aria-label={label} title={keys ? `${label} (${keys})` : label} aria-pressed={on} aria-haspopup={menu ? 'menu' : undefined} disabled={disabled} onClick={onClick}><Icon name={icon} size={size} /></button>
}

/** Beside a button, for the bar at the edge. */
export const openAt = (element: Element, items: Item[], title?: string) => {
  const box = element.getBoundingClientRect()
  set({ menu: { x: box.right + 10, y: box.top - 8, items, title } })
}

/** What a project has besides its chats. */
export const PAGES: { page: Page; name: string; icon: IconName }[] = [
  { page: 'chat', name: 'Chat', icon: 'chat' },
  { page: 'canvas', name: 'Canvas', icon: 'sort' },
  { page: 'shared', name: 'Files', icon: 'folder' },
  { page: 'browser', name: 'Browser', icon: 'globe' },
  { page: 'review', name: 'Changes', icon: 'review' },
  { page: 'tasks', name: 'Tasks', icon: 'tasks' },
]
const REST: Partial<Record<Page, string>> = { home: 'Projects', settings: 'Settings', new: 'Open a project', start: 'New chat', usage: 'Usage' }

/** On a phone, every page is behind one button. */
const pageItems = (): Item[] => PAGES.map(({ page, name, icon }): Item => ({ label: name, icon, checked: get().page === page, run: () => void go(page) }))

export function Top() {
  const page = useStore((state) => state.page)
  const project = useStore((state) => state.project)
  const paused = useStore((state) => state.paused)
  const panel = useStore((state) => state.panel)
  const side = useStore((state) => state.side)
  const list = useStore((state) => state.list)
  const drawer = useStore((state) => state.drawer)
  const open = useStore((state) => (state.tell.change ? state.changes.filter(({ state }) => state === 'open').length : 0))
  const taken = useStore((state) => state.tabs.some((tab) => tab.taken))
  const live = useStore((state) => state.tabs.some((tab) => tab.busy && !tab.taken))
  const name = REST[page] ?? PAGES.find((each) => each.page === page)?.name
  const inside = !!project && !['home', 'new', 'settings', 'usage'].includes(page)
  return (
    <header className="top" data-tauri-drag-region="deep">
      {!list && <Bare icon="side" label="Show the list" keys={mod('B')} size={20} onClick={() => set({ list: true })} />}
      {inside ? <button type="button" className="page-now" aria-haspopup="menu" aria-label={`${name}. Go to another page`} onClick={(event) => menuUnder(event.currentTarget, { title: projectOf(project)?.name, items: pageItems() })}><span>{name}</span><Icon name="down" size={14} /></button> : <b className="page-title">{name}</b>}
      {inside && <nav className="pages" aria-label="Pages">
        {PAGES.map((each) => <button key={each.page} type="button" aria-current={page === each.page || (page === 'start' && each.page === 'chat') ? 'page' : undefined} onClick={() => void go(each.page)}>{each.name}{each.page === 'review' && open > 0 && <b>{open}</b>}{each.page === 'browser' && (taken ? <b>You</b> : live && <i className="live" aria-label="In use" />)}</button>)}
      </nav>}
      <span className="top-space" />
      {!list && <PlanKey />}
      <UpdateKey />
      {page === 'canvas' && <Zoom />}
      {project && <Bare icon={paused ? 'play' : 'pause'} label={paused ? 'Let everyone go on' : 'Pause everyone'} on={paused} size={20} onClick={() => set({ paused: !paused })} />}
      <Bare icon="terminal" label={drawer ? 'Put the terminals away' : 'Terminal'} keys={mod('`')} on={drawer} size={20} onClick={toggleDrawer} />
      <NeedsKey />
      {page === 'canvas' && <Bare icon="panel" label={panel ? 'Hide the chat' : 'Show the chat'} keys="B" on={panel} size={20} onClick={() => set({ panel: !panel })} />}
      {page === 'chat' && <Bare icon="panel" label={side ? 'Hide the details' : 'Show the details'} on={side} size={20} onClick={() => set({ side: !side })} />}
    </header>
  )
}

function Zoom() {
  const [percent, setPercent] = useState(100)
  useEffect(() => { const show = () => setPercent(Math.round(camera.z * 100)); show(); return onCamera(show) }, [])
  return (
    <div className="zoom">
      <Bare icon="minus" label="Zoom out" keys="-" size={18} onClick={() => zoomTo(camera.z / 1.25)} />
      <button type="button" className="zoom-now" title="Choose a zoom" aria-haspopup="menu" onClick={(event) => menuUnder(event.currentTarget, { items: [{ label: 'Show everything', icon: 'fit', keys: '1', run: () => fit() }, { label: 'What is selected', keys: '2', disabled: !get().picked.length, run: () => fit(get().nodes.filter(({ id }) => get().picked.includes(id)), 1.4) }, '-', ...[50, 100, 150, 200].map((to): Item => ({ label: `${to}%`, keys: to === 100 ? '0' : undefined, run: () => zoomTo(to / 100) }))] })}>{percent}%</button>
      <Bare icon="plus" label="Zoom in" keys="+" size={18} onClick={() => zoomTo(camera.z * 1.25)} />
    </div>
  )
}

export function Rail() {
  const tool = useStore((state) => state.tool)
  const picked = useStore((state) => state.picked.length + (state.wire ? 1 : 0))
  // Both change along with the rest of the store.
  const back = useStore(canUndo)
  const ahead = useStore(canRedo)
  return (
    <nav className="rail" aria-label="Tools" data-ui>
      <Bare icon="pointer" label="Select" keys="V" size={20} on={tool === 'pick'} onClick={() => set({ tool: 'pick' })} />
      <Bare icon="hand" label="Move the canvas" keys="H" size={20} on={tool === 'hand'} onClick={() => set({ tool: 'hand' })} />
      <hr />
      <Bare icon="plug" label="Connect an agent" menu size={20} onClick={(event) => openAt(event.currentTarget, agentItems(), 'On this computer')} />
      <Bare icon="tasks" label="New task" keys="T" size={20} onClick={() => void newTask()} />
      <Bare icon="note" label="New note" keys="N" size={20} onClick={() => addNote()} />
      <hr />
      <Bare icon="undo" label="Undo" keys={mod('Z')} disabled={!back} size={20} onClick={undo} />
      <Bare icon="redo" label="Redo" keys={mod('⇧Z')} disabled={!ahead} size={20} onClick={redo} />
      <Bare icon="trash" label="Remove" keys="Del" disabled={!picked} size={20} onClick={() => void remove()} />
      <hr />
      <Bare icon="gear" label="View" menu size={20} onClick={(event) => openAt(event.currentTarget, viewItems(), 'View')} />
    </nav>
  )
}

/** The whole canvas, small. Press or drag to go there. */
export function MiniMap() {
  const shown = useStore((state) => state.map)
  const canvas = useRef<HTMLCanvasElement>(null)
  useEffect(() => { board.setMap(canvas.current); return () => board.setMap(null) }, [shown])
  if (!shown) return null
  const go = (event: PointerEvent<HTMLCanvasElement>) => {
    if (event.type === 'pointermove' && !event.buttons) return
    if (event.type === 'pointerdown') event.currentTarget.setPointerCapture(event.pointerId)
    const box = event.currentTarget.getBoundingClientRect()
    const { scale, x, y } = board.mapScale()
    const wx = (event.clientX - box.left - x) / scale
    const wy = (event.clientY - box.top - y) / scale
    look(camera.width / 2 - wx * camera.z, camera.height / 2 - wy * camera.z)
  }
  return <canvas ref={canvas} className="map" data-ui aria-label="Map of the canvas" onPointerDown={go} onPointerMove={go} />
}
