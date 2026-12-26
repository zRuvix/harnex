/** What the person does, sent to real agents. What comes of it arrives as news, see `hear.ts`. */
import type { Id } from '../crew'
import { agentOf, get } from '../store'
import type { Story } from '../story'
import type { RawTask } from './shape'
import { act, at } from './sync'

/** A task has a short name. When somebody writes more than that, the rest is what it should know. */
export function titled(text: string) {
  const [line] = text.split('\n')
  const title = line.length <= 80 ? line : `${line.slice(0, 79).replace(/\s+\S*$/, '')}…`
  return { title, note: title === text ? undefined : text }
}

const pass = (id: number, to: Id) => { const task = get().tasks.find((each) => each.id === id); if (task && task.owner !== to && agentOf(to)) void act('POST', at(`/tasks/${id}/give`), { to }) }
const none = () => {}

export const live: Story = {
  start: async () => {},
  tell: async (to, text, files = []) => { await act('POST', at('/tell'), { to, text, files }) },
  give: async (to, text, files = []) => { await act('POST', at('/tasks'), { ...titled(text), owner: to, files }) },
  stop: (id) => { void act('POST', at(`/agents/${id}/stop`)) },
  bring: async (from, to) => { await act('POST', at(`/agents/${to}/bring`), { from }) },
  assign: pass,
  pass,
  finish: (id) => { void act('POST', at(`/tasks/${id}/done`)) },
  reply: (id, how) => { void act('POST', at(`/asks/${id}`), typeof how === 'string' ? how : { words: how.words }) },
  share: async (_, to, file, text = '') => { await act('POST', at(`/files/${file}/give`), { to, text }) },
  isWorking: (id) => Object.values(get().turns).includes(id),
  // Nobody knows how long a real agent takes, so nothing is said about it.
  leftOf: () => null,
  // An agent writes down its own steps when it starts.
  stepsFor: () => [],
  free: none, drop: none, dropAll: none, resume: none,
}

/** A task that is nobody's yet. Harnex gives it its number. */
export const newTask = async (what: { title: string; note?: string; owner?: Id }) => (await act<RawTask>('POST', at('/tasks'), { ...titled(what.title), ...what.note && { note: what.note }, owner: what.owner }))?.id ?? null
