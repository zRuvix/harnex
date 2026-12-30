import { useEffect, useRef, useState, type DragEvent, type PointerEvent } from 'react'
import { putFile } from '../actions'
import { ago } from '../clock'
import { YOU, type Agent, type Id } from '../crew'
import { go } from '../desk'
import { crumble } from '../fx'
import { Icon } from '../icons'
import { Bare } from '../parts/Bars'
import { isPicture, kindOf, sizeOf } from '../parts/Picture'
import { link } from '../live/link'
import { Tree } from './Tree'
import { Edge } from '../parts/Edge'
import { Choice, Info, Key, Name, menuAt, tint } from '../parts/Ui'
import { addFiles, readWords, removeFile, writeFact } from '../shelf'
import { anyOf, get, nameOf, set, useStore, type Fact, type SharedFile } from '../store'
import { share } from '../story'

/** The files of the project, what agents gave to each other, and what all of them know. */
export function Shared() {
  const files = useStore((state) => state.files)
  const facts = useStore((state) => state.facts)
  const agents = useStore((state) => state.agents)
  const wanted = useStore((state) => state.file)
  const place = useStore((state) => state.place)
  const [view, setView] = useState<'tree' | 'files' | 'facts'>(link.on && wanted === null ? 'tree' : 'files')
  const [only, setOnly] = useState<Id | null>(null)
  const [find, setFind] = useState('')
  const [drop, setDrop] = useState<Id | 'shelf' | null>(null)
  const choose = useRef<HTMLInputElement>(null)
  useEffect(() => { if (wanted !== null) setView('files') }, [wanted])
  useEffect(() => { if (place) setView('tree') }, [place])
  const words = find.trim().toLowerCase()
  const shown = files.filter((file) => (!words || `${file.name} ${file.note}`.toLowerCase().includes(words)) && (!only || file.by === only || file.to.includes(only))).toReversed()
  const open = files.find(({ id }) => id === wanted)
  const over = (event: DragEvent) => { if (!event.dataTransfer.types.includes('Files')) return; event.preventDefault(); setDrop((event.target as Element).closest<HTMLElement>('[data-lane]')?.dataset.lane ?? 'shelf') }
  return (
    <div className="page tasks-page shared-page" data-open={!!open && view === 'files'} onDragOver={over} onDragLeave={(event) => { if (!event.currentTarget.contains(event.relatedTarget as Node)) setDrop(null) }} onDrop={(event) => { event.preventDefault(); void addFiles(event.dataTransfer.files, drop && drop !== 'shelf' ? drop : undefined); setDrop(null); setView('files') }}>
      <section className="board">
        <header className="page-head">
          <h1>Files</h1>
          <Choice label="What to show" value={view} onChange={setView} options={[...(link.on ? [{ value: 'tree' as const, name: 'Project', icon: 'folder' as const }] : []), { value: 'files', name: 'Shared', icon: 'picture' }, { value: 'facts', name: 'What everyone knows', icon: 'bulb' }]} />
          {view !== 'facts' && <>
            <label className="find-in"><Icon name="search" size={17} /><input value={find} placeholder="Find a file" aria-label="Find a file" onChange={(event) => setFind(event.target.value)} /></label>
            {view === 'files' && <Key icon="plus" onClick={() => choose.current?.click()}>Add a file</Key>}
            <input ref={choose} type="file" multiple hidden onChange={(event) => { void addFiles([...event.target.files ?? []]); event.target.value = '' }} />
          </>}
        </header>
        {view === 'tree' ? <Tree find={find} /> : view === 'facts' ? <Facts facts={facts} /> : <>
          <Dock agents={agents} files={files} only={only} drop={drop} onOnly={setOnly} />
          <div className="shelf" data-drop={drop === 'shelf'}>
            {shown.map((file) => <Tile key={file.id} file={file} open={file.id === wanted} />)}
            {!shown.length && <p className="none">{files.length ? 'No file fits that.' : 'Nothing is shared yet. Pictures and files that agents make show up here. You can also drop one of your own.'}</p>}
          </div>
        </>}
      </section>
      {open && view === 'files' && <One key={open.id} file={open} agents={agents} />}
    </div>
  )
}

