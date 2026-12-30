/** The words that come up over a thing. There is one of these for the whole app, and it shows whatever stands in
    `title`, so a new button only needs its `title` and never a tooltip of its own. What stands in `data-info` comes up only
    when it is pressed, and goes with the next press. */
import { useEffect, useLayoutEffect, useRef, useState } from 'react'

const WAIT = 420
/** Whoever just read one and goes to the next does not wait again. */
const WARM = 350
const GAP = 9
const KEYS = /^(.+) \(((?:Ctrl|Shift|Alt|Cmd|Esc|Enter|Space|Tab|Del|F\d|[⌘⇧⌥⌃])[^()]*|\S)\)$/s

interface Tip { text: string; box: { left: number; right: number; top: number; bottom: number } }

export function Tips() {
  const [tip, setTip] = useState<Tip | null>(null)
  const bubble = useRef<HTMLDivElement>(null)

  useEffect(() => {
    let over: HTMLElement | null = null
    let text = ''
    let timer = 0
    let shown = false
    let gone = -Infinity
    /** The one that was pressed, and the one that was open until this press. */
    let open: Element | null = null
    let was: Element | null = null
    let at = { x: 0, y: 0 }

    const show = (element: HTMLElement, words: string, pointer: boolean) => {
      if (!element.isConnected) return
      const box = element.getBoundingClientRect()
      // Beside something very large it would be far away from where somebody looks.
      const large = pointer && (box.width > 360 || box.height > 120)
      shown = true
      setTip({ text: words, box: large ? { left: at.x, right: at.x, top: at.y - 4, bottom: at.y + 14 } : box })
    }
    const hide = () => { clearTimeout(timer); open = null; if (shown) { shown = false; gone = performance.now(); setTip(null) } }
    // As long as the pointer is over it the title is taken off, or the system would show its own as well.
    const take = () => { text = over?.getAttribute('title') || text; over?.removeAttribute('title') }
    // What it says can change while somebody looks, like "Copy" to "Copied".
    const watch = new MutationObserver(() => { if (over?.getAttribute('title')) { take(); if (shown) show(over, text, true) } })
    const leave = () => {
      watch.disconnect()
      if (over && !over.hasAttribute('title')) over.setAttribute('title', text)
      over = null
      hide()
    }
    const onOver = (event: PointerEvent) => {
      if (event.pointerType === 'touch') return
      let next = event.target instanceof Element ? event.target : null
      while (next && next !== over && !next.getAttribute('title')) next = next.parentElement
      if (next === over) return
      leave()
      if (!(next instanceof HTMLElement)) return
      over = next
      text = ''
      take()
      watch.observe(over, { attributes: true, attributeFilter: ['title'] })
      const element = over
      timer = window.setTimeout(() => show(element, text, true), performance.now() - gone < WARM ? 0 : WAIT)
    }
    const onMove = (event: PointerEvent) => { at = { x: event.clientX, y: event.clientY } }
    // With the keyboard the title stays where it is, because a screen reader reads it there.
    const onFocus = (event: FocusEvent) => {
      const element = event.target
      if (!(element instanceof HTMLElement) || element === over || !element.title || !element.matches(':focus-visible')) return
      hide()
      timer = window.setTimeout(() => show(element, element.title, false), WAIT)
    }
    const press = () => { was = open; hide() }
    const onKey = (event: KeyboardEvent) => { if (event.key !== 'Tab') press() }
    const onClick = (event: MouseEvent) => {
      const element = event.target instanceof Element ? event.target.closest<HTMLElement>('[data-info]') : null
      if (!element || element === was) return
      hide()
      show(element, element.dataset.info!, false)
      open = element
    }
    const whole = { capture: true, passive: true }
    addEventListener('pointerover', onOver, whole)
    addEventListener('pointermove', onMove, whole)
    addEventListener('focusin', onFocus)
    for (const what of ['scroll', 'wheel', 'focusout', 'blur', 'resize']) addEventListener(what, hide, whole)
    addEventListener('pointerdown', press, whole)
    addEventListener('click', onClick, true)
    addEventListener('keydown', onKey, true)
    document.documentElement.addEventListener('pointerleave', leave)
    return () => {
      leave()
      removeEventListener('pointerover', onOver, whole)
      removeEventListener('pointermove', onMove, whole)
      removeEventListener('focusin', onFocus)
      for (const what of ['scroll', 'wheel', 'focusout', 'blur', 'resize']) removeEventListener(what, hide, whole)
      removeEventListener('pointerdown', press, whole)
      removeEventListener('click', onClick, true)
      removeEventListener('keydown', onKey, true)
      document.documentElement.removeEventListener('pointerleave', leave)
    }
  }, [])

  // Below it, or above when there is no room, and never over the edge of the window.
  useLayoutEffect(() => {
    const element = bubble.current
    if (!element || !tip) return
    const { offsetWidth: width, offsetHeight: height } = element
    const middle = (tip.box.left + tip.box.right) / 2
    const left = Math.max(8, Math.min(middle - width / 2, innerWidth - width - 8))
    const above = tip.box.bottom + GAP + height > innerHeight - 8 && tip.box.top - GAP - height > 8
    element.dataset.above = String(above)
    element.style.left = `${left}px`
    element.style.top = `${above ? tip.box.top - GAP - height : Math.min(tip.box.bottom + GAP, innerHeight - height - 8)}px`
    element.style.setProperty('--arrow', `${Math.max(14, Math.min(middle - left, width - 14))}px`)
  }, [tip])

  if (!tip) return null
  const [, words, keys] = KEYS.exec(tip.text) ?? [null, tip.text, null]
  return <div ref={bubble} className="tip" aria-hidden="true"><span>{words}</span>{keys && <kbd>{keys}</kbd>}</div>
}
