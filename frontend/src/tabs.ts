/** What the person can do with the pages agents have open. A tab goes by its own name, or by that of its agent for the one that agent uses. */
import type { Id } from './crew'
import { link } from './live/link'
import { act, at } from './live/sync'
import { get, set, type Tab } from './store'

const change = (id: string, what: Partial<Tab>) => set(({ tabs }) => ({ tabs: tabs.map((tab) => (tab.id === id ? { ...tab, ...what } : tab)) }))
/** The person takes the mouse from the agent, or gives it back. */
export const take = (id: string, taken: boolean) => { change(id, { taken }); if (link.on) void act('POST', at(`/tabs/${id}`), { do: taken ? 'take' : 'give' }) }
export function visit(id: string, typed: string) {
  const url = /^[a-z]+:\/\//i.test(typed) ? typed : /^(localhost|127\.|\[::1\])/.test(typed) ? `http://${typed}` : `https://${typed}`
  set({ watched: id })
  if (link.on) { void act('POST', at(`/tabs/${id}`), { do: 'go', url }); return }
  const owner = id.split(':')[0]
  set(({ tabs }) => ({ tabs: [...tabs.filter((tab) => tab.id !== id && tab.id !== `${owner}:1`), { id: id === owner ? `${owner}:1` : id, number: 1, front: true, owner, url, title: url.replace(/^\w+:\/\//, ''), loading: false, taken: false }] }))
}
/** One more tab for an agent, empty and ready for an address. */
export async function another(owner: Id) {
  if (!link.on) { const number = Math.max(0, ...get().tabs.filter((tab) => tab.owner === owner).map((tab) => tab.number)) + 1; set(({ tabs }) => ({ tabs: [...tabs, { id: `${owner}:${number}`, number, front: false, owner, url: '', title: '', loading: false, taken: false }], watched: `${owner}:${number}` })); return }
  const made = await act<Tab>('POST', at(`/tabs/${owner}`), { do: 'new' })
  if (made) set({ watched: made.id })
}
export function close(id: string) { if (link.on) void act('DELETE', at(`/tabs/${id}`)); set(({ tabs }) => ({ tabs: tabs.filter((tab) => tab.id !== id && tab.owner !== id) })) }
export const step = (id: string, what: 'back' | 'forward' | 'reload') => { if (link.on) void act('POST', at(`/tabs/${id}`), { do: what }) }
/** What it does there, in words that go after its name. */
export const DOES: Record<string, string> = { open: 'opens the page', look: 'looks at the page', read: 'reads the page', press: 'presses something', move: 'moves the mouse', write: 'types', type: 'types', key: 'presses a key', scroll: 'scrolls', wait: 'waits for the page', picture: 'takes a picture', pick: 'chooses something' }
