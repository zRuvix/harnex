/** Small pieces that every page is made of. */
import type { CSSProperties, ReactNode } from 'react'
import { YOU, type Agent, type Id } from '../crew'
import { Icon, type IconName } from '../icons'
import { anyOf, get, nameOf, set, useStore } from '../store'
import type { Item } from './Menu'

export const tint = (color: string) => ({ '--c': color }) as CSSProperties

export function Key({ icon, children, main, warn, disabled, on, onClick, type = 'button' }: { icon?: IconName; children: ReactNode; main?: boolean; warn?: boolean; disabled?: boolean; on?: boolean; type?: 'button' | 'submit'; onClick?: (event: React.MouseEvent<HTMLButtonElement>) => void }) {
  return <button type={type} className={`key${main ? ' key-main' : ''}${warn ? ' key-warn' : ''}`} disabled={disabled} aria-pressed={on} onClick={onClick}>{icon && <Icon name={icon} size={17} />}{children}</button>
}

/** What a thing is about, for whoever wants to know. Nothing of it shows until the icon is pressed, see `Tips.tsx`. */
export const Info = ({ children }: { children: string }) => <button type="button" className="info" aria-label="What this is" aria-description={children} data-info={children}><Icon name="info" size={16} /></button>

export function Toggle({ on, label, onChange }: { on: boolean; label: string; onChange: (on: boolean) => void }) {
  return <button type="button" className="toggle" role="switch" aria-checked={on} aria-label={label} onClick={() => onChange(!on)}><i /></button>
}

/** One of a few. */
export function Choice<T extends string | number>({ value, options, onChange, label }: { value: T; options: { value: T; name: string; icon?: IconName }[]; onChange: (value: T) => void; label: string }) {
  return <div className="kinds" role="group" aria-label={label}>{options.map((option) => <button key={option.value} type="button" aria-pressed={option.value === value} onClick={() => onChange(option.value)}>{option.icon && <Icon name={option.icon} size={16} />}{option.name}</button>)}</div>
}

/** Who it is: the icon in their color, and the name. */
export function Name({ id, size = 17 }: { id: Id; size?: number }) {
  const agent = useStore(() => anyOf(id))
  return <span className="name" style={tint(agent?.color ?? '#fff')}><Icon name={agent?.icon ?? (id === YOU ? 'user' : 'cpu')} size={size} />{nameOf(id)}</span>
}

export const menuAt = (event: React.MouseEvent, menu: { title?: string; items: Item[] }) => { event.preventDefault(); event.stopPropagation(); set({ menu: { x: event.clientX, y: event.clientY, ...menu } }) }
/** Hangs a menu on a button, over or under it, wherever there is room. Pressing the button again closes it. */
export const menuUnder = (element: Element, menu: { title?: string; items: Item[] }) => { const box = element.getBoundingClientRect(); set({ menu: get().menu?.by === element ? null : { x: box.left, y: box.bottom, by: element, ...menu } }) }

export function moodName(agent: Agent, mood: string | undefined, paused: boolean) {
  if (agent.held || paused) return 'Paused'
  return { talk: 'Talking', work: 'Working', ask: 'Needs you', done: 'Done', waking: 'Connecting', lost: 'Stopped' }[mood ?? ''] ?? 'Free'
}

/** A row of dots that are filled up to a point. */
export function Dots({ part, count = 24 }: { part: number; count?: number }) {
  return <i className="cells" aria-hidden="true">{Array.from({ length: count }, (_, i) => <i key={i} data-on={i < Math.round(part * count)} />)}</i>
}
