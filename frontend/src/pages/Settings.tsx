import { useState } from 'react'
import { Icon, type IconName } from '../icons'
import { allowed, askLeave } from '../live/alerts'
import { ago, at } from '../clock'
import { link } from '../live/link'
import { lookForUpdate } from '../live/update'
import { mod } from '../menus'
import { Edge } from '../parts/Edge'
import { Choice, Info, Key, Toggle } from '../parts/Ui'
import { UpdateDoes } from '../parts/Update'
import { set, useStore, type State } from '../store'
import { Hearing } from './Hearing'
import { Programs, ProviderPage, Row } from './Programs'
import { Servers } from './Servers'

const PARTS: { id: string; name: string; icon: IconName }[] = [
  { id: 'programs', name: 'Programs', icon: 'terminal' },
  { id: 'provider', name: 'One provider for all', icon: 'key' },
  { id: 'servers', name: 'Servers', icon: 'server' },
  { id: 'agents', name: 'Agents at work', icon: 'shield' },
  { id: 'browser', name: 'Browser', icon: 'globe' },
  { id: 'look', name: 'Look and motion', icon: 'palette' },
  { id: 'canvas', name: 'Canvas', icon: 'sort' },
  { id: 'told', name: 'What you hear about', icon: 'bell' },
  { id: 'sounds', name: 'Sounds', icon: 'sound' },
  { id: 'discord', name: 'Discord', icon: 'user' },
  { id: 'keys', name: 'Keys', icon: 'keyboard' },
  { id: 'updates', name: 'Updates', icon: 'download' },
]

const ABOUT: Record<string, string | undefined> = {
  agents: 'How freely an agent works is set under its chat. A command that deletes a folder, pushes or publishes is asked about every time. Harnex keeps everything on this computer. What agents read goes to their own makers, as it always does.',
  browser: 'Agents share one browser, each with a page of its own. It has none of your sign-ins, and you can take control of a page at any time.',
  discord: 'What is written in chats, tasks and files is never shown. Discord has to be open on this computer.',
}

export function Settings() {
  const part = useStore((state) => state.part)
  const program = useStore((state) => state.program)
  const name = PARTS.find(({ id }) => id === part)?.name
  const about = part && ABOUT[part]
  return (
    <div className="page settings">
      <nav className="settings-list" aria-label="Settings">{PARTS.map(({ id, name, icon }) => <button key={id} type="button" aria-current={id === part ? 'page' : undefined} onClick={() => set({ part: id, program: null })}><Icon name={icon} size={19} />{name}</button>)}</nav>
      <Edge of="settings" at="left" />
      <section key={part + (program ?? '')} className="settings-main"><div className="narrow">
        {part === 'programs' ? <Programs /> : part === 'provider' ? <ProviderPage /> : part === 'servers' ? <Servers /> : <>
          <h1>{name}{about && <Info>{about}</Info>}</h1>
          {part === 'look' && <Look />}{part === 'canvas' && <Board />}{part === 'agents' && <Agents />}{part === 'browser' && <Web />}{part === 'told' && <Told />}{part === 'sounds' && <Hearing />}{part === 'discord' && <Discord />}{part === 'keys' && <Keys />}{part === 'updates' && <Updates />}
        </>}
      </div></section>
    </div>
  )
}

type Switch = 'snap' | 'dots' | 'map' | 'wheelZoom' | 'askRun' | 'calm' | 'stopAtLimit' | 'updates' | 'keepAll' | 'inFolder'
function Switch({ name, about, of, not }: { name: string; about?: string; of: Switch; not?: boolean }) {
  const on = useStore((state) => state[of])
  return <Row name={name} about={about}><Toggle on={not ? !on : on} label={name} onChange={(next) => set({ [of]: not ? !next : next } as Partial<State>)} /></Row>
}

