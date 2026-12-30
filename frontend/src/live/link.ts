/** Whether real agents are behind the app, and how to ask Harnex for something. */

import type { Server } from '../data/servers'
import type { State } from '../store'

export interface App { id: string; name: string; icon: string; here: boolean; hint: string; draws: boolean; off?: boolean }
export interface Hello { name: string; version: string; apps: App[]; browser: boolean; projects: unknown[]; stopAtLimit: boolean; updates?: boolean; keepAll?: boolean; inFolder?: boolean; mainApp: string | null; atOnce: number; browserWindow: boolean; folded?: string[]; sizes?: Record<string, number>; servers?: Server[]; tell?: { outside: boolean; ask: boolean; done: boolean; change: boolean }; discord?: State['discord']; sounds?: Partial<State['sounds']> | null }

/** Without `on`, the app plays its sample. Everything that differs between the two asks this. */
export const link: { on: boolean; hello: Hello | null } = { on: false, hello: null }

/** An answer that is no. The words are meant for the person. */
export class No extends Error { constructor(readonly status: number, words: string) { super(words) } }

export async function ask<T = unknown>(method: string, path: string, body?: unknown): Promise<T> {
  const raw = body instanceof Blob
  let answer: Response
  try {
    answer = await fetch(`/api${path}`, { method, headers: body === undefined || raw ? undefined : { 'content-type': 'application/json' }, body: body === undefined ? undefined : raw ? body : JSON.stringify(body) })
  } catch { throw new No(0, 'Harnex does not answer') }
  const what = answer.headers.get('content-type')?.includes('json') ? await answer.json() : null
  if (!answer.ok) throw new No(answer.status, (what as { error?: string } | null)?.error ?? `That did not work (${answer.status})`)
  return what as T
}

export const socket = (path: string) => new WebSocket(`${location.origin.replace(/^http/, 'ws')}/api${path}`)

/** Looks whether Harnex is there. A page that was built as a sample does not ask. */
export async function connect() {
  if (import.meta.env.MODE === 'sample') return
  try {
    const hello = await ask<Hello>('GET', '/hello')
    if (hello?.name === 'Harnex') { link.on = true; link.hello = hello }
  } catch (why) {
    if (why instanceof No && why.status === 401) throw why
  }
}
