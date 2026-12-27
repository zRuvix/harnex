import { useEffect, useLayoutEffect, useRef, useState, type KeyboardEvent } from 'react'
import { Icon, type IconName } from '../icons'
import { set, useStore } from '../store'

export type Item = '-' | {
  label: string
  icon?: IconName
  /** Colors the icon, for an agent. */
  color?: string
  detail?: string
  keys?: string
  checked?: boolean
  danger?: boolean
  disabled?: boolean
  sub?: Item[]
  /** Stays open after it, for switches. */
  stays?: boolean
  run?: () => void
}

const close = () => set({ menu: null })
/** On a phone there is no room beside a menu, so the next level opens inside it. */
const narrow = () => innerWidth < 620

/** From this many choices on, there is a field to look for one. */
const MANY = 9
type Choosable = Exclude<Item, '-'>
const isChoice = (item: Item): item is Choosable => item !== '-' && item.checked !== undefined

/** One menu for everything: right click, long press, and the buttons that open a list. */
export function Menu() {
  const menu = useStore((state) => state.menu)
  const back = useRef<Element | null>(null)
  useEffect(() => {
    if (!menu) { if (back.current instanceof HTMLElement) back.current.focus({ preventScroll: true }); back.current = null; return }
    back.current ??= document.activeElement
    const { by } = menu
    // The button itself closes it with its click.
    const onPress = (event: PointerEvent) => { const at = event.target as Element; if (!at.closest('.menu') && !by?.contains(at)) close() }
    by?.setAttribute('aria-expanded', 'true')
    // The press that opened it may still be going on.
    const timer = setTimeout(() => addEventListener('pointerdown', onPress, true))
    addEventListener('blur', close)
    return () => { by?.removeAttribute('aria-expanded'); clearTimeout(timer); removeEventListener('pointerdown', onPress, true); removeEventListener('blur', close) }
  }, [menu])
  if (!menu) return null
  return <List key={`${menu.x},${menu.y},${menu.title}`} items={menu.items} x={menu.x} y={menu.y} title={menu.title} by={menu.by} first />
}

type Place = { left: number; top?: number; bottom?: number; maxHeight?: number; minWidth?: number }

