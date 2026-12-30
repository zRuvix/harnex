/** Where the person writes, with everything that decides how it is answered right under it. */
import { useEffect, useLayoutEffect, useRef, useState, type ReactNode } from 'react'
import { ACCESS, accessOf, type Agent, type Id, type Rights } from '../crew'
import { go } from '../desk'
import { chosenIn, harnessOf, nameFor, turn } from '../data/harnesses'
import { Icon } from '../icons'
import { shareItems } from '../menus'
import { addFiles } from '../shelf'
import { agentOf, changeAgent, set, useStore } from '../store'
import { link } from '../live/link'
import { warmAgent } from '../live/warm'
import { stop, tell } from '../story'
import { Bare } from './Bars'
import type { Item } from './Menu'
import { Key, menuUnder } from './Ui'
import { isPicture, kindOf } from './Picture'

/** What was typed and not sent yet stays with its chat. */
const drafts = new Map<string, { text: string; clips: number[] }>()
// The desktop program lets a page go that was out of sight for long. What was not sent yet is there again afterwards.
const KEPT = 'harnex-drafts'
try { for (const [id, draft] of JSON.parse(localStorage.getItem(KEPT) ?? '[]') as [string, { text: string; clips: number[] }][]) drafts.set(id, draft) } catch { /* Then there are none. */ }
document.addEventListener('visibilitychange', () => { if (document.hidden) try { localStorage.setItem(KEPT, JSON.stringify([...drafts].filter(([, { text, clips }]) => text || clips.length))) } catch { /* They stay in the page. */ } })

interface FieldProps { draft: string; placeholder: string; label: string; keys: ReactNode; end?: ReactNode; big?: boolean; focus?: boolean; onSend: (text: string, clips: number[]) => void; /** The first letter was typed. */ onBegin?: () => void; ready?: boolean }

/** Grows with what is typed. Enter sends, Shift and Enter begins a new line. */
export function Field({ draft, placeholder, label, keys, end, big, focus, onSend, onBegin, ready = true }: FieldProps) {
  const [text, setText] = useState(drafts.get(draft)?.text ?? '')
  const [clips, setClips] = useState<number[]>(drafts.get(draft)?.clips ?? [])
  const [over, setOver] = useState(false)
  const field = useRef<HTMLTextAreaElement>(null)
  const choose = useRef<HTMLInputElement>(null)
  const files = useStore((state) => (clips.length ? state.files : null))
  useEffect(() => { drafts.set(draft, { text, clips }) }, [draft, text, clips])
  useLayoutEffect(() => { const element = field.current!; element.style.height = '0'; element.style.height = `${Math.min(element.scrollHeight, innerHeight * 0.4)}px` }, [text])
  useEffect(() => {
    const onCompose = (event?: Event) => {
      // Words to begin with come along when an idea was pressed.
      const words: unknown = event instanceof CustomEvent ? event.detail : null
      if (typeof words === 'string') setText(words)
      field.current?.focus()
    }
    if (focus && matchMedia('(hover: hover)').matches) onCompose()
    addEventListener('compose', onCompose)
    return () => removeEventListener('compose', onCompose)
  }, [focus])
  const clip = (chosen: Iterable<File>) => void addFiles([...chosen]).then((ids) => { setClips((now) => [...now, ...ids]); field.current?.focus() })
  const some = !!text.trim() || clips.length > 0
  const send = () => {
    if (!some || !ready) { field.current?.focus(); return }
    onSend(text.trim(), clips)
    setText('')
    setClips([])
  }
  return (
    <form className="compose" data-ui data-big={big} data-over={over} onSubmit={(event) => { event.preventDefault(); send() }} onPointerDown={(event) => { if (event.target === event.currentTarget) { event.preventDefault(); field.current?.focus() } }}
      onDragOver={(event) => { if (event.dataTransfer.types.includes('Files')) { event.preventDefault(); setOver(true) } }} onDragLeave={() => setOver(false)} onDrop={(event) => { if (event.dataTransfer.files.length) { event.preventDefault(); clip(event.dataTransfer.files) } setOver(false) }}>
      {clips.length > 0 && <div className="clips">{clips.map((id) => { const file = files?.find((each) => each.id === id); return file && <button key={id} type="button" className="clip" title={`${file.name}. Press to leave it out`} aria-label={`Leave out ${file.name}`} onClick={() => setClips((now) => now.filter((each) => each !== id))}>{isPicture(file) ? <img src={file.src} alt="" /> : <Icon name={kindOf(file.mime)} size={19} />}<span>{file.name}</span><Icon name="close" size={13} /></button> })}</div>}
      <textarea ref={field} rows={1} value={text} placeholder={placeholder} aria-label={label} maxLength={60_000} onChange={(event) => { if (!text) onBegin?.(); setText(event.target.value) }}
        onPaste={(event) => { if (event.clipboardData.files.length) { event.preventDefault(); clip(event.clipboardData.files) } }}
        onKeyDown={(event) => {
          // What is typed is not for the canvas. Find and New chat still work from here.
          if (!event.ctrlKey && !event.metaKey && !event.altKey) event.stopPropagation()
          if (event.key === 'Escape') event.currentTarget.blur()
          if (event.key === 'Enter' && !event.shiftKey && !event.nativeEvent.isComposing) { event.preventDefault(); send() }
        }} />
      <div className="compose-keys">
        <Bare icon="clip" label="Send a file along" size={20} onClick={() => choose.current?.click()} />
        <input ref={choose} type="file" multiple hidden onChange={(event) => { clip(event.target.files ?? []); event.target.value = '' }} />
        {keys}
        <span className="compose-space" />
        {!some && end}
        {(some || !end) && <button type="submit" className="send" aria-label="Send" title="Send (Enter)" disabled={!some || !ready}><Icon name="send" size={20} /></button>}
      </div>
    </form>
  )
}

