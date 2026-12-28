/** All files of the project as a tree. The one that is picked is shown beside it. */
import { useCallback, useEffect, useMemo, useRef, useState, type KeyboardEvent } from 'react'
import type { Id } from '../crew'
import { go } from '../desk'
import { Icon } from '../icons'
import { ask } from '../live/link'
import { at, trouble } from '../live/sync'
import { Bare } from '../parts/Bars'
import { Later, cut, pieces, widest } from '../parts/Later'
import { Loading } from '../parts/Loading'
import { Media, iconOf, openPath, seenAs, srcOf } from '../parts/Look'
import { sizeOf } from '../parts/Picture'
import { Edge } from '../parts/Edge'
import { menuAt, tint } from '../parts/Ui'
import { Copy } from '../parts/Words'
import { anyOf, nameOf, set, useStore } from '../store'

interface Listed { path: string; size: number }
/** Something an agent changed that is not in the project yet. */
interface Waits { by: Id; how: string; change: string }
interface Folder { name: string; path: string; folders: Map<string, Folder>; files: Listed[]; waits: number }

const MOST_ROWS = 400
const MOST_TEXT = 16_000_000
/** Up to so many lines a text is there in one piece, so that it can be searched and picked as a whole. */
const WHOLE = 2000
const LATER = { new: 'New', gone: 'Goes away', changed: 'Changed' } as Record<string, string>
const nameIn = (path: string) => path.slice(path.lastIndexOf('/') + 1)
const byName = (a: string, b: string) => a.localeCompare(b, undefined, { numeric: true, sensitivity: 'base' })

function folderOf(files: Listed[], waits: Map<string, Waits>): Folder {
  const root: Folder = { name: '', path: '', folders: new Map(), files: [], waits: 0 }
  for (const file of files) {
    const names = file.path.split('/')
    const more = waits.has(file.path) ? 1 : 0
    let folder = root
    for (const name of names.slice(0, -1)) {
      let next = folder.folders.get(name)
      if (!next) folder.folders.set(name, next = { name, path: folder.path ? `${folder.path}/${name}` : name, folders: new Map(), files: [], waits: 0 })
      next.waits += more
      folder = next
    }
    folder.files.push(file)
  }
  return root
}
const above = (path: string) => path.split('/').slice(0, -1).map((_, i, all) => all.slice(0, i + 1).join('/'))

/** Which folders are open, for as long as the app is. */
const opened = new Map<string, Set<string>>()

