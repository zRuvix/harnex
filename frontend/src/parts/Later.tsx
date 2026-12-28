/** Something long is only there where it can be seen. The rest of it is empty, but as high as it will be. */
import { useEffect, useRef, useState, type HTMLAttributes, type ReactNode } from 'react'

/** What scrolls around lines. Without its own scroller nothing would be ready before it is on the screen. */
const SCROLLS = '.files, .ship-in, .preview-text'

interface Props extends Omit<HTMLAttributes<HTMLDivElement>, 'children'> {
  /** Any length of CSS. Once it was there, its real height counts. */
  height: string
  /** There at once, wherever it is. */
  first?: boolean
  /** Does not go again once it was there. */
  stays?: boolean
  children: () => ReactNode
}
export function Later({ height, first = false, stays, children, style, ...rest }: Props) {
  const box = useRef<HTMLDivElement>(null)
  const was = useRef(0)
  const [near, setNear] = useState(first)
  if (first && !near) setNear(true)
  const rests = near && stays
  useEffect(() => {
    const here = box.current
    if (!here || rests) return
    const watch = new IntersectionObserver((seen) => {
      const now = seen[seen.length - 1].isIntersecting
      // Somebody is writing in there.
      if (!now && here.querySelector('textarea')) return
      if (!now && here.childElementCount) was.current = here.offsetHeight
      setNear(now || first)
    }, { root: here.closest(SCROLLS), rootMargin: '1200px 0px' })
    watch.observe(here)
    return () => watch.disconnect()
  }, [rests, first])
  return <div {...rest} ref={box} style={near ? style : { ...style, height: was.current || height }}>{near && children()}</div>
}

/** From where to where each piece of so many lines goes. What is not that long stays in one piece. */
export function pieces(count: number, whole: number, each: number): [number, number][] {
  if (count <= whole) return [[0, count]]
  return Array.from({ length: Math.ceil(count / each) }, (_, i) => [i * each, Math.min(count, (i + 1) * each)])
}

/** One line can hold a whole picture as text, and no screen is that wide. */
const WIDE = 5000
export const cut = (line: string) => (line.length > WIDE ? `${line.slice(0, WIDE)}… and ${line.length - WIDE} more characters` : line)
/** How wide the widest line is, so that nothing moves sideways while pieces come and go. */
export const widest = (lines: string[]) => lines.reduce((most, line) => Math.max(most, line.length > WIDE ? WIDE + 40 : line.length + (line.match(/\t/g)?.length ?? 0)), 0)
