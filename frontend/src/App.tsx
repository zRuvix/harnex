import { Component, Suspense, lazy, useEffect, useState, type ComponentType, type ReactNode } from 'react'
import { Canvas } from './canvas/Canvas'
import { startClock } from './clock'
import { setFx } from './fx'
import { Icon } from './icons'
import { Chat, Panel } from './pages/Chat'
import { MiniMap, Rail, Top } from './parts/Bars'
import { Edge, widthsOf } from './parts/Edge'
import { Find } from './parts/Find'
import { Menu } from './parts/Menu'
import { NeedsBox, Toast } from './parts/Needs'
import { PlanBox } from './parts/Plans'
import { Side } from './parts/Side'
import { UpdateBox } from './parts/Update'
import { Loading } from './parts/Loading'
import { set, useStore, type Page } from './store'
import { start } from './story'

// Only the chat is there from the start. The rest comes when it is wanted, and what is wanted most a little before that.
const parts = { home: () => import('./pages/Home'), start: () => import('./pages/Start'), tasks: () => import('./pages/Tasks'), shared: () => import('./pages/Shared'), browser: () => import('./pages/Browser'), review: () => import('./pages/Review'), usage: () => import('./pages/Usage'), new: () => import('./pages/New'), settings: () => import('./pages/Settings'), drawer: () => import('./parts/Drawer') }
const Drawer = lazy(() => parts.drawer().then(({ Drawer }) => ({ default: Drawer })))
const SHOWN: Partial<Record<Page, ComponentType>> = {
  chat: Chat,
  home: lazy(() => parts.home().then(({ Home }) => ({ default: Home }))),
  start: lazy(() => parts.start().then(({ Start }) => ({ default: Start }))),
  tasks: lazy(() => parts.tasks().then(({ Tasks }) => ({ default: Tasks }))),
  shared: lazy(() => parts.shared().then(({ Shared }) => ({ default: Shared }))),
  browser: lazy(() => parts.browser().then(({ Browser }) => ({ default: Browser }))),
  review: lazy(() => parts.review().then(({ Review }) => ({ default: Review }))),
  usage: lazy(() => parts.usage().then(({ Usage }) => ({ default: Usage }))),
  new: lazy(() => parts.new().then(({ New }) => ({ default: New }))),
  settings: lazy(() => parts.settings().then(({ Settings }) => ({ default: Settings }))),
}

/** When one page breaks, only that page is gone. The agents and everything around it go on. */
class Safe extends Component<{ children: ReactNode }, { broken: boolean }> {
  override state = { broken: false }
  static getDerivedStateFromError() { return { broken: true } }
  override render() { return this.state.broken ? <div className="page scroll"><h1>This page broke</h1><p className="none">Your agents go on. Open it once more, or go to another page.</p><button type="button" className="key" onClick={() => this.setState({ broken: false })}>Open it again</button></div> : this.props.children }
}

export default function App() {
  const page = useStore((state) => state.page)
  const project = useStore((state) => state.project)
  const panel = useStore((state) => state.panel)
  const list = useStore((state) => state.list)
  const sizes = useStore((state) => state.sizes)
  const drawer = useStore((state) => state.drawer)
  const carry = useStore((state) => (state.page === 'canvas' ? null : state.carry))
  // The canvas is large in memory, so it is only there once somebody wanted to see it.
  const [drawn, setDrawn] = useState(false)
  if (page === 'canvas' && !drawn) setDrawn(true)
  useEffect(() => {
    startClock()
    void start()
    const timer = setTimeout(() => { void parts.start(); void parts.review() }, 1500)
    return () => clearTimeout(timer)
  }, [])
  const Shown = SHOWN[page]
  return (
    <main className="app" data-panel={panel} data-page={page} data-list={list} data-drawer={drawer} style={widthsOf(sizes)}>
      {list && <><Side /><Edge of="list" at="left" /></>}
      {list && <button type="button" className="list-back" aria-label="Close the list" onClick={() => set({ list: false })} />}
      <Top />
      {/* The canvas stays where it is under every page, so that nothing on it is lost. */}
      <section className="stage">
        {drawn && <><Canvas /><Rail /><MiniMap /></>}
      </section>
      {page === 'canvas' && panel && <><Panel /><Edge of="chat" at="right" /></>}
      {Shown && <Safe key={`${page} ${project}`}><Suspense fallback={<div className="page scroll"><Loading /></div>}><Shown key={project} /></Suspense></Safe>}
      {drawer && <Suspense><Drawer /></Suspense>}
      {carry && <div className="carry" data-over={!!carry.over} style={{ left: carry.x, top: carry.y }}><Icon name="tasks" size={16} />{carry.title}</div>}
      <NeedsBox />
      <PlanBox />
      <UpdateBox />
      <Toast />
      <Find />
      <Menu />
      <canvas ref={setFx} className="fx" aria-hidden="true" />
    </main>
  )
}