export function Tree({ find }: { find: string }) {
  const project = useStore((state) => state.project)
  const changes = useStore((state) => state.changes)
  const place = useStore((state) => state.place)
  const [list, setList] = useState<{ files: Listed[]; more: boolean } | null>(null)
  const [open, setOpen] = useState(() => opened.get(project) ?? new Set<string>())
  const [round, setRound] = useState(0)
  const turn = useRef(0)
  const box = useRef<HTMLDivElement>(null)
  const look = useCallback(async () => {
    const mine = ++turn.current
    try {
      const next = await ask<{ files: Listed[]; more: boolean }>('GET', at('/tree'))
      if (mine === turn.current) { setList(next); setRound(mine) }
    } catch (why) { if (mine === turn.current) trouble(why) }
  }, [])
  // Looked at again when something was changed or kept, and when the person comes back from another program.
  useEffect(() => { void look() }, [look, changes, project])
  useEffect(() => { const on = () => void look(); addEventListener('focus', on); return () => removeEventListener('focus', on) }, [look])
  useEffect(() => { opened.set(project, open) }, [project, open])
  useEffect(() => { if (place) setOpen((old) => new Set([...old, ...above(place.path)])) }, [place])
  const shown = !!list
  useEffect(() => { if (shown && place) box.current?.querySelector('[aria-current="true"]')?.scrollIntoView({ block: 'nearest' }) }, [shown, place])

  const waits = useMemo(() => new Map(changes.filter(({ state }) => state === 'open').flatMap((change) => change.files.map((file): [string, Waits] => [file.path, { by: change.by, how: file.how ?? 'changed', change: change.id }]))), [changes])
  const files = useMemo(() => { const there = new Set(list?.files.map(({ path }) => path)); return [...list?.files ?? [], ...[...waits.keys()].filter((path) => !there.has(path)).map((path) => ({ path, size: -1 }))] }, [list, waits])
  const root = useMemo(() => folderOf(files, waits), [files, waits])
  const words = find.trim().toLowerCase()
  const hits = useMemo(() => (words ? files.filter(({ path }) => path.toLowerCase().includes(words)).sort((a, b) => Number(!nameIn(a.path).toLowerCase().includes(words)) - Number(!nameIn(b.path).toLowerCase().includes(words)) || byName(a.path, b.path)) : []), [files, words])

  const fold = (path: string) => setOpen((old) => { const next = new Set(old); if (!next.delete(path)) next.add(path); return next })
  const onKey = (event: KeyboardEvent<HTMLDivElement>) => {
    const rows = [...event.currentTarget.querySelectorAll<HTMLButtonElement>('.leaf')]
    const here = rows.indexOf(document.activeElement as HTMLButtonElement)
    if (here < 0) return
    const row = rows[here]
    const is = row.getAttribute('aria-expanded')
    if (event.key === 'ArrowDown') rows[here + 1]?.focus()
    else if (event.key === 'ArrowUp') rows[here - 1]?.focus()
    else if (event.key === 'ArrowRight' && is === 'false' || event.key === 'ArrowLeft' && is === 'true') row.click()
    else return
    event.preventDefault()
  }
  const leaf = (file: Listed, deep: number, whole?: boolean) => {
    const wait = waits.get(file.path)
    return (
      <button key={file.path} type="button" className="leaf" style={{ paddingLeft: 12 + deep * 18 }} aria-current={place?.path === file.path} title={file.path} onClick={() => set({ place: { path: file.path, by: wait?.by } })}
        onContextMenu={(event) => menuAt(event, { title: nameIn(file.path), items: [
          { label: 'Open', icon: iconOf(file.path), run: () => openPath(file.path, wait?.by) },
          { label: 'Look at the change', icon: 'review', disabled: !wait, run: () => void go('review', { change: wait!.change }) },
          { label: 'Copy its path', icon: 'copy', run: () => void navigator.clipboard.writeText(file.path) },
          { label: 'Save a copy', icon: 'download', run: () => save(file.path, wait?.by) },
        ] })}>
        <Icon name={iconOf(file.path)} size={17} /><span>{whole ? <>{nameIn(file.path)}<small>{file.path.slice(0, -nameIn(file.path).length)}</small></> : nameIn(file.path)}</span>
        {wait && <em style={tint(anyOf(wait.by)?.color ?? '#fff')} title={`By ${nameOf(wait.by)}, not in the project yet`}><Icon name={anyOf(wait.by)?.icon ?? 'cpu'} size={14} />{LATER[wait.how]}</em>}
      </button>
    )
  }
  const inside = (folder: Folder, deep: number) => {
    const folders = [...folder.folders.values()].sort((a, b) => byName(a.name, b.name))
    const files = folder.files.toSorted((a, b) => byName(a.path, b.path))
    return <>
      {folders.map((each) => {
        const is = open.has(each.path)
        return (
          <div key={each.path}>
            <button type="button" className="leaf leaf-folder" style={{ paddingLeft: 12 + deep * 18 }} aria-expanded={is} title={each.path} onClick={() => fold(each.path)}><Icon name={is ? 'down' : 'right'} size={11} /><Icon name="folder" size={17} /><span>{each.name}</span>{each.waits > 0 && !is && <em>{each.waits} changed</em>}</button>
            {is && inside(each, deep + 1)}
          </div>
        )
      })}
      {files.slice(0, MOST_ROWS).map((file) => leaf(file, deep))}
      {files.length > MOST_ROWS && <p className="none">And {files.length - MOST_ROWS} more. Use "Find a file" for those.</p>}
    </>
  }
  const size = place && files.find(({ path }) => path === place.path)?.size
  return (
    <div className="tree" data-open={!!place}>
      <div className="tree-list" ref={box} onKeyDown={onKey}>
        {!list ? <Loading>Looking for files</Loading> : words ? <>
          {hits.slice(0, MOST_ROWS).map((file) => leaf(file, 0, true))}
          {!hits.length && <p className="none">No file fits that.</p>}
          {hits.length > MOST_ROWS && <p className="none">And {hits.length - MOST_ROWS} more. Write a bit more of the name.</p>}
        </> : files.length ? inside(root, 0) : <p className="none">This project is empty. What agents make shows up here.</p>}
        {list?.more && <p className="none">This project has very many files. The deepest ones are not listed.</p>}
      </div>
      <Edge of="tree" at="left" />
      {place ? <Preview key={`${place.path} ${place.by}`} path={place.path} by={place.by} size={size ?? -1} round={round} wait={waits.get(place.path)} />
        : <section className="preview preview-none"><Icon name="file" size={42} /><p>Pick a file to see it here.</p></section>}
    </div>
  )
}

