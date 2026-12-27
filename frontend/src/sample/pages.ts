/** What the sample agents look at in the browser: two drawn pages, and a pointer that finds its way. */
import type { Id } from '../crew'
import { agentOf, get, log, set, type Tab } from '../store'
import { settings } from './files'
import { wait } from './story'

const COLORS = ['#e4572e', '#17bebb', '#ffc914', '#76b041', '#5a6ff0', '#b86bff', '#ff8fd0', '#8ea604']
const stores = () => `data:image/svg+xml,${encodeURIComponent(`<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1280 800" width="1280" height="800" font-family="Helvetica, Arial, sans-serif"><rect width="1280" height="800" fill="#fff"/><text x="80" y="92" font-size="34" font-weight="700" fill="#161616">Map apps</text><text x="80" y="126" font-size="17" fill="#6c6c6c">40 found, the most used first</text>${Array.from({ length: 24 }, (_, i) => {
  const x = 80 + (i % 8) * 142
  const y = 170 + Math.floor(i / 8) * 200
  const color = COLORS[(i * 5 + 3) % COLORS.length]
  const inside = [`<circle cx="${x + 52}" cy="${y + 44}" r="19" fill="#fff"/><path d="M${x + 38} ${y + 57}h28l-14 24z" fill="#fff"/>`, `<path d="M${x + 24} ${y + 78}l28-52 28 52-28-14z" fill="#fff"/>`, `<circle cx="${x + 52}" cy="${y + 52}" r="26" fill="none" stroke="#fff" stroke-width="9"/>`, `<path d="M${x + 18} ${y + 76}l22-34 16 20 12-14 18 28z" fill="#fff"/>`][i % 4]
  return `<rect x="${x}" y="${y}" width="104" height="104" rx="30" fill="${color}"/>${inside}<rect x="${x}" y="${y + 118}" width="${70 + (i * 13) % 30}" height="11" rx="5.5" fill="#161616"/><rect x="${x}" y="${y + 138}" width="${40 + (i * 7) % 30}" height="9" rx="4.5" fill="#b5b5b5"/>`
}).join('')}</svg>`)}`

const change = (owner: Id, what: Partial<Tab>) => set(({ tabs }) => ({ tabs: tabs.map((tab) => (tab.owner === owner ? { ...tab, ...what } : tab)) }))
const tabOf = (owner: Id) => get().tabs.find((tab) => tab.owner === owner)
let count = 0
async function open(owner: Id, url: string, title: string, shot: string) {
  await turn(owner)
  const tab: Tab = { id: `${owner}:1`, number: 1, front: true, owner, url, title, loading: true, taken: false, busy: true, doing: { what: 'open', x: 640, y: 400, count: ++count }, shot }
  set(({ tabs }) => ({ tabs: [...tabs.filter((each) => each.owner !== owner), tab] }))
  log(owner, `Opened ${url}`)
  await wait(500, owner)
  change(owner, { loading: false })
}
/** Waits while the person has the mouse. */
async function turn(owner: Id) { while (tabOf(owner)?.taken) await wait(200, owner) }
async function point(owner: Id, x: number, y: number, what = 'look') {
  await turn(owner)
  if (!tabOf(owner)) return
  change(owner, { busy: true, doing: { what, x, y, count: ++count } })
  await wait(what === 'look' ? 760 : 900, owner)
}

export async function browse(owner: Id, what: 'settings' | 'stores') {
  if (!agentOf(owner)?.may.web) return
  try {
    if (what === 'settings') {
      await open(owner, 'http://localhost:3000/settings', 'Settings, Atlas', settings(false))
      await wait(700, owner)
      log(owner, 'Read the page, 14 things to press')
      await point(owner, 708, 201)
      await point(owner, 786, 201, 'press')
      log(owner, 'Clicked "Dark"')
      change(owner, { shot: settings(true) })
      await wait(900, owner)
      await point(owner, 800, 303, 'press')
      await point(owner, 640, 406)
      await point(owner, 640, 506)
      log(owner, 'Took a picture of the page')
    } else {
      await open(owner, 'https://map-apps.example/top', 'Map apps', stores())
      log(owner, 'Read the page, 40 apps')
      for (const [x, y] of [[132, 222], [558, 222], [984, 422], [416, 622]]) await point(owner, x, y)
      log(owner, 'Compared the icons')
      await wait(1800, owner)
    }
  } finally { change(owner, { busy: false }) }
}