/** Press one to see only what they made or got. Let a file go over one to give it to them. */
function Dock({ agents, files, only, drop, onOnly }: { agents: Agent[]; files: SharedFile[]; only: Id | null; drop: string | null; onOnly: (id: Id | null) => void }) {
  const over = useStore((state) => state.over)
  const carry = useStore((state) => !!state.carry)
  return (
    <div className="dock" role="group" aria-label="Show the files of" data-carry={carry || !!drop}>
      <button type="button" className="dock-one" aria-pressed={!only} onClick={() => onOnly(null)}><Icon name="team" size={22} /><span><b>Everyone</b><small>{files.length} {files.length === 1 ? 'file' : 'files'}</small></span></button>
      {agents.map((agent) => {
        const made = files.filter(({ by }) => by === agent.id).length
        const got = files.filter(({ to }) => to.includes(agent.id)).length
        const here = over === agent.id || drop === agent.id
        return (
          <button key={agent.id} type="button" className="dock-one" data-lane={agent.id} data-over={here} aria-pressed={only === agent.id} style={tint(agent.color)} onClick={() => onOnly(only === agent.id ? null : agent.id)}>
            <Icon name={agent.icon} size={22} /><span><b>{agent.name}</b><small>{here ? 'Let go to give it' : made || got ? `Made ${made}, got ${got}` : 'Nothing yet'}</small></span>
          </button>
        )
      })}
    </div>
  )
}

const fileMenu = (file: SharedFile, element?: Element) => ({ title: file.name, items: [
  { label: 'Open', icon: kindOf(file.mime), run: () => set({ file: file.id }) },
  { label: 'Give to', icon: 'swap' as const, disabled: !get().agents.length, sub: get().agents.map((agent) => ({ label: agent.name, icon: agent.icon, color: agent.color, checked: file.by === agent.id || file.to.includes(agent.id), run: () => void share(YOU, agent.id, file.id) })) },
  { label: 'Put it on the canvas', icon: 'sort' as const, run: () => void go('canvas').then(() => putFile(file.id)) },
  { label: 'Save a copy', icon: 'download' as const, run: () => save(file) },
  '-' as const,
  { label: 'Take off the shelf', icon: 'trash' as const, danger: true, run: () => { crumble(element, anyOf(file.by)?.color ?? '#3a3a3a'); removeFile(file.id) } },
] })
function save(file: SharedFile) { const way = document.createElement('a'); way.href = file.src; way.download = file.name; way.click() }

/** Press to open, drag onto somebody to give it to them. */
function Tile({ file, open }: { file: SharedFile; open: boolean }) {
  const start = useRef<{ x: number; y: number; moved: boolean } | null>(null)
  const end = () => { start.current = null; set({ carry: null, over: null }) }
  useEffect(() => { if (!isPicture(file)) void readWords(file) }, [file.id])
  const maker = anyOf(file.by)
  return (
    <button type="button" className="tile" data-open={open} style={tint(maker?.color ?? '#fff')} aria-label={`${file.name}, from ${nameOf(file.by)}`}
      onPointerDown={(event: PointerEvent<HTMLElement>) => { if (event.button || event.pointerType === 'touch') return; start.current = { x: event.clientX, y: event.clientY, moved: false }; event.currentTarget.setPointerCapture(event.pointerId) }}
      onPointerMove={(event) => {
        const from = start.current
        if (!from) return
        from.moved ||= Math.hypot(event.clientX - from.x, event.clientY - from.y) > 6
        if (!from.moved) return
        const over = document.elementsFromPoint(event.clientX, event.clientY).map((element) => element.closest<HTMLElement>('[data-lane]')?.dataset.lane).find(Boolean) ?? null
        set({ carry: { id: file.id, title: file.name, x: event.clientX, y: event.clientY, over }, over })
      }}
      onPointerUp={() => { const { over } = get(); if (start.current?.moved && over) void share(YOU, over, file.id); const moved = start.current?.moved; end(); if (moved) start.current = { x: 0, y: 0, moved: true } }}
      onPointerCancel={end}
      onClick={() => { const moved = start.current?.moved; start.current = null; if (!moved) set({ file: open ? null : file.id }) }}
      onContextMenu={(event) => { end(); menuAt(event, fileMenu(file, event.currentTarget)) }}>
      <span className="tile-in">{isPicture(file) ? <img src={file.src} alt="" loading="lazy" draggable={false} /> : file.words ? <code>{file.words.slice(0, 420)}</code> : <Icon name={kindOf(file.mime)} size={40} />}</span>
      <b>{file.name}</b>
      <Way file={file} />
    </button>
  )
}

