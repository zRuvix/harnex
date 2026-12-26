/** Time in the app, in minutes since it was opened. What happened before that has a time below zero. */
import { link } from './live/link'
import { get } from './store'

/** The sample runs twelve times as fast as a real clock, so that a day of work can be watched. */
let minutes = 0
let last = 0
const opened = Date.now()

export const minute = () => (link.on ? (Date.now() - opened) / 60_000 : minutes)
/** A real time, as minutes of the app. */
export const at = (time: number) => (time - opened) / 60_000

export function startClock() {
  if (link.on) return
  last = performance.now()
  setInterval(() => {
    const now = performance.now()
    if (!get().paused) minutes += Math.min(1, (now - last) / 5000)
    last = now
  }, 100)
}

export function ago(at: number) {
  const past = Math.round(minute() - at)
  if (past < 1) return 'now'
  if (past < 60) return `${past} min ago`
  const hours = Math.round(past / 60)
  return hours < 24 ? `${hours} h ago` : hours < 48 ? 'yesterday' : `${Math.round(hours / 24)} days ago`
}

export function long(from: number, to: number) {
  const time = Math.max(1, Math.round(to - from))
  return time < 60 ? `${time} min` : `${Math.floor(time / 60)} h ${time % 60} min`
}
