/** A newer Harnex. The backend looks for it, gets it and starts it (`server/src/update.rs`), and this shows how far it is. */
import { get, set } from '../store'
import { ask, link } from './link'

export interface Update {
  here: string
  /** Only when it is newer than this one. */
  latest: string | null
  notes: string | null
  page: string | null
  size: number | null
  /** Harnex can replace itself. If not, the page of the release is all there is. */
  can: boolean
  step: 'rest' | 'loading' | 'ready' | 'starting'
  /** How much of it is here, from 0 to 1. */
  part: number
  /** When GitHub last answered. */
  seen: number | null
  trouble: string | null
}

/** The version the person was already told about by itself. */
const TOLD = 'harnex-update-told'
const told = () => { try { return localStorage.getItem(TOLD) } catch { return null } }

let timer = 0
const next = (wait: number) => { clearTimeout(timer); timer = window.setTimeout(() => void look(), wait) }

function take(update: Update) {
  set({ update })
  // It opens by itself once for each version. After that it is a key in the bar.
  if (update.latest && told() !== update.latest) {
    try { localStorage.setItem(TOLD, update.latest) } catch { /* Then it opens at the next start again. */ }
    set({ updateBox: get().updateBox ?? 'itself' })
  }
  next(update.step === 'loading' ? 400 : 30 * 60_000)
}
async function look() {
  try { take(await ask<Update>('GET', '/update')) } catch { next(get().update?.step === 'loading' ? 2000 : 5 * 60_000) }
}
async function tell(what: 'look' | 'load' | 'start') {
  try { take(await ask<Update>('POST', `/update/${what}`)) } catch (why) {
    // Whatever it is now, the backend knows it best.
    await look()
    const update = get().update
    if (update) set({ update: { ...update, trouble: why instanceof Error ? why.message : String(why) } })
  }
}
export const lookForUpdate = () => tell('look')
export const loadUpdate = () => tell('load')
export const startUpdate = () => tell('start')

/** Not in the first seconds, when everything else is loaded. */
export const watchUpdates = () => { if (link.on) next(4000) }
