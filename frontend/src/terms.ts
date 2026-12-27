/** The person's own terminals. They run beside Harnex's window, so they go on when it is closed and opened again. */
import type { Id } from './crew'
import { ask, link } from './live/link'
import { trouble } from './live/sync'
import { get, set } from './store'

export interface Term { id: string; project: string; agent: Id | null; name: string; folder: string; ended: number | null }
export interface Shell { id: string; name: string }

/** Those of the open project, and those that belong to none. */
export const mine = (terms: Term[], project: string) => terms.filter((term) => !term.project || term.project === project)

export async function loadTerms() {
  if (!link.on) return
  try { const { all, shells } = await ask<{ all: Term[]; shells: Shell[] }>('GET', '/terminals'); set({ terms: all, shells }) } catch (why) { trouble(why) }
}

/** Shows one that was just made. The news of it may be here before the answer, or after it. */
export function showTerm(term: Term) {
  set(({ terms }) => ({ terms: terms.some(({ id }) => id === term.id) ? terms : [...terms, term], term: term.id, drawer: true }))
}

let starts = false
export async function openTerm(what: { agent?: Id; shell?: string } = {}) {
  if (!link.on) { set({ trouble: 'This is a sample, so there is no terminal here.' }); return }
  if (starts) return
  starts = true
  try {
    showTerm(await ask<Term>('POST', '/terminals', { ...what, project: get().project || null, cols: 0, rows: 0 }))
    if (what.shell) void loadTerms()
  } catch (why) { trouble(why) } finally { starts = false }
}

export async function closeTerm(id: string) {
  try { await ask('DELETE', `/terminals/${id}`) } catch (why) { trouble(why) }
}

/** With the command of a program in it, to sign in or to get it. */
export async function termFor(app: string, install: boolean) {
  try { showTerm(await ask<Term>('POST', `/harnesses/${app}/terminal`, { install })) } catch (why) { trouble(why) }
}

/** Opens the drawer, with a terminal when there is none, or puts it away. What runs in it goes on. */
export function toggleDrawer() {
  if (get().drawer) { set({ drawer: false }); return }
  if (link.on && mine(get().terms, get().project).length) set({ drawer: true })
  else void openTerm()
}

export function heardTerms(terms: Term[]) {
  const before = mine(get().terms, get().project).length
  set({ terms })
  // The last one ended, so there is nothing left to show.
  if (before && !mine(terms, get().project).length) set({ drawer: false })
}