function Look() {
  const size = useStore((state) => state.size)
  return <>
    <div className="dot-try" aria-hidden="true" style={{ backgroundImage: `radial-gradient(#8a8a8a ${1.3 * size}px, transparent ${1.3 * size + 0.4}px)` }} />
    <Row name="Dots" about="How large the dots of the canvas are."><Choice label="Dots" value={size} onChange={(value) => set({ size: value })} options={[{ value: 0.7, name: 'Small' }, { value: 1, name: 'Medium' }, { value: 1.6, name: 'Large' }]} /></Row>
    <Switch of="calm" not name="Motion" about="What you delete falls apart into dots." />
  </>
}
function Board() {
  const style = useStore((state) => state.wireStyle)
  return <>
    <Row name="Wires"><Choice label="Wires" value={style} onChange={(wireStyle) => set({ wireStyle })} options={[{ value: 'step', name: 'Right angles' }, { value: 'straight', name: 'Straight' }, { value: 'curve', name: 'Curved' }]} /></Row>
    <Switch of="snap" name="Snap to the dots" about="Hold Alt while you drag to place something freely." />
    <Switch of="dots" name="Show the dots" />
    <Switch of="map" name="Show the map" />
    <Switch of="wheelZoom" name="Wheel zooms without Ctrl" />
  </>
}
function Agents() {
  const atOnce = useStore((state) => state.atOnce)
  return <>
    <Row name="At work at once" about="The others wait for their turn. Fewer are easier on a small computer."><Choice label="At work at once" value={atOnce} onChange={(atOnce) => set({ atOnce })} options={[{ value: 1, name: '1' }, { value: 2, name: '2' }, { value: 4, name: '4' }, { value: 8, name: '8' }, { value: 0, name: 'All' }]} /></Row>
    <Switch of="stopAtLimit" name="Pause at the limit" about="An agent stops when it has used its tokens for the day." />
    {link.on && <Switch of="inFolder" name="Work right in my folder" about="New chats change your files at once, and you can undo it under Changes. Otherwise each has a copy, and you look first." />}
    {link.on && <Switch of="keepAll" name="Keep everything by itself" about="What an agent changed goes into your project when it is done. You can undo it later under Changes. A race still waits for you." />}
    {!link.on && <Switch of="askRun" name="Ask me before commands run" about="Unless you let an agent run them by itself." />}
  </>
}
function Web() {
  const shows = useStore((state) => state.browserWindow)
  const here = !link.on || link.hello?.browser
  return <>
    {!here && <p className="soft setting-text">There is no Chrome, Edge or Chromium on this computer. Install one of them, and agents can use the web.</p>}
    <Row name="A window of its own" about="The pages also show in a window beside Harnex. Counts from the next time the browser starts."><Toggle on={shows} label="A window of its own" onChange={(browserWindow) => set({ browserWindow })} /></Row>
  </>
}
function Told() {
  const tell = useStore((state) => state.tell)
  const row = (key: keyof State['tell'], name: string, about: string) => <Row name={name} about={about}><Toggle on={tell[key]} label={name} onChange={(on) => set({ tell: { ...tell, [key]: on } })} /></Row>
  const [leave, setLeave] = useState(allowed)
  const outside = tell.outside && leave !== 'denied' && leave !== 'default'
  const no = leave === 'denied' ? 'This browser says no to it. Allow notifications for this page in its settings.' : undefined
  const about = 'You get a notification when you look at another window. Press it to get to the chat.'
  const change = async (on: boolean) => { if (on && leave === 'default') setLeave(await askLeave()); set({ tell: { ...tell, outside: on } }) }
  return <><Row name="Also outside of Harnex" about={about} says={no}><Toggle on={outside} label="Also outside of Harnex" onChange={(on) => void change(on)} /></Row>{row('ask', 'An agent has a question', 'It comes up on every page, with the answers beside it.')}{row('done', 'An agent is done', 'With an answer or with a task. A short line at the bottom that goes away by itself.')}{row('change', 'Something to review', 'A number on Changes and on the bell.')}</>
}
function Discord() {
  const discord = useStore((state) => state.discord)
  return <>
    <Row name="Show on Discord" about="What you do in Harnex and how many agents are at work, below your name. Everybody who sees you there sees it."><Toggle on={discord.on} label="Show on Discord" onChange={(on) => set({ discord: { ...discord, on } })} /></Row>
    {discord.on && <Row name="Name of the project" about="It says which project you are in as well."><Toggle on={discord.project} label="Name of the project" onChange={(project) => set({ discord: { ...discord, project } })} /></Row>}
  </>
}

function Updates() {
  const update = useStore((state) => state.update)
  const [busy, setBusy] = useState(false)
  const look = async () => { setBusy(true); await lookForUpdate(); setBusy(false) }
  if (!link.on) return <p className="soft setting-text">This is the sample. It has nothing to update.</p>
  const about = update?.trouble ?? (update?.latest ? `${update.latest} is out.` : update?.seen ? `This is the newest one. Looked ${ago(at(update.seen))}.` : 'Harnex has not looked for a newer one yet.')
  return <>
    <Row name={`Harnex ${link.hello?.version}`} says={about}>{update?.latest ? <UpdateDoes update={update} /> : <Key disabled={busy} onClick={() => void look()}>{busy ? 'Looking' : 'Look now'}</Key>}</Row>
    <Switch of="updates" name="Look by itself" about="Asks GitHub every few hours while Harnex is open. Nothing about you or your projects goes there." />
  </>
}

const KEYS: { name: string; keys: [string, string][] }[] = [
  { name: 'Everywhere', keys: [['Find anything', mod('K')], ['New chat', mod('J')], ['Show or hide the list', mod('B')], ['Go to a page', 'Alt 1 to 6'], ['Terminal', mod('`')]] },
  { name: 'Chat', keys: [['Send', 'Enter'], ['A new line', '⇧Enter']] },
  { name: 'Canvas', keys: [['Select', 'V'], ['Move the canvas', 'H, or Space and drag'], ['Zoom', 'Ctrl and wheel'], ['Show everything', '1'], ['Zoom to what is selected', '2'], ['Actual size', '0'], ['Select everything', mod('A')], ['Undo', mod('Z')], ['Redo', mod('⇧Z')], ['Duplicate', mod('D')], ['Remove', 'Del'], ['New task', 'T'], ['New note', 'N'], ['Rename', 'F2'], ['Fold', 'F'], ['Lock in place', 'L'], ['Pause', 'P'], ['Tidy up', '⇧A'], ['Snap to the dots', 'G'], ['Show the map', 'M'], ['Show the chat', 'B'], ['Write', '/']] },
  { name: 'Changes', keys: [['Next part', 'J'], ['The part before', 'K'], ['Keep it', 'Y'], ['Undo it', 'X']] },
]
function Keys() {
  const [find, setFind] = useState('')
  const wanted = find.trim().toLowerCase()
  const shown = KEYS.map((group) => ({ ...group, keys: group.keys.filter(([name, key]) => !wanted || name.toLowerCase().includes(wanted) || key.toLowerCase() === wanted) })).filter(({ keys }) => keys.length)
  return <>
    <label className="find-in find-keys"><Icon name="search" size={17} /><input value={find} placeholder="Find a key" aria-label="Find a key" onChange={(event) => setFind(event.target.value)} /></label>
    {shown.map((group) => <section key={group.name} className="key-group"><h2>{group.name}</h2>{group.keys.map(([name, key]) => <div key={name}><span>{name}</span><kbd>{key}</kbd></div>)}</section>)}
    {!shown.length && <p className="none">No key does that.</p>}
  </>
}
