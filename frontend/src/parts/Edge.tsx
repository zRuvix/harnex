/** The edge of a side panel, to pull it wider or narrower. How wide each one is stays, also for the next time. */
import { useRef, type CSSProperties, type PointerEvent } from 'react'
import { get, set, useStore } from '../store'

/** The narrowest each of them can be. */
const LEAST = { list: 200, details: 270, chat: 320, needs: 260, task: 310, changes: 220, settings: 180, tree: 180 }
export type Side = keyof typeof LEAST
const NAMES: Record<Side, string> = { list: 'the list', details: 'the details', chat: 'the chat', needs: 'what needs you', task: 'this panel', changes: 'the list of changes', settings: 'the list of settings', tree: 'the tree' }
/** No side takes more than this part of the window. What it is next to stays the larger one. */
const PART = 36

/** The widths somebody chose, for the style sheets. The rest are as wide as those say. */
export const widthsOf = (sizes: Record<string, number>) => Object.fromEntries(Object.entries(sizes).filter(([of]) => of in LEAST).map(([of, size]) => [`--w-${of}`, `min(${size}px, ${PART}vw)`])) as CSSProperties
export const resize = (of: string, size: number | null) => set(({ sizes: { [of]: _, ...rest } }) => ({ sizes: size === null ? rest : { ...rest, [of]: size } }))

/** Goes right after its panel. `at` is where the panel is, seen from what is beside it. */
export function Edge({ of, at }: { of: Side; at: 'left' | 'right' }) {
  const size = useStore((state) => state.sizes[of])
  const from = useRef<{ x: number; width: number } | null>(null)
  const way = at === 'left' ? 1 : -1
  const wide = (edge: HTMLElement) => Math.round(edge.previousElementSibling!.getBoundingClientRect().width)
  const to = (width: number) => resize(of, Math.round(Math.max(LEAST[of], Math.min(innerWidth * PART / 100, width))))
  const over = () => { from.current = null; delete document.documentElement.dataset.pulls }
  return (
    <div className="edge" data-of={of} data-at={at} role="separator" aria-orientation="vertical" aria-label={`How wide ${NAMES[of]} is`} aria-valuenow={size} tabIndex={0} title="Drag to resize. Double-click to reset"
      onPointerDown={(event) => { if (event.button) return; event.currentTarget.setPointerCapture(event.pointerId); from.current = { x: event.clientX, width: wide(event.currentTarget) }; document.documentElement.dataset.pulls = '' }}
      onPointerMove={(event: PointerEvent<HTMLDivElement>) => { if (from.current) to(from.current.width + (event.clientX - from.current.x) * way) }} onPointerUp={over} onPointerCancel={over} onLostPointerCapture={over}
      onDoubleClick={() => { if (get().sizes[of] !== undefined) resize(of, null) }}
      onKeyDown={(event) => { const by = { ArrowLeft: -24, ArrowRight: 24 }[event.key]; if (by) { event.preventDefault(); to(wide(event.currentTarget) + by * way) } }} />
  )
}