/** Who made it, and who has it now. */
function Way({ file }: { file: SharedFile }) {
  return (
    <span className="tile-way" title={`From ${nameOf(file.by)}${file.to.length ? ` to ${file.to.map(nameOf).join(', ')}` : ''}`}>
      <span style={{ color: anyOf(file.by)?.color ?? '#fff' }}><Icon name={anyOf(file.by)?.icon ?? 'user'} size={16} /></span>
      {file.to.length > 0 && <i className="leg-dots"><i style={{ width: '100%' }} /></i>}
      {file.to.slice(-4).map((id) => <span key={id} style={{ color: anyOf(id)?.color ?? '#fff' }}><Icon name={anyOf(id)?.icon ?? 'user'} size={16} /></span>)}
      <small>{ago(file.at)}</small>
    </span>
  )
}

function One({ file, agents }: { file: SharedFile; agents: Agent[] }) {
  const [large, setLarge] = useState(false)
  const task = useStore((state) => state.tasks.find(({ id }) => id === file.task))
  useEffect(() => { void readWords(file) }, [file.id])
  const close = () => set({ file: null })
  useEffect(() => { if (!large) return; const onKey = (event: KeyboardEvent) => { if (event.key === 'Escape') setLarge(false) }; addEventListener('keydown', onKey); return () => removeEventListener('keydown', onKey) }, [large])
  return (
    <>
      <div className="side-back" onPointerDown={close} />
      <aside className="side one-task one-file" aria-label={file.name} style={tint(anyOf(file.by)?.color ?? '#fff')}>
        <div className="side-top"><span><Name id={file.by} size={18} /><small>{ago(file.at)}</small></span><span><Bare icon="sort" label="Put it on the canvas" size={19} onClick={() => void go('canvas').then(() => putFile(file.id))} /><Bare icon="download" label="Save a copy" size={19} onClick={() => save(file)} /><Bare icon="close" label="Close" size={20} onClick={close} /></span></div>
        {isPicture(file) ? <button type="button" className="look" aria-label="Show it large" onClick={() => setLarge(true)}><img src={file.src} alt={file.note || file.name} /></button> : file.words !== undefined ? <pre className="look look-words">{file.words}</pre> : <span className="look look-none"><Icon name={kindOf(file.mime)} size={54} /></span>}
        <h1>{file.name}</h1>
        {file.note && <p className="soft">{file.note}</p>}
        <p className="soft file-facts">{sizeOf(file.size)}{file.w && file.h ? `, ${file.w} by ${file.h}` : ''}</p>
        {task && <button type="button" className="text-key" onClick={() => void go('tasks', { task: task.id })}>Made for "{task.title}"</button>}
        <h2>Give it to</h2>
        <div className="hand-to">{agents.map((agent) => { const has = file.by === agent.id || file.to.includes(agent.id); return <button key={agent.id} type="button" className="key" data-has={has} style={tint(agent.color)} title={has ? `${agent.name} has it already` : undefined} onClick={() => void share(YOU, agent.id, file.id)}><Icon name={agent.icon} size={17} />{agent.name}{has && <Icon name="check" size={14} />}</button> })}{!agents.length && <p className="none">Nobody is connected.</p>}</div>
        <h2>Where it went</h2>
        <ol className="steps">
          <li style={tint(anyOf(file.by)?.color ?? '#fff')}><i /><b>{nameOf(file.by)}</b><small>{file.by === YOU ? 'added it' : 'made it'}, {ago(file.at)}</small></li>
          {file.to.map((id) => <li key={id} style={tint(anyOf(id)?.color ?? '#fff')}><i /><b>{nameOf(id)}</b><small>got it</small></li>)}
        </ol>
        <div className="side-end"><Key icon="trash" onClick={(event) => { crumble(event.currentTarget.closest('.one-task'), '#1c1c1c'); removeFile(file.id) }}>Take off the shelf</Key></div>
      </aside>
      <Edge of="task" at="right" />
      {large && <button type="button" className="large" aria-label="Close" onClick={() => setLarge(false)}><img src={file.src} alt={file.note || file.name} /></button>}
    </>
  )
}

