/** Chats with Claude Code and Codex from before the project came into Harnex. */
import { FOUND, foundOf, makeAgent } from '../crew'
import { get, newId } from '../store'
import { load, projects } from './hear'
import { ask, link } from './link'
import { act, at, trouble } from './sync'

export interface OldChat { app: string; id: string; title: string; at: number }

/** Those of the open project that are not here yet, the newest first. */
export async function oldChats(): Promise<OldChat[]> {
  if (!link.on || !get().project) return []
  // It is only an offer. When it does not work nobody has to hear of it.
  try { return (await ask<OldChat[]>('GET', at('/old'))).filter(({ app }) => foundOf(app) && !foundOf(app)!.missing) } catch { return [] }
}

/** Lets them go on in here, and opens the newest. */
export async function bringOld(chats: OldChat[]) {
  const { project } = get()
  const taken = [...get().agents]
  let newest = ''
  // The oldest first, so that the newest is at the end like in every other list of chats.
  for (const { app, id: chat, title } of [...chats].reverse()) {
    const agent = makeAgent(foundOf(app)!, `${app}-${newId()}`, taken, { title })
    const made = await act('POST', `/projects/${project}/old`, { chat, agent })
    if (made) { taken.push(agent); newest = agent.id }
  }
  if (!newest || get().project !== project) return
  try { await load(project, { page: 'chat', one: newest }) } catch (why) { trouble(why) }
  void projects()
}

/** In words, whose chats these are. */
export const whose = (chats: OldChat[]) => FOUND.filter(({ id }) => chats.some(({ app }) => app === id)).map(({ app }) => app).join(' and ')
