/** The terminals, at the bottom of every page. */
import { FitAddon } from '@xterm/addon-fit'
import { WebLinksAddon } from '@xterm/addon-web-links'
import { Terminal } from '@xterm/xterm'
import '@xterm/xterm/css/xterm.css'
import '../styles/terms.css'
import { useEffect, useRef, type PointerEvent } from 'react'
import { Icon } from '../icons'
import { socket } from '../live/link'
import { mod } from '../menus'
import { get, set, useStore } from '../store'
import { closeTerm, mine, openTerm, toggleDrawer, type Term } from '../terms'
import { Bare } from './Bars'
import { resize } from './Edge'
import { menuUnder } from './Ui'

const LEAST = 140
/** Never so high that the page above is gone. */
const most = () => Math.max(LEAST, innerHeight - 190)

export function Drawer() {
  const terms = useStore((state) => state.terms)
  const project = useStore((state) => state.project)
  const chosen = useStore((state) => state.term)
  const height = useStore((state) => state.sizes.drawer ?? 300)
  const all = mine(terms, project)
  const now = all.find(({ id }) => id === chosen) ?? all.at(-1)
  const from = useRef<{ y: number; height: number } | null>(null)
  const pull = (event: PointerEvent<HTMLDivElement>) => { if (from.current) resize('drawer', Math.round(Math.min(most(), Math.max(LEAST, from.current.height + from.current.y - event.clientY)))) }
  const choose = (event: React.MouseEvent<HTMLButtonElement>) => menuUnder(event.currentTarget, { title: 'New terminal', items: [
    ...get().shells.map(({ id, name }) => ({ label: name, icon: 'terminal' as const, run: () => void openTerm({ shell: id }) })),
    ...(get().agents.length ? ['-' as const, { label: 'Where an agent works', icon: 'folder' as const, sub: get().agents.map((agent) => ({ label: agent.name, icon: agent.icon, detail: agent.title, run: () => void openTerm({ agent: agent.id }) })) }] : []),
  ] })
  return (
    <section className="drawer" aria-label="Terminals" style={{ height: Math.min(height, most()) }}>
      <div className="drawer-edge" role="separator" aria-orientation="horizontal" aria-label="Height of the terminals" aria-valuenow={height} tabIndex={0}
        onPointerDown={(event) => { event.currentTarget.setPointerCapture(event.pointerId); from.current = { y: event.clientY, height: Math.min(height, most()) } }} onPointerMove={pull} onPointerUp={() => { from.current = null }} onPointerCancel={() => { from.current = null }}
        onKeyDown={(event) => { const by = { ArrowUp: 24, ArrowDown: -24 }[event.key]; if (by) { event.preventDefault(); resize('drawer', Math.min(most(), Math.max(LEAST, height + by))) } }} />
      <header>
        <div className="drawer-tabs" role="tablist">{all.map((term) => (
          <span key={term.id} data-on={term === now}>
            <button type="button" role="tab" aria-selected={term === now} title={term.folder} onClick={() => set({ term: term.id })} onAuxClick={(event) => { if (event.button === 1) void closeTerm(term.id) }}><Icon name="terminal" size={16} />{term.name}{term.ended !== null && <small>Ended</small>}</button>
            <button type="button" className="drawer-close" aria-label={`Close ${term.name}`} title="Close it, with everything that runs in it" onClick={() => void closeTerm(term.id)}><Icon name="close" size={14} /></button>
          </span>
        ))}</div>
        <Bare icon="plus" label="New terminal" size={18} onClick={() => void openTerm()} />
        <Bare icon="down" label="Choose a shell or a folder" menu size={16} onClick={choose} />
        <span className="top-space" />
        <Bare icon="minus" label="Put the terminals away. They go on" keys={mod('`')} size={18} onClick={toggleDrawer} />
      </header>
      {now ? <Screen key={now.id} term={now} /> : <p className="none">No terminal is open here.</p>}
    </section>
  )
}

