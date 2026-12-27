/** The project's own git: what is not in a commit yet, and the pull request of the branch. */
import type { Id } from '../crew'
import { ask } from '../live/link'
import { act, at, trouble } from '../live/sync'
import type { Changed } from './changes'

export interface Loose { path: string; how: 'new' | 'gone' | 'changed' | 'clash'; private: boolean }
export interface Harbor { git: boolean; branch: string; main: string; sent: boolean; ahead: number; behind: number; remote: string; web: string | null; files: Loose[]; kept: { title: string; by: Id; files: string[] }[] }
export interface Pull { number: number; title: string; url: string; state: 'open' | 'draft' | 'merged' | 'closed'; checks: { name: string; state: 'good' | 'bad' | 'wait'; url: string }[]; remarks: { by: string; text: string; place: string }[] }

export const harbor = () => act<Harbor>('GET', at('/git'))
/** Quiet: without GitHub's program there is a word on the page and no alarm. */
export const pull = () => ask<Pull | null>('GET', at('/git/pull'))
export const fileOf = (path: string) => act<Changed[]>('GET', at(`/git/file?path=${encodeURIComponent(path)}`))
export const commit = (message: string, files: string[], branch: string | null) => act<{ commit: string }>('POST', at('/git/commit'), { message, files, branch })
export const words = (agent: Id, files: string[]) => act<{ message: string }>('POST', at('/git/words'), { agent, files })
export const push = () => act('POST', at('/git/push'))
export const openPull = (title: string, body: string, draft: boolean) => act<{ url: string }>('POST', at('/git/pull'), { title, body, draft })
export const fix = async (to: Id) => { try { await ask('POST', at('/git/pull/fix'), { to }); return true } catch (why) { trouble(why); return false } }

/** What a commit could say, from the names of what was kept. */
export function saidBy({ kept }: Harbor, chosen: Set<string>) {
  const titles = [...new Set(kept.filter(({ files }) => files.some((path) => [...chosen].some((one) => one === path || one.endsWith(`/${path}`)))).map(({ title }) => title.trim().replace(/[.…]+$/, '')))]
  if (titles.length < 2) return titles[0] ?? ''
  return `${titles[0]}, and ${titles.length - 1} more\n\n${titles.map((title) => `- ${title}`).join('\n')}`
}
/** A name for a branch out of the first line of a commit. */
export const branchFrom = (message: string) => message.split('\n')[0].toLowerCase().normalize('NFKD').replace(/[^a-z0-9]+/g, '-').replace(/^-+|-+$/g, '').slice(0, 42).replace(/-+$/, '')
