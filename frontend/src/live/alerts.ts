/** Calls the person back while they look at something else. The desktop window does it by itself, see `desktop/src/main.rs`. */
import type { Id } from '../crew'
import { openProject } from '../desk'
import { get } from '../store'

export interface Alert { agent: Id; title: string; text: string }
export const inWindow = '__TAURI_INTERNALS__' in window
/** What the browser says to it: nothing asked yet, yes, no, or that it cannot. */
export const allowed = () => (inWindow ? 'granted' : 'Notification' in window ? Notification.permission : 'denied')
export const askLeave = async () => ('Notification' in window ? Notification.requestPermission() : 'denied')

export function callBack(project: string, { agent, title, text }: Alert) {
  if (inWindow || !get().tell.outside || document.hasFocus() || allowed() !== 'granted') return
  // With the same tag, two windows of Harnex show it once.
  const note = new Notification(title, { body: text, tag: `${project} ${agent}`, icon: '/icon.svg' })
  note.onclick = () => { window.focus(); openProject(project, 'chat', { one: agent }); note.close() }
}

/** Somebody pressed one that the desktop window showed. */
type Wanted = { project: string; agent: Id }
const lead = ({ project, agent }: Wanted) => openProject(project, 'chat', { one: agent })
addEventListener('harnex-open', (event) => { void lead((event as CustomEvent<Wanted>).detail) })
/** The window was closed for long and is made new for this. */
export function leadThere() {
  const page = window as { harnexOpen?: Wanted | null }
  if (page.harnexOpen) void lead(page.harnexOpen)
  page.harnexOpen = null
}