function save(path: string, by?: Id) { const way = document.createElement('a'); way.href = srcOf(path, by); way.download = nameIn(path); way.click() }

type Text = { text: string } | { no: string }
function Preview({ path, by, size, round, wait }: { path: string; by?: Id; size: number; round: number; wait?: Waits }) {
  const media = seenAs(path)
  const [what, setWhat] = useState<Text | null>(null)
  const [large, setLarge] = useState(false)
  useEffect(() => {
    if (media) return
    const stop = new AbortController()
    if (size > MOST_TEXT) { setWhat({ no: 'This file is too large to show here.' }); return }
    fetch(srcOf(path, by), { signal: stop.signal }).then(async (answer): Promise<Text> => {
      if (answer.status === 404) return { no: 'This file is not there any more.' }
      if (!answer.ok) return { no: 'This file could not be read.' }
      if (!answer.headers.get('content-type')?.startsWith('text/')) { void answer.body?.cancel(); return { no: 'This kind of file cannot be shown here.' } }
      return { text: await answer.text() }
    }).then(setWhat, () => { if (!stop.signal.aborted) setWhat({ no: 'This file could not be read.' }) })
    return () => stop.abort()
  }, [path, by, media, size, round])
  useEffect(() => { if (!large) return; const onKey = (event: globalThis.KeyboardEvent) => { if (event.key === 'Escape') setLarge(false) }; addEventListener('keydown', onKey); return () => removeEventListener('keydown', onKey) }, [large])
  const text = what && 'text' in what ? what.text : null
  const lines = useMemo(() => (text === null ? [] : text.replace(/\n$/, '').split('\n')), [text])
  const cuts = useMemo(() => pieces(lines.length, WHOLE, 200), [lines])
  const wide = useMemo(() => (cuts.length > 1 ? { minWidth: `calc(${widest(lines) + String(lines.length).length}ch + 60px)` } : undefined), [cuts, lines])
  return (
    <section className="preview" aria-label={path}>
      <header>
        <Icon name={iconOf(path)} size={19} /><span><b>{nameIn(path)}</b><small>{path.includes('/') && path.slice(0, path.lastIndexOf('/'))}{size >= 0 && !wait && `${path.includes('/') ? ', ' : ''}${sizeOf(size)}`}</small></span>
        {text !== null && <Copy text={text} />}
        <Bare icon="download" label="Save a copy" size={19} onClick={() => save(path, by)} /><Bare icon="close" label="Close" size={20} onClick={() => set({ place: null })} />
      </header>
      {wait && <button type="button" className="preview-wait" onClick={() => void go('review', { change: wait.change })}><Icon name={anyOf(wait.by)?.icon ?? 'cpu'} size={17} /><span>{wait.how === 'gone' ? `${nameOf(wait.by)} wants to delete this file.` : wait.how === 'new' ? `${nameOf(wait.by)} made this file. It is not in your project yet.` : `This is how ${nameOf(wait.by)} changed it. Your project still has the old one.`}</span><b>Look at the change</b></button>}
      {media ? <div className="preview-media"><Media key={round} path={path} by={by} onOpen={() => setLarge(true)} /><p className="soft">This file cannot be shown.</p></div>
        : !what ? <Loading />
        : text !== null ? text ? <div className="preview-text" tabIndex={0}><div style={wide}>{cuts.map(([from, to]) => (
          <Later key={from} className="preview-piece" first={!from} height={`${to - from}lh`}>{() => <><pre aria-hidden="true" style={{ minWidth: `calc(${String(lines.length).length}ch + 26px)` }}>{Array.from({ length: to - from }, (_, i) => from + i + 1).join('\n')}</pre><pre>{lines.slice(from, to).map(cut).join('\n')}</pre></>}</Later>
        ))}</div></div> : <p className="none">This file is empty.</p>
        : <div className="preview-none"><Icon name="file" size={42} /><p>{'no' in what && what.no}</p></div>}
      {large && <button type="button" className="large" aria-label="Close" onClick={() => setLarge(false)}><img src={srcOf(path, by)} alt={nameIn(path)} /></button>}
    </section>
  )
}
