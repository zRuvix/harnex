/** What Harnex sounds like, and when. Everything can be tried before it is needed. */
import { useRef } from 'react'
import { Icon } from '../icons'
import { Info, Toggle } from '../parts/Ui'
import { SOUNDS, type SoundName, type Sounds, type SoundStyle } from '../data/sounds'
import { tryOut } from '../sound'
import { get, set, useStore } from '../store'
import { Row } from './Programs'

const STYLES: { id: SoundStyle; name: string; about: string }[] = [
  { id: 'soft', name: 'Soft', about: 'Round, calm' },
  { id: 'glass', name: 'Glass', about: 'Small bell' },
  { id: 'wood', name: 'Wood', about: 'Short, dry' },
  { id: 'retro', name: 'Retro', about: 'Old game' },
]
const NEWS: [SoundName, string, string][] = [
  ['ask', 'An agent has a question', 'It waits until you answer.'],
  ['done', 'An agent is done', 'With an answer or with a task.'],
  ['fail', 'An agent stopped', 'Something went wrong and it does not go on by itself.'],
]
const CLICKS: [SoundName, string, string][] = [
  ['sent', 'You send something', 'A message, a task or a file.'],
  ['team', 'Agents write to each other', 'Can be often when many are at work.'],
  ['canvas', 'You connect or remove an agent', 'And the same for wires.'],
]
const change = (more: Partial<Sounds>) => set(({ sounds }) => ({ sounds: { ...sounds, ...more } }))

export function Hearing() {
  const sounds = useStore((state) => state.sounds)
  const heard = useRef(sounds.volume)
  /** Once the hand lets go, not for every step on the way. */
  const settled = () => { const { volume } = get().sounds; if (volume !== heard.current) { heard.current = volume; tryOut('done') } }
  const row = ([name, title, about]: [SoundName, string, string]) => (
    <div key={name} className="setting sound-row">
      <button type="button" className="sound-try" aria-label={`Play: ${title}`} title="Play it" onClick={() => tryOut(name)}><Icon name="play" size={16} /></button>
      <span><b>{title}<Info>{about}</Info></b></span>
      <Toggle on={sounds.each[name]} label={title} onChange={(on) => { change({ each: { ...get().sounds.each, [name]: on } }); if (on) tryOut(name) }} />
    </div>
  )
  return <>
    <Row name="Sounds" about="Short ones, so that you know what happens without looking."><Toggle on={sounds.on} label="Sounds" onChange={(on) => { change({ on }); if (on) tryOut('done') }} /></Row>
    {sounds.on && <>
      <Row name="Volume"><label className="slider"><input type="range" min={0} max={100} step={5} value={sounds.volume} aria-label="Volume" style={{ '--at': `${sounds.volume}%` } as React.CSSProperties} onChange={(event) => change({ volume: Number(event.target.value) })} onPointerUp={settled} onKeyUp={settled} onBlur={settled} /><b>{sounds.volume ? sounds.volume : 'Off'}</b></label></Row>
      <div className="sound-kinds" role="group" aria-label="Kind of sound">{STYLES.map(({ id, name, about }) => <button key={id} type="button" aria-pressed={id === sounds.style} onClick={() => { change({ style: id }); tryOut('done', id) }}><Icon name="sound" size={19} /><b>{name}</b><small>{about}</small></button>)}</div>
      <Row name="Only when I look elsewhere" about="Agents are quiet while Harnex is the window in front."><Toggle on={sounds.away} label="Only when I look elsewhere" onChange={(away) => change({ away })} /></Row>
      <section className="key-group"><h2>Agents</h2>{NEWS.map(row)}</section>
      <section className="key-group"><h2>What you do</h2>{CLICKS.map(row)}</section>
      <button type="button" className="text-key sound-back" onClick={() => { heard.current = SOUNDS.volume; set({ sounds: SOUNDS }) }}>Back to how it was</button>
    </>}
  </>
}
