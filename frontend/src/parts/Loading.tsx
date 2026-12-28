/** The logo that draws itself again and again: Harnex itself is getting something. An agent that is at
    work has the nine dots instead, see `Nine.tsx`. `scripts/loading.mjs` makes the picture. */
import type { ReactNode } from 'react'
import { useStore } from '../store'

/** Small, in front of words or instead of something else small. */
export function Logo({ size = 20 }: { size?: number }) {
  const calm = useStore((state) => state.calm)
  return <img className="logo-loads" src={calm ? './icon.svg' : './loading.svg'} width={size} height={size} alt="" draggable={false} />
}

/** Large, in the middle of a place that is still empty. It waits a moment, so that what is quick does not flicker. */
export const Loading = ({ children, className = '' }: { children?: ReactNode; className?: string }) => (
  <div className={`loading ${className}`} role="status" aria-label={children ? undefined : 'Loading'}><Logo size={52} />{children && <p>{children}</p>}</div>
)
