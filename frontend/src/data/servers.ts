/** The person's servers, on which agents can build and try things. */
import type { Id } from '../crew'
import { ask, link } from '../live/link'
import { trouble } from '../live/sync'
import { get, set } from '../store'
import { showTerm, type Term } from '../terms'

export interface Server { id: string; name: string; /** An address, or a name from the settings of ssh. */ host: string; user: string; /** Zero for the usual one. */ port: number; /** A file with a key, when ssh does not find it by itself. */ key: string; /** Where agents work on it. */ folder: string }
export type NewServer = Omit<Server, 'id'>
/** What came of looking at one. `fix` says what the person can do: get to know it, or put a key there. */
export interface Checked { ok: boolean; why: string; fix?: 'know' | 'key' | ''; system?: string; cores?: number | null; has?: string[] }

export const serverOf = (id?: string) => get().servers.find((each) => each.id === id)
export const addressOf = ({ user, host, port }: Pick<Server, 'user' | 'host' | 'port'>) => `${user ? `${user}@` : ''}${host}${port ? `:${port}` : ''}`

/** Gives back its id. */
export async function saveServer(id: string | null, next: NewServer): Promise<string | null> {
  if (!link.on) {
    const at = next.host.lastIndexOf('@')
    const host = next.host.slice(at + 1)
    const made = { ...next, host, user: at > 0 ? next.host.slice(0, at) : next.user, name: next.name || host, folder: next.folder || 'harnex', id: id ?? `s${Date.now()}` }
    set(({ servers }) => ({ servers: id ? servers.map((each) => (each.id === id ? made : each)) : [...servers, made] }))
    return made.id
  }
  try {
    const all = await ask<Server[]>(id ? 'PUT' : 'POST', id ? `/servers/${id}` : '/servers', next)
    set({ servers: all })
    return id ?? all.at(-1)!.id
  } catch (why) { trouble(why); return null }
}

export async function dropServer(id: string) {
  if (!link.on) { set(({ servers }) => ({ servers: servers.filter((each) => each.id !== id) })); return }
  try { set({ servers: await ask<Server[]>('DELETE', `/servers/${id}`) }) } catch (why) { trouble(why) }
}

export async function checkServer(what: NewServer): Promise<Checked> {
  if (!link.on) { await new Promise((resolve) => setTimeout(resolve, 600)); return { ok: true, why: '', system: 'Linux x86_64', cores: 4, has: ['tar', 'git', 'node', 'docker'] } }
  try { return await ask<Checked>('POST', '/servers/check', what) } catch (why) { return { ok: false, why: why instanceof Error ? why.message : String(why) } }
}

/** A terminal on it. With `key`, it puts a key there, and the password for that is typed in there once. */
export async function serverTerm(id: Id, key = false): Promise<Term | null> {
  if (!link.on) { set({ trouble: 'This is a sample, so no terminal opens here.' }); return null }
  try { const term = await ask<Term>('POST', `/servers/${id}/terminal`, { key, project: get().project || null }); showTerm(term); return term } catch (why) { trouble(why); return null }
}
