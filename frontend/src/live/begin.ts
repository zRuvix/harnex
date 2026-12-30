/** The first things that are done when real agents are behind the app. */
import { loadTerms } from '../terms'
import { FOUND, nameOfNew, unnamed } from '../crew'
import { PROJECTS } from '../data/projects'
import { known, type IconName } from '../icons'
import { set } from '../store'
import { listen, load, projects } from './hear'
import { ask, link } from './link'
import type { Overview } from './shape'
import { sayWhere } from './here'
import { watchUpdates } from './update'
import { startSync, trouble } from './sync'
import { soundsFrom } from '../data/sounds'

/** What can be connected, as Harnex last told it. */
export function found() {
  FOUND.splice(0, Infinity, ...link.hello!.apps.map((app) => ({ id: app.id, app: app.name, icon: (known(app.icon) ? app.icon : 'cpu') as IconName, detail: app.hint, missing: !app.here || !!app.off, off: app.off, draws: app.draws })))
}

/** Agents were once called like their program, and then like people. They get a name too, once: whoever is called so later is because the person wants it. */
async function nameAll(all: Overview[]) {
  const DONE = 'harnex-named-2'
  try { if (localStorage.getItem(DONE)) return } catch { return }
  const sent: Promise<unknown>[] = []
  for (const { id, agents } of all) for (const agent of agents) {
    if (!unnamed(agent)) continue
    const name = nameOfNew(agent.id, agents.map((each) => each.name))
    agent.name = name
    sent.push(ask('PATCH', `/projects/${id}/agents/${agent.id}`, { name }))
  }
  try { await Promise.all(sent); localStorage.setItem(DONE, '1') } catch (why) { trouble(why) }
}

export async function begin() {
  if (!link.on || !link.hello) return
  const { projects: all, stopAtLimit, mainApp, atOnce, browserWindow, folded, sizes, servers, tell, discord, sounds, updates, keepAll, inFolder } = link.hello
  found()
  // The sample goes, all of it.
  PROJECTS.length = 0
  set({ project: '', page: 'home', agents: [], tasks: [], nodes: [], wires: [], talk: [], logs: {}, changes: [], files: [], facts: [], tabs: [], mood: {}, plans: {}, one: '', stopAtLimit, mainApp: mainApp ?? '', atOnce: atOnce ?? 0, browserWindow: !!browserWindow, updates: updates ?? true, keepAll: !!keepAll, inFolder: !!inFolder, folded: folded ?? [], sizes: sizes ?? {}, servers: servers ?? [], ...(tell && { tell }), sounds: soundsFrom(sounds), ...(discord && { discord }) })
  await nameAll(all as Overview[])
  await projects(all as Overview[])
  void loadTerms()
  startSync()
  sayWhere()
  watchUpdates()
  listen()
  // Whoever comes back wants to go on where they were.
  const last = PROJECTS[0]
  if (last) await load(last.id, { page: 'chat' }).catch(trouble)
  // A day begins at midnight where the person is.
  ask('PUT', '/settings', { zone: -new Date().getTimezoneOffset() }).catch(trouble)
}