/** A choice that shows what is chosen. */
export function Pick({ icon, name, title, items, label, short }: { /** Only its icon, where there is little room. */ short?: boolean;  icon?: Parameters<typeof Icon>[0]['name']; name: string; title: string; items: () => Item[]; label: string }) {
  return <button type="button" className="pick-key" data-short={short} aria-haspopup="menu" aria-label={`${label}: ${name}`} title={label} onClick={(event) => menuUnder(event.currentTarget, { items: items(), title })}>{icon && <Icon name={icon} size={16} />}<span>{name}</span><Icon name="down" size={11} /></button>
}

type Settings = Pick<Agent, 'may' | 'options'>
/** What the program lets people choose, and how freely it works. */
export function How({ app, now, onChange }: { app?: string; now: Settings; onChange: (change: Partial<Settings>) => void }) {
  const harness = useStore(() => harnessOf(app))
  const access = accessOf(now.may)
  return <>
    {chosenIn(harness, now.options).map((option) => {
      const chosen = option.choices.find((choice) => choice.value === option.value)
      return <Pick key={option.id} label={option.name} title={option.name} name={chosen?.name ?? (option.value || option.name)} short={option.kind !== 'model'} icon={option.kind === 'model' ? 'sparkle' : 'speed'} items={() => option.choices.map((choice): Item => ({ label: choice.name, detail: choice.about, checked: choice.value === option.value, run: () => onChange({ options: { ...now.options, [option.id]: choice.value } }) }))} />
    })}
    <Pick short label="Access" title="How freely it works" name={access.name} icon={access.icon} items={() => ACCESS.map((each): Item => ({ label: each.name, detail: each.about, icon: each.icon, checked: each === access, run: () => onChange({ may: { ...now.may, ...each.may } as Rights }) }))} />
  </>
}

/** Whether a new chat works in a copy or right in the folder. The next one is the same again. */
export function Place() {
  const on = useStore((state) => state.inFolder)
  if (!link.on) return null
  return <Pick short label="Where it works" title="Where it works" icon={on ? 'folder' : 'copy'} name={on ? 'In your folder' : 'In a copy'} items={() => [
    { label: 'In a copy', detail: 'You look over what it changed before it gets into your folder', icon: 'copy', checked: !on, run: () => set({ inFolder: false }) },
    { label: 'In your folder', detail: 'What it changes is there at once. You can undo it under Changes', icon: 'folder', checked: on, run: () => set({ inFolder: true }) },
  ]} />
}

/** On which server it may work, when the person has any. */
export function Where({ now, onChange, short }: { now?: string; onChange: (server: string | undefined) => void; short?: boolean }) {
  const servers = useStore((state) => state.servers)
  if (!servers.length) return null
  const at = servers.find(({ id }) => id === now)
  return <Pick short={short} label="Server" title="Where it may run things" icon="server" name={at?.name ?? 'No server'} items={() => [
    { label: 'No server', detail: 'Only this computer', checked: !at, run: () => onChange(undefined) },
    ...servers.map((each): Item => ({ label: each.name, detail: each.host, icon: 'server', checked: each === at, run: () => onChange(each.id) })),
    '-', { label: 'Servers', icon: 'gear', run: () => void go('settings', { part: 'servers', program: null }) },
  ]} />
}

/** Writes to one agent. While it works, the same key stops it. */
export function Composer({ id, focus }: { id: Id; focus?: boolean }) {
  const agent = useStore((state) => state.agents.find((each) => each.id === id))
  const busy = useStore((state) => ['work', 'talk', 'waking', 'ask'].includes(state.mood[id] ?? ''))
  // Its program gets ready while the person reads and types. Chats that are only passed by do not count.
  useEffect(() => { const wait = setTimeout(() => warmAgent(id), 350); return () => clearTimeout(wait) }, [id])
  const off = useStore(() => !!harnessOf(agent?.app)?.setup.off)
  if (!agent) return null
  if (off) return <div className="turned-off" role="status"><Icon name={agent.icon} size={20} /><span>{nameFor(agent.app!)} is turned off, so {agent.name} waits.</span><Key main onClick={() => void turn(agent.app!, true)}>Turn it on</Key></div>
  return <Field key={id} onBegin={() => warmAgent(id)} draft={id} focus={focus} placeholder={busy ? `Say more to ${agent.name}. It reads it next` : `Ask ${agent.name} for something`} label={`To ${agent.name}`} onSend={(text, clips) => void tell(id, text, clips)}
    keys={<>
      <button type="button" className="bare" aria-label="Share with the others" title="Share with the others" aria-haspopup="menu" onClick={(event) => menuUnder(event.currentTarget, { items: shareItems(id), title: 'Share' })}><Icon name="swap" size={20} /></button>
      <How app={agent.app} now={agent} onChange={(change) => { if (agentOf(id)) changeAgent(id, change) }} />
    </>}
    end={busy && <button type="button" className="send stop" aria-label="Stop" title="Stop what it is doing" onClick={() => stop(id)}><Icon name="stop" size={17} /></button>} />
}
