/** Minimize, maximize and close, for the desktop window. It has no bar of its own, so the top of the app is that bar. */
import { useEffect, useState } from 'react'

type Does = 'minimize' | 'toggle_maximize' | 'close' | 'is_maximized'
declare global {
  interface Window {
    /** Set by the desktop program when the page has to draw these keys. */
    harnexWindow?: boolean
    __TAURI_INTERNALS__?: { invoke: <T>(name: string, args?: object) => Promise<T> }
  }
}

export const ownWindow = !!window.harnexWindow && !!window.__TAURI_INTERNALS__
if (ownWindow) document.documentElement.dataset.window = 'own'

const tell = <T,>(what: Does) => window.__TAURI_INTERNALS__!.invoke<T>(`plugin:window|${what}`)
const does = (what: Does) => () => { tell(what).catch((why: unknown) => console.error(`The window did not ${what}`, why)) }

export function WindowKeys() {
  const [full, setFull] = useState(false)
  useEffect(() => {
    if (!ownWindow) return
    // Windows can maximize it as well: with a double click, a key, or a drag to the edge.
    const look = () => { tell<boolean>('is_maximized').then(setFull, () => {}) }
    look()
    addEventListener('resize', look)
    return () => removeEventListener('resize', look)
  }, [])
  if (!ownWindow) return null
  return (
    <div className="window-keys" role="group" aria-label="Window">
      <button type="button" aria-label="Minimize" title="Minimize" onClick={does('minimize')}><Drawing d="M1 6h10" /></button>
      <button type="button" aria-label={full ? 'Restore' : 'Maximize'} title={full ? 'Restore' : 'Maximize'} onClick={does('toggle_maximize')}><Drawing d={full ? 'M1.5 4h6.5v6.5H1.5zM4 4V1.5h6.5V8H8' : 'M1.5 1.5h9v9h-9z'} /></button>
      <button type="button" className="window-close" aria-label="Close" title="Close" onClick={does('close')}><Drawing d="M1.5 1.5l9 9M10.5 1.5l-9 9" /></button>
    </div>
  )
}

const Drawing = ({ d }: { d: string }) => <svg className="icon" viewBox="0 0 12 12" width={12} height={12} fill="none" stroke="currentColor" strokeWidth={1.4} strokeLinejoin="round" strokeLinecap="round" aria-hidden="true"><path d={d} /></svg>
