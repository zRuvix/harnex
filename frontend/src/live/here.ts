/** Tells Harnex which page the person is on, for Discord. It finds the words by itself, in `engine/src/discord.rs`. */

import { get, subscribe, type Page } from '../store'
import { ask } from './link'

const DOING: Partial<Record<Page, string>> = { chat: 'chat', start: 'start', review: 'review', canvas: 'canvas', tasks: 'tasks', shared: 'files', browser: 'browser' }
/** After so long in another window, the person is not at it any more. */
const GONE = 5 * 60_000

let idle = false
let sent = ''
let timer = 0

function say() {
  timer = 0
  const { page, project, one, discord } = get()
  if (!discord.on) { sent = ''; return }
  const here = JSON.stringify({ doing: idle ? 'idle' : DOING[page] ?? 'other', project, agent: page === 'chat' ? one : '' })
  if (here === sent) return
  sent = here
  // It is said again with the next page, so nobody has to hear that it did not work.
  ask('PUT', '/here', JSON.parse(here)).catch(() => { sent = '' })
}
const soon = () => { timer ||= window.setTimeout(say, 300) }

export function sayWhere() {
  let gone = 0
  const left = () => { window.clearTimeout(gone); gone = window.setTimeout(() => { idle = true; soon() }, GONE) }
  addEventListener('blur', left)
  addEventListener('focus', () => { window.clearTimeout(gone); idle = false; soon() })
  if (!document.hasFocus()) left()
  let seen = get()
  subscribe(() => {
    const now = get()
    if (now.page !== seen.page || now.one !== seen.one || now.project !== seen.project || now.discord !== seen.discord) soon()
    seen = now
  })
  soon()
}
