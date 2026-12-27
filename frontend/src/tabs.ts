/** What the person can do with the page an agent has open. */
import type { Id } from './crew'
import { link } from './live/link'
import { act, at } from './live/sync'
import { set, type Tab } from './store'

const change = (owner: Id, what: Partial<Tab>) => set(({ tabs }) => ({ tabs: tabs.map((tab) => (tab.owner === owner ? { ...tab, ...what } : tab)) }))
/** The person takes the mouse from the agent, or gives it back. */
export const take = (owner: Id, taken: boolean) => { change(owner, { taken }); if (link.on) void act('POST', at(`/tabs/${owner}`), { do: taken ? 'take' : 'give' }) }
export function visit(owner: Id, typed: string) {
  const url = /^[a-z]+:\/\//i.test(typed) ? typed : /^(localhost|127\.|\[::1\])/.test(typed) ? `http://${typed}` : `https://${typed}`
  set({ watched: owner })
  if (link.on) { void act('POST', at(`/tabs/${owner}`), { do: 'go', url }); return }
  set(({ tabs }) => ({ tabs: [...tabs.filter((tab) => tab.owner !== owner), { owner, url, title: url.replace(/^\w+:\/\//, ''), loading: false, taken: false }] }))
}
export function close(owner: Id) { if (link.on) void act('DELETE', at(`/tabs/${owner}`)); set(({ tabs }) => ({ tabs: tabs.filter((tab) => tab.owner !== owner) })) }
export const step = (owner: Id, what: 'back' | 'forward' | 'reload') => { if (link.on) void act('POST', at(`/tabs/${owner}`), { do: what }) }
/** What it does there, in words that go after its name. */
export const DOES: Record<string, string> = { open: 'opens the page', look: 'looks at the page', read: 'reads the page', press: 'presses something', type: 'types', key: 'presses a key', scroll: 'scrolls', wait: 'waits for the page', picture: 'takes a picture', pick: 'chooses something' }