/** Short things that every agent reads before it starts, so that nobody has to say them twice. */
function Facts({ facts }: { facts: Fact[] }) {
  const [adds, setAdds] = useState(false)
  return (
    <div className="facts">
      <p className="soft">Every agent reads these<Info>They read them before they start and write down what they find out. You can change all of it.</Info></p>
      <ul>
        {facts.toSorted((a, b) => b.at - a.at).map((fact) => <FactRow key={fact.key} fact={fact} />)}
        {adds && <FactRow fact={null} onDone={() => setAdds(false)} />}
      </ul>
      {!adds && <Key icon="plus" onClick={() => setAdds(true)}>Write something down</Key>}
    </div>
  )
}
function FactRow({ fact, onDone }: { fact: Fact | null; onDone?: () => void }) {
  const [edits, setEdits] = useState(!fact)
  const [key, setKey] = useState(fact?.key ?? '')
  const [text, setText] = useState(fact?.text ?? '')
  const end = () => { setEdits(false); onDone?.() }
  if (!edits && fact) return (
    <li className="fact" onContextMenu={(event) => menuAt(event, { title: fact.key, items: [{ label: 'Change it', icon: 'pen', run: () => setEdits(true) }, { label: 'Take it out', icon: 'trash', danger: true, run: () => writeFact(fact.key, '') }] })}>
      <span><b>{fact.key}</b><p>{fact.text}</p><small><Name id={fact.by} size={14} />{ago(fact.at)}</small></span>
      <Bare icon="pen" label={`Change ${fact.key}`} size={18} onClick={() => { setKey(fact.key); setText(fact.text); setEdits(true) }} /><Bare icon="trash" label={`Take out ${fact.key}`} size={18} onClick={(event) => { crumble(event.currentTarget.closest('li'), '#3a3a3a'); writeFact(fact.key, '') }} />
    </li>
  )
  return (
    <li className="fact"><form onSubmit={(event) => { event.preventDefault(); if (key.trim() && text.trim()) { writeFact(key.trim(), text.trim(), fact?.key); end() } }}>
      <input className="field small" autoFocus={!fact} value={key} maxLength={60} placeholder="What is it about?" aria-label="What it is about" onChange={(event) => setKey(event.target.value)} />
      <textarea className="field area" rows={3} value={text} maxLength={2000} placeholder="What should everybody know?" aria-label="What everybody should know" onChange={(event) => setText(event.target.value)} />
      <span className="keys"><Key type="submit" main icon="check" disabled={!key.trim() || !text.trim()}>Write it down</Key><Key onClick={end}>Not now</Key></span>
    </form></li>
  )
}
