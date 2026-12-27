/** Opening a project: it is one click, and then the person can write. Who does it and how freely is chosen there. */
import { useEffect, useRef, useState } from 'react'
import { ago, at as minuteOf } from '../clock'
import { FOLDERS, PROJECTS } from '../data/projects'
import { makeProject } from '../desk'
import { Icon } from '../icons'
import { ask, link } from '../live/link'
import { trouble } from '../live/sync'
import { Bare } from '../parts/Bars'
import { Nine } from '../parts/Nine'
import { Choice, Key } from '../parts/Ui'
import { set } from '../store'

export function New() {
  return (
    <div className="page scroll new">
      <div className="narrow">
        <header className="new-head"><h1>Open a project</h1><p className="soft">Press one to start chatting in it. Agents work in a copy, so nothing in your folder changes before you say so.</p></header>
        <Finder />
      </div>
    </div>
  )
}

interface Row { name: string; path: string; /** What stands at the end of it. */ note?: string }
interface Place { path: string; up: string | null; home: string; drives: string[]; folders: { name: string; path: string; project: boolean }[] }

/** What was found the last time shows at once, while it looks again. */
let last: Row[] | null = null
const same = (a: string, b: string) => a.replace(/[/\\]+$/, '').toLowerCase() === b.replace(/[/\\]+$/, '').toLowerCase()
const isPath = (text: string) => /^(~|[/\\]|[a-z]:)/i.test(text)
/** A whole drive or everything somebody has is no project, and would be copied for each agent. */
const wide = (place: Place) => !place.up || same(place.path, place.home)
const placeOf = (path: string) => ask<Place>('GET', `/folders?path=${encodeURIComponent(path)}`)

/** Projects to press on, and all other folders behind them. */
export function Finder() {
  const [found, setFound] = useState<Row[] | null>(link.on ? last : FOLDERS.map(({ path, about }) => ({ name: path.split('/').at(-1)!, path, note: about })))
  const [part, setPart] = useState<'found' | 'all'>('found')
  const [at, setAt] = useState<Place | null>(null)
  const [words, setWords] = useState('')
  const [opening, setOpening] = useState('')
  const field = useRef<HTMLInputElement>(null)
  const list = useRef<HTMLUListElement>(null)
  /** Only the folder that was asked for last may show. */
  const asked = useRef(0)
  useEffect(() => {
    if (matchMedia('(hover: hover)').matches) field.current?.focus()
    if (!link.on) return
    let gone = false
    ask<{ name: string; path: string; at: number }[]>('GET', '/folders/near').then((all) => {
      last = all.map(({ name, path, at }) => ({ name, path, note: at ? ago(minuteOf(at)) : undefined }))
      if (gone) return
      setFound(last)
      if (!last.length) show('all')
    }, (why) => { trouble(why); if (!gone) setFound((now) => now ?? []) })
    return () => { gone = true }
  // Once, when it opens.
  // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [])

  const look = (path: string) => {
    const mine = ++asked.current
    void placeOf(path).then((place) => { if (mine !== asked.current) return; setAt(place); setWords(''); list.current?.scrollTo(0, 0) }, trouble)
  }
  const show = (next: 'found' | 'all') => { setPart(next); setWords(''); if (next === 'all' && !at) look('') }
  const open = async (path: string) => {
    if (opening) return
    setOpening(path)
    set({ trouble: null })
    // A path somebody typed may have a ~ in it, or lead nowhere.
    try {
      const place = link.on ? await placeOf(path) : null
      if (place && wide(place)) trouble('That is a whole drive, or everything you have. Choose a folder in it.')
      else await makeProject(place?.path ?? path)
    } catch (why) { trouble(why) }
    setOpening('')
  }

  const text = words.trim()
  const typed = isPath(text)
  const fits = ({ name, path }: Row) => typed || (part === 'found' ? path : name).toLowerCase().includes(text.toLowerCase())
  const rows: Row[] = typed ? [{ name: text.split(/[/\\]/).filter(Boolean).at(-1) ?? text, path: text }] : ((part === 'found' ? found : at?.folders.map(({ name, path, project }) => ({ name, path, note: project ? 'Project' : undefined }))) ?? []).filter(fits)
  const walks = part === 'all' && !typed
  const here = ({ path }: Row) => PROJECTS.some((project) => same(project.path, path))
  const whole = !at || wide(at)
  const waits = typed ? false : part === 'found' ? !found : !at

  return (
    <div className="finder" aria-busy={!!opening}>
      <div className="finder-top">
        <label className="find-in"><Icon name="search" size={18} /><input ref={field} value={words} spellCheck={false} autoComplete="off" placeholder={part === 'found' ? 'Search, or paste a path' : 'Search in this folder, or paste a path'} aria-label="Search, or paste a path" onChange={(event) => setWords(event.target.value)}
          onKeyDown={(event) => { if (event.key !== 'Enter' || !text || !rows[0]) return; event.preventDefault(); if (walks) look(rows[0].path); else void open(rows[0].path) }} /></label>
        {link.on && <Choice label="What to choose from" value={part} onChange={show} options={[{ value: 'found', name: 'Projects', icon: 'chat' }, { value: 'all', name: 'All folders', icon: 'folder' }]} />}
      </div>
      {walks && at && <div className="finder-at">
        <Bare icon="back" label="One folder up" size={18} disabled={!at.up} onClick={() => look(at.up!)} />
        <span title={at.path}><bdi dir="ltr">{at.path}</bdi></span>
        {at.drives.length > 1 && <span className="finder-drives" role="group" aria-label="Drives">{at.drives.map((drive) => <button key={drive} type="button" aria-pressed={at.path.toLowerCase().startsWith(drive.toLowerCase())} onClick={() => look(drive)}>{drive.replace(/\\$/, '')}</button>)}</span>}
        <Key main={!whole} disabled={whole || !!opening} onClick={() => void open(at.path)}>Open this folder</Key>
      </div>}
      <ul ref={list}>
        {rows.map((row, i) => (
          <li key={row.path} data-first={!!text && i === 0}>
            <button type="button" disabled={!!opening} title={walks ? `Look into ${row.name}` : `Open ${row.path}`} onClick={() => { if (walks) look(row.path); else void open(row.path) }}>
              <Icon name="folder" size={20} />
              <span><b>{row.name}</b>{!walks && <small>{row.path}</small>}</span>
              {opening && same(opening, row.path) ? <Nine /> : <small>{here(row) ? 'In Harnex' : row.note}</small>}
            </button>
            {walks && <Key disabled={!!opening} onClick={() => void open(row.path)}>Open</Key>}
          </li>
        ))}
        {waits && <li className="none"><Nine />Looking for your projects</li>}
        {!waits && !rows.length && <li className="none">{text ? `Nothing here is called ${text}.` : part === 'found' ? 'No projects found. Look through all folders instead.' : 'No folders in here.'}</li>}
      </ul>
    </div>
  )
}
