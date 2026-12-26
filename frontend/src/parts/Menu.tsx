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

/** One menu for everything: right click, long press, and the buttons that open a list. */
export function Menu() {
  const menu = useStore((state) => state.menu)
  const back = useRef<Element | null>(null)
  useEffect(() => {
    if (!menu) { if (back.current instanceof HTMLElement) back.current.focus({ preventScroll: true }); back.current = null; return }
    back.current ??= document.activeElement
    const onPress = (event: PointerEvent) => { if (!(event.target as Element).closest('.menu')) close() }
    // The press that opened it may still be going on.
    const timer = setTimeout(() => addEventListener('pointerdown', onPress, true))
    addEventListener('blur', close)
    return () => { clearTimeout(timer); removeEventListener('pointerdown', onPress, true); removeEventListener('blur', close) }
  }, [menu])
  if (!menu) return null
  return <List key={`${menu.x},${menu.y},${menu.title}`} items={menu.items} x={menu.x} y={menu.y} title={menu.title} first />
}

function List({ items, x, y, title, first, beside, onBack }: { items: Item[]; x: number; y: number; title?: string; first?: boolean; beside?: DOMRect; onBack?: () => void }) {
  const box = useRef<HTMLDivElement>(null)
  const [open, setOpen] = useState<number | null>(null)
  const [at, setAt] = useState<{ left: number; top: number } | null>(null)

  useLayoutEffect(() => {
    const { offsetWidth: w, offsetHeight: h } = box.current!
    const left = beside ? (beside.right + w + 4 > innerWidth ? beside.left - w - 2 : beside.right + 2) : x + w + 8 > innerWidth ? Math.max(8, x - w) : x
    setAt({ left: Math.max(8, left), top: Math.max(8, Math.min(y, innerHeight - h - 8)) })
  }, [x, y, beside, items.length, open !== null && narrow()])
  // It can only be focused once it shows.
  useEffect(() => { if (first && at) box.current!.focus({ preventScroll: true }) }, [first, !at])

  const buttons = () => [...box.current!.querySelectorAll<HTMLButtonElement>(':scope > button:not(:disabled), :scope > .menu-in > button:not(:disabled)')]
  const onKey = (event: KeyboardEvent) => {
    const list = buttons()
    const now = list.indexOf(document.activeElement as HTMLButtonElement)
    const go = (to: number) => list[(to + list.length) % list.length]?.focus()
    if (event.key === 'ArrowDown') go(now + 1)
    else if (event.key === 'ArrowUp') go(now < 0 ? list.length - 1 : now - 1)
    else if (event.key === 'Home') go(0)
    else if (event.key === 'End') go(list.length - 1)
    else if (event.key === 'ArrowRight' && list[now]?.ariaHasPopup) { list[now].click(); setTimeout(() => box.current?.querySelector<HTMLElement>('.menu button')?.focus()) }
    else if (event.key === 'ArrowLeft' && onBack) onBack()
    else if (event.key === 'Escape' || event.key === 'Tab') close()
    else return
    event.preventDefault()
    event.stopPropagation()
  }

  return (
    <div ref={box} className="menu" role="menu" aria-label={title ?? 'Menu'} tabIndex={-1} data-first={first} style={at ?? { visibility: 'hidden', left: 0, top: 0 }} onKeyDown={onKey} onContextMenu={(event) => event.preventDefault()}>
      {title && <p className="menu-title">{title}</p>}
      {items.map((item, i) => item === '-' ? <hr key={i} /> : (
        <Entry key={i} item={item} open={open === i} onOpen={(yes) => setOpen(yes ? i : null)} onOver={() => { if (!narrow()) setOpen(item.sub ? i : null) }} />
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
        onPointerEnter={(event) => { if (event.pointerType === 'mouse') { onOver(); button.current?.focus({ preventScroll: true }) } }}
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