const COLORS = { background: '#0d0d0d', foreground: '#e9e9e9', cursor: '#ffffff', cursorAccent: '#000000', selectionBackground: '#4a4a4a', black: '#1c1c1c', red: '#ff8d81', green: '#6fdc9f', yellow: '#ffcf6b', blue: '#7fb2ff', magenta: '#d8a4ff', cyan: '#6fdcea', white: '#dcdcdc', brightBlack: '#7d7d7d', brightRed: '#ffaaa1', brightGreen: '#94ecba', brightYellow: '#ffdf9a', brightBlue: '#a6caff', brightMagenta: '#e6c4ff', brightCyan: '#9deaf3', brightWhite: '#ffffff' }

function Screen({ term: { id, ended } }: { term: Term }) {
  const box = useRef<HTMLDivElement>(null)
  useEffect(() => {
    const term = new Terminal({ fontFamily: "'Geist Mono Variable', monospace", fontSize: 12.5, lineHeight: 1.25, theme: COLORS, cursorBlink: true, scrollback: 8000, allowProposedApi: false, minimumContrastRatio: 4.5 })
    const fits = new FitAddon()
    term.loadAddon(fits)
    term.loadAddon(new WebLinksAddon((event, url) => { event.preventDefault(); window.open(url, '_blank', 'noopener') }))
    let over = false
    let again = 0
    let tries = 0
    let line: WebSocket | null = null
    // What was there before is only shown. The programs that asked for something then have their answer.
    let old = false
    const bytes = new TextEncoder()
    const send = (what: string | Uint8Array<ArrayBuffer>) => { if (line?.readyState === 1) line.send(what) }
    const size = () => { if (!box.current?.clientHeight) return; fits.fit(); send(JSON.stringify({ cols: term.cols, rows: term.rows })) }
    term.onData((text) => { if (!old) send(bytes.encode(text)) })
    term.onBinary((text) => { if (!old) send(Uint8Array.from(text, (letter) => letter.charCodeAt(0))) })
    term.attachCustomKeyEventHandler((event) => {
      if (event.type !== 'keydown') return true
      const ctrl = event.ctrlKey && !event.altKey && !event.metaKey
      if (ctrl && event.code === 'Backquote') return false
      // Ctrl C copies when something is selected, and stops the program when nothing is. The browser does the pasting.
      if (ctrl && event.code === 'KeyC' && term.hasSelection()) { void navigator.clipboard.writeText(term.getSelection()).catch(() => undefined); term.clearSelection(); event.preventDefault(); return false }
      return !(ctrl && event.code === 'KeyV')
    })
    const open = () => {
      const next = socket(`/terminals/${id}/live`)
      next.binaryType = 'arraybuffer'
      line = next
      next.onopen = () => { tries = 0; size() }
      let before = false
      next.onmessage = ({ data }) => {
        if (typeof data === 'string') {
          if (data === 'over') { over = true; term.options.disableStdin = true; term.options.cursorBlink = false } else { before = true; old = data === 'again'; term.reset() }
          return
        }
        const part = new Uint8Array(data as ArrayBuffer)
        if (before) { before = false; term.write(part, () => { old = false }) } else term.write(part)
      }
      next.onclose = () => { if (!over && tries++ < 20) again = window.setTimeout(open, 900) }
    }
    // The letters have to be there before they are measured.
    let gone = false
    const seen = new ResizeObserver(() => size())
    void document.fonts.load("13.5px 'Geist Mono Variable'").catch(() => undefined).then(() => {
      if (gone || !box.current) return
      term.open(box.current)
      fits.fit()
      seen.observe(box.current)
      open()
      term.focus()
    })
    return () => { gone = true; over = true; clearTimeout(again); seen.disconnect(); line?.close(); term.dispose() }
  }, [id])
  // What is typed here is for the shell, and not for the app around it. Only the key of the drawer goes through.
  useEffect(() => {
    const element = box.current!
    const stop = (event: KeyboardEvent) => { if (!((event.ctrlKey || event.metaKey) && event.code === 'Backquote')) event.stopPropagation() }
    element.addEventListener('keydown', stop)
    return () => element.removeEventListener('keydown', stop)
  }, [])
  return <>
    <div ref={box} className="drawer-screen" />
    {ended !== null && <p className="drawer-ended">It ended{ended ? ` with ${ended}` : ''}.<button type="button" className="text-key" onClick={() => void closeTerm(id).then(() => openTerm())}>Start a new one</button></p>}
  </>
}