function List({ items: every, x, y, title, by, first, beside, onBack }: { items: Item[]; x: number; y: number; title?: string; by?: Element; first?: boolean; beside?: DOMRect; onBack?: () => void }) {
  const box = useRef<HTMLDivElement>(null)
  const [open, setOpen] = useState<number | null>(null)
  const [at, setAt] = useState<Place | null>(null)
  const [words, setWords] = useState('')
  const field = useRef<HTMLInputElement>(null)
  const many = !!first && every.filter(isChoice).length >= MANY
  const wanted = words.toLowerCase().split(/\s+/).filter(Boolean)
  const items = wanted.length ? every.filter((item) => item !== '-' && wanted.every((word) => `${item.label} ${item.detail ?? ''}`.toLowerCase().includes(word))) : every

  // A long list of choices stays small and scrolls. What is chosen is in sight when it opens.
  const long = every.length > 7 && every.some(isChoice)
  useLayoutEffect(() => {
    const list = box.current!
    const chosen = long && list.querySelector<HTMLElement>(':scope > [aria-checked="true"]')
    if (chosen) list.scrollTop = chosen.offsetTop - (list.clientHeight - chosen.offsetHeight) / 2
  }, [long])

  useLayoutEffect(() => {
    const place = () => {
      const from = by!.getBoundingClientRect()
      if (!by!.isConnected || from.bottom < 0 || from.top > innerHeight) { close(); return }
      const list = box.current!
      const w = Math.max(list.offsetWidth, from.width)
      const [over, under] = [from.top - 14, innerHeight - from.bottom - 14]
      const need = Math.min(list.scrollHeight, long ? 380 : Infinity)
      const up = under < need && over > under
      setAt({ left: Math.max(8, from.left + w + 8 > innerWidth ? from.right - w : from.left), minWidth: from.width, maxHeight: Math.min(up ? over : under, long ? 380 : Infinity), ...(up ? { bottom: innerHeight - from.top + 6 } : { top: from.bottom + 6 }) })
    }
    if (!by) return
    place()
    // Lists move under it, and windows change their size.
    const onScroll = (event: Event) => { if (!(event.target instanceof Element && event.target.closest('.menu'))) place() }
    addEventListener('scroll', onScroll, true)
    addEventListener('resize', place)
    return () => { removeEventListener('scroll', onScroll, true); removeEventListener('resize', place) }
  }, [by, long])

  useLayoutEffect(() => {
    if (by) return
    const { offsetWidth: w, offsetHeight: h } = box.current!
    const left = beside ? (beside.right + w + 4 > innerWidth ? beside.left - w - 2 : beside.right + 2) : x + w + 8 > innerWidth ? Math.max(8, x - w) : x
    setAt({ left: Math.max(8, left), top: Math.max(8, Math.min(y, innerHeight - h - 8)) })
  }, [x, y, by, beside, items.length, open !== null && narrow()])
  // It can only be focused once it shows.
  useEffect(() => { if (first && at) { box.current!.querySelector('[aria-checked="true"]')?.scrollIntoView({ block: 'nearest' }); (field.current ?? box.current!).focus({ preventScroll: true }) } }, [first, !at])

  const buttons = () => [...box.current!.querySelectorAll<HTMLButtonElement>(':scope > button:not(:disabled), :scope > .menu-in > button:not(:disabled)')]
  const onKey = (event: KeyboardEvent) => {
    const list = buttons()
    const now = list.indexOf(document.activeElement as HTMLButtonElement)
    const go = (to: number) => list[(to + list.length) % list.length]?.focus()
    const typing = event.target === field.current
    if (event.key === 'ArrowDown') go(now + 1)
    else if (event.key === 'ArrowUp') go(now < 0 ? list.length - 1 : now - 1)
    else if (typing && event.key === 'Enter') { if (wanted.length) list[0]?.click() }
    else if (typing && !['Escape', 'Tab'].includes(event.key)) return
    else if (event.key === 'Home') go(0)
    else if (event.key === 'End') go(list.length - 1)
    else if (event.key === 'ArrowRight' && list[now]?.ariaHasPopup) { list[now].click(); setTimeout(() => box.current?.querySelector<HTMLElement>('.menu button')?.focus()) }
    else if (event.key === 'ArrowLeft' && onBack) onBack()
    else if (event.key === 'Escape' || event.key === 'Tab') close()
    else if (event.key.length === 1 && event.key !== ' ' && !event.ctrlKey && !event.metaKey && !event.altKey) {
      // A letter goes to the next one that begins with it, or into the field.
      if (field.current) { setWords(words + event.key); field.current.focus() }
      else [...list.slice(now + 1), ...list.slice(0, now + 1)].find((each) => each.querySelector('.menu-label')?.textContent?.toLowerCase().startsWith(event.key.toLowerCase()))?.focus()
    } else return
    event.preventDefault()
    event.stopPropagation()
  }

  return (
    <div ref={box} className="menu" role="menu" aria-label={title ?? 'Menu'} tabIndex={-1} data-first={first} data-long={long || undefined} data-up={at?.bottom !== undefined || undefined} style={at ?? { visibility: 'hidden', left: 0, top: 0 }} onKeyDown={onKey} onContextMenu={(event) => event.preventDefault()}>
      {title && !many && <p className="menu-title">{title}</p>}
      {many && <label className="menu-find"><Icon name="search" size={17} /><input ref={field} value={words} placeholder={title ?? 'Find one'} aria-label={`Find in ${title ?? 'the list'}`} spellCheck={false} autoComplete="off" onChange={(event) => { setWords(event.target.value); setOpen(null) }} /></label>}
      {!items.length && <p className="menu-none">Nothing is called that.</p>}
      {items.map((item, i) => item === '-' ? <hr key={i} /> : (
        <Entry key={`${i} ${item.label}`} item={item} open={open === i} onOpen={(yes) => setOpen(yes ? i : null)} onOver={() => { if (!narrow()) setOpen(item.sub ? i : null) }} />
      ))}
    </div>
  )
}

function Entry({ item, open, onOpen, onOver }: { item: Exclude<Item, '-'>; open: boolean; onOpen: (open: boolean) => void; onOver: () => void }) {
  const button = useRef<HTMLButtonElement>(null)
  const small = narrow()
  return (
    <>
      <button
        ref={button}
        type="button"
        role={item.checked === undefined ? 'menuitem' : 'menuitemcheckbox'}
        aria-checked={item.checked}
        aria-haspopup={item.sub ? 'menu' : undefined}
        aria-expanded={item.sub ? open : undefined}
        disabled={item.disabled}
        data-danger={item.danger}
        onPointerEnter={(event) => { if (event.pointerType === 'mouse') { onOver(); if (!(document.activeElement instanceof HTMLInputElement)) button.current?.focus({ preventScroll: true }) } }}
        onClick={() => {
          if (item.sub) { onOpen(small ? !open : true); return }
          if (!item.stays) close()
          item.run?.()
        }}
      >
        <span className="menu-icon" style={{ color: item.color }}>{item.icon ? <Icon name={item.icon} size={19} /> : item.checked ? <Icon name="check" size={18} /> : null}</span>
        <span className="menu-label">{item.label}{item.detail && <small>{item.detail}</small>}</span>
        {item.icon && item.checked && <Icon name="check" size={17} />}
        {item.keys && <kbd>{item.keys}</kbd>}
        {item.sub && <Icon name={small ? 'down' : 'right'} size={14} />}
      </button>
      {item.sub && open && (small
        ? <div className="menu-in">{item.sub.map((each, i) => each === '-' ? <hr key={i} /> : <Entry key={i} item={each} open={false} onOpen={() => {}} onOver={() => {}} />)}</div>
        : <List items={item.sub} x={0} y={button.current!.getBoundingClientRect().top - 6} beside={button.current!.getBoundingClientRect()} title={undefined} onBack={() => { onOpen(false); button.current?.focus() }} />)}
    </>
  )
}
