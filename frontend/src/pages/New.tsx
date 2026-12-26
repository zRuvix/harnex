import { useEffect, useState } from 'react'
import { ACCESS, FOUND } from '../crew'
import { FOLDERS, PROJECTS } from '../data/projects'
import { go, makeProject, usual } from '../desk'
import { Icon } from '../icons'
import { ask as fetchIt, link } from '../live/link'
import { trouble } from '../live/sync'
import { Bare } from '../parts/Bars'
import { Choice, Key } from '../parts/Ui'

/** A folder, whoever should be in it, and the first thing to do. */
export function New() {
  const [path, setFolder] = useState(link.on ? '' : FOLDERS[0].path)
  const here = FOUND.filter(({ missing }) => !missing)
  const [apps, setApps] = useState<string[]>(() => { const first = usual(); return first ? [first.id] : [] })
  const [first, setFirst] = useState('')
  const [access, setAccess] = useState<(typeof ACCESS)[number]['id']>('edits')
  const taken = PROJECTS.some((project) => project.path === path)
  const names = apps.map((app) => FOUND.find(({ id }) => id === app)?.app)
  return (
    <form className="page scroll new" onSubmit={(event) => { event.preventDefault(); if (path && !taken) void makeProject(path, apps, first, ACCESS.find(({ id }) => id === access)!.may) }}>
      <div className="narrow">
        <h1>Add a project</h1>
        <fieldset>
          <legend>Which folder?</legend>
          <Folders value={path} onChange={setFolder} />
          {taken && <p className="oops">That folder is a project already. Choose another one.</p>}
        </fieldset>
        <fieldset>
          <legend>Who should be in it?</legend>
          <div className="start-apps">
            {here.map((each) => <button key={each.id} type="button" role="checkbox" aria-checked={apps.includes(each.id)} onClick={() => setApps((now) => (now.includes(each.id) ? now.filter((id) => id !== each.id) : [...now, each.id]))}><Icon name={each.icon} size={26} /><b>{each.app}</b></button>)}
          </div>
          <p className="soft">{apps.length > 1 ? `${names.slice(0, -1).join(', ')} and ${names.at(-1)} each get a chat and a copy of their own, and they can share with each other.` : 'You can add more of them at any time.'}</p>
        </fieldset>
        <fieldset>
          <legend>How freely may they work?</legend>
          <Choice label="Access" value={access} onChange={setAccess} options={ACCESS.map(({ id, name, icon }) => ({ value: id, name, icon }))} />
          <p className="soft">{ACCESS.find(({ id }) => id === access)?.about}. You can change it in every chat.</p>
        </fieldset>
        {apps.length > 0 && <fieldset>
          <legend>What comes first?</legend>
          <textarea className="field area" rows={2} aria-label="The first message" value={first} maxLength={60_000} placeholder={`The first message to ${names[0]}. Leave it empty to start later`} onChange={(event) => setFirst(event.target.value)} />
        </fieldset>}
        <div className="keys"><Key type="submit" main icon="plus" disabled={taken || !path}>Add it</Key><Key onClick={() => void go('home')}>Not now</Key></div>
      </div>
    </form>
  )
}

interface Place { path: string; up: string | null; folders: { name: string; path: string; project: boolean }[] }

/** Folders to choose from. The real ones are looked through one level at a time. */
function Folders({ value, onChange }: { value: string; onChange: (path: string) => void }) {
  const [at, setAt] = useState<Place | null>(null)
  const [typed, setTyped] = useState('')
  const look = (path: string) => fetchIt<Place>('GET', `/folders?path=${encodeURIComponent(path)}`).then((place) => { setAt(place); setTyped('') }, trouble)
  useEffect(() => { if (link.on) void look('') }, [])
  const field = <><label className="sr" htmlFor="own">A path</label><input id="own" className="field small" value={typed} placeholder="Or type a path, like ~/code/my-app" spellCheck={false} onChange={(event) => { setTyped(event.target.value); if (!link.on) onChange(event.target.value.trim() || FOLDERS[0].path) }} onKeyDown={(event) => { if (event.key === 'Enter' && link.on && typed.trim()) { event.preventDefault(); void fetchIt<Place>('GET', `/folders?path=${encodeURIComponent(typed.trim())}`).then((place) => { setAt(place); setTyped(''); onChange(place.path) }, trouble) } }} /></>
  if (!link.on) return <><div className="picks">{FOLDERS.map((each) => <button key={each.path} type="button" className="pick" aria-pressed={value === each.path} onClick={() => { onChange(each.path); setTyped('') }}><Icon name="folder" size={20} /><span><b>{each.path.split('/').at(-1)}</b><small>{each.about}</small></span></button>)}</div>{field}</>
  return (
    <div className="places">
      <p className="places-at"><Bare icon="back" label="One folder up" size={18} disabled={!at?.up} onClick={() => void look(at!.up!)} /><span title={at?.path}><bdi dir="ltr">{at?.path ?? 'Looking'}</bdi></span>{at && <Key on={value === at.path} icon="check" onClick={() => onChange(at.path)}>{value === at.path ? 'This one' : 'Take this folder'}</Key>}</p>
      <ul>
        {at?.folders.map((each) => <li key={each.path} data-on={value === each.path}><button type="button" aria-pressed={value === each.path} onClick={() => onChange(each.path)} onDoubleClick={() => void look(each.path)}><Icon name="folder" size={18} /><b>{each.name}</b>{each.project && <small>A project</small>}</button><Bare icon="right" label={`Look into ${each.name}`} size={16} onClick={() => void look(each.path)} /></li>)}
        {at && !at.folders.length && <li className="none">No folders in here.</li>}
      </ul>
      {field}
    </div>
  )
}
