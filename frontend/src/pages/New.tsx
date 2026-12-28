/** Opening a project: it is one click, and then the person can write. Who does it and how freely is chosen there. */
import { useEffect, useRef, useState } from 'react'
import { ago, at as minuteOf } from '../clock'
import { FOLDERS, PROJECTS } from '../data/projects'
import { makeProject } from '../desk'
import { Icon } from '../icons'
import { ask, link } from '../live/link'
import { trouble } from '../live/sync'
import { FILES_IN, mod } from '../menus'
import { Mark } from '../parts/Mark'
import { Nine } from '../parts/Nine'
import { menuAt } from '../parts/Ui'
import { set } from '../store'

export function New() {
  return (
    <div className="page scroll new">
      <div className="new-in"><h1>Open a project</h1><Finder /></div>
    </div>
  )
}

interface Row { name: string; path: string; /** When it was last used. */ note?: string }
interface Place { path: string; up: string | null; home: string }

/** What was found the last time shows at once, while it looks again. */
let last: Row[] | null = null
/** So many are shown large. They are nearly always the ones somebody wants. */
const LARGE = 6
/** Some have hundreds. The rest shows on a press, and the search always looks through all of them. */
const SMALL = 24
const plain = (path: string) => path.replace(/[/\\]+$/, '').toLowerCase()
const same = (a: string, b: string) => plain(a) === plain(b)
const isPath = (text: string) => /^(~|[/\\]|[a-z]:)/i.test(text)
/** The folder it lies in. */
const above = (path: string) => path.replace(/[/\\]+$/, '').replace(/[/\\][^/\\]*$/, '')
/** A whole drive or everything somebody has is no project, and would be copied for each agent. */
const wide = (place: Place) => !place.up || same(place.path, place.home)

/** The projects of this computer to press on. Every other folder is chosen in the system's own window. */
export function Finder() {
  const [found, setFound] = useState<Row[] | null>(link.on ? last : FOLDERS.map(({ path, about }) => ({ name: path.split('/').at(-1)!, path, note: about })))
  const [words, setWords] = useState('')
  const [opening, setOpening] = useState('')
  const [chooses, setChooses] = useState(false)
  const [all, setAll] = useState(false)
  const field = useRef<HTMLInputElement>(null)
  useEffect(() => {
    if (matchMedia('(hover: hover)').matches) field.current?.focus()
    if (!link.on) return
    let gone = false
    ask<{ name: string; path: string; at: number }[]>('GET', '/folders/near').then((near) => {
      last = near.map(({ name, path, at }) => ({ name, path, note: at ? ago(minuteOf(at)) : undefined }))
      if (!gone) setFound(last)
    }, (why) => { trouble(why); if (!gone) setFound((now) => now ?? []) })
    return () => { gone = true }
  }, [])

  const open = async (path: string) => {
    if (opening) return
    setOpening(path)
    set({ trouble: null })
    // A path somebody typed may have a ~ in it, or lead nowhere.
    try {
      const place = link.on ? await ask<Place>('GET', `/folders?path=${encodeURIComponent(path)}`) : null
      if (place && wide(place)) trouble('That is a whole drive, or everything you have. Choose a folder in it.')
      else await makeProject(place?.path ?? path)
    } catch (why) { trouble(why) }
    setOpening('')
  }
  const choose = async () => {
    if (chooses || opening) return
    if (!link.on) { trouble('This is a sample, so no window opens.'); return }
    setChooses(true)
    set({ trouble: null })
    try {
      const { path } = await ask<{ path: string | null }>('POST', '/folders/choose', { from: found?.[0] ? above(found[0].path) : '' })
      setChooses(false)
      if (path) await open(path)
    } catch (why) { setChooses(false); trouble(why) }
  }
  const now = useRef(choose)
  now.current = choose
  useEffect(() => {
    const press = (event: KeyboardEvent) => { if (event.key.toLowerCase() === 'o' && (event.ctrlKey || event.metaKey) && !event.shiftKey && !event.altKey) { event.preventDefault(); void now.current() } }
    addEventListener('keydown', press)
    return () => removeEventListener('keydown', press)
  }, [])

  const text = words.trim()
  const typed = isPath(text)
  const rows: Row[] = typed ? [{ name: text.split(/[/\\]/).filter(Boolean).at(-1) ?? text, path: text }] : (found ?? []).filter(({ path }) => path.toLowerCase().includes(text.toLowerCase()))
  const large = text ? [] : rows.slice(0, LARGE)
  const rest = rows.slice(large.length)
  const few = all ? rest : rest.slice(0, SMALL)
  const here = ({ path }: Row) => PROJECTS.some((project) => same(project.path, path))
  const button = (row: Row, big: boolean, first = false) => (
    <li key={row.path}>
      <button type="button" className={big ? 'spot' : 'spot-row'} disabled={!!opening} data-here={here(row)} data-first={first} title={row.path} onClick={() => void open(row.path)}
        onContextMenu={(event) => menuAt(event, { title: row.name, items: [{ label: 'Open', icon: 'chat', run: () => void open(row.path) }, { label: `Show in ${FILES_IN}`, icon: 'folder', disabled: !link.on, run: () => void ask('POST', '/folders/show', { path: row.path }).catch(trouble) }] })}>
        <Mark of={row.path} left={big} />
        <span><b>{row.name}</b><small>{above(row.path)}</small></span>
        {opening && same(opening, row.path) ? <Nine /> : <time>{here(row) ? 'In Harnex' : row.note}</time>}
      </button>
    </li>
  )

  return (
    <div className="finder" aria-busy={!!opening}>
      <div className="finder-top">
        <label className="find-in"><Icon name="search" size={18} /><input ref={field} value={words} spellCheck={false} autoComplete="off" placeholder="Search, or paste a path" aria-label="Search, or paste a path" onChange={(event) => setWords(event.target.value)}
          onKeyDown={(event) => { if (event.key === 'Enter' && text && rows[0]) { event.preventDefault(); void open(rows[0].path) } }} /></label>
        <button type="button" className="finder-other" disabled={chooses || !!opening} onClick={() => void choose()}><Icon name="folder" size={18} />{chooses ? 'Choose in the window' : opening && !rows.some(({ path }) => same(path, opening)) ? 'Opening' : 'Choose a folder'}<kbd>{mod('O')}</kbd></button>
      </div>
      {!!large.length && <ul className="spots">{large.map((row) => button(row, true))}</ul>}
      {!!rest.length && <section><h2>{typed ? 'This folder' : text ? `${rest.length} found` : 'More on this computer'}</h2><ul className="spot-rows">{few.map((row, i) => button(row, false, !!text && i === 0))}</ul>{few.length < rest.length && <button type="button" className="key finder-all" onClick={() => setAll(true)}>Show all {rest.length}</button>}</section>}
      {!found && !typed && <p className="none"><Nine />Looking for your projects</p>}
      {found && !rows.length && <p className="none">{text ? `No project is called ${text}.` : 'No projects found on this computer. Choose a folder.'}</p>}
    </div>
  )
}
