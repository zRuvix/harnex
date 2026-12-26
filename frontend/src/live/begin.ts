/** The first things that are done when real agents are behind the app. */
import { FOUND } from '../crew'
import { PROJECTS } from '../data/projects'
import { known, type IconName } from '../icons'
import { set } from '../store'
import { listen, load, projects } from './hear'
import { ask, link } from './link'
import type { Overview } from './shape'
import { startSync, trouble } from './sync'

/** What can be connected, as Harnex last told it. */
export function found() {
  FOUND.splice(0, Infinity, ...link.hello!.apps.map((app) => ({ id: app.id, app: app.name, icon: (known(app.icon) ? app.icon : 'cpu') as IconName, detail: app.hint, missing: !app.here, draws: app.draws })))
}

export async function begin() {
  if (!link.on || !link.hello) return
  const { projects: all, stopAtLimit, mainApp, atOnce, browserWindow } = link.hello
  found()
  // The sample goes, all of it.
  PROJECTS.length = 0
  set({ project: '', page: 'home', agents: [], tasks: [], nodes: [], wires: [], talk: [], logs: {}, changes: [], files: [], facts: [], tabs: [], mood: {}, plans: {}, one: '', stopAtLimit, mainApp: mainApp ?? '', atOnce: atOnce ?? 0, browserWindow: !!browserWindow })
  await projects(all as Overview[])
  startSync()
  listen()
  // Whoever comes back wants to go on where they were.
  const last = PROJECTS[0]
  if (last) await load(last.id, { page: 'chat' }).catch(trouble)
  // A day begins at midnight where the person is.
  ask('PUT', '/settings', { zone: -new Date().getTimezoneOffset() }).catch(trouble)
}
