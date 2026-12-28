/** Stands in for real agents. It plays out what they would say and do, each in a chat of its own, so that everything can be tried. */
import { YOU, type Id } from '../crew'
import { board } from '../canvas/board'
import { minute } from '../clock'
import { sfx } from '../sound'
import type { Answer, Story } from '../story'
import { addTalk, agentOf, changeAgent, changeTalk, changeTask, get, log, nameOf, newId, set, setMood, type Helper, type SharedFile, type Task } from '../store'
import { ICON, SCREEN } from './files'
import { browse } from './pages'

/** Each run of an agent has a number. Whoever is stopped or written to anew has another one. */
const runs = new Map<Id, number>()
class Stopped extends Error {}

/** Waits, and waits longer while everything, or this agent, is stopped. */
export async function wait(ms: number, who?: Id) {
  const run = who && runs.get(who)
  while (ms > 0) {
    await new Promise((resolve) => setTimeout(resolve, Math.min(50, ms)))
    if (who && (runs.get(who) !== run || !agentOf(who))) throw new Stopped()
    if (!get().paused && !(who && agentOf(who)?.held)) ms -= 50
  }
}

const colorOf = (id: Id) => agentOf(id)?.color ?? '#ffffff'
const atWork = new Set<Id>()
const free = (id: Id) => { if (agentOf(id)) setMood(id, get().talk.some((talk) => talk.kind === 'ask' && talk.from === id && !talk.answer) ? 'ask' : atWork.has(id) ? 'work' : 'idle') }

// What an agent can do ---------------------------------------------------------

/** Says something as a model does: a few words at a time. */
async function speak(id: Id, text: string) {
  const words = text.split(/(?<=\s)/)
  for (let i = 0; i < words.length; i += 2) {
    set(({ words: all }) => ({ words: { ...all, [id]: words.slice(0, i + 2).join('') } }))
    await wait(46, id)
  }
}
const hush = (id: Id) => set(({ words }) => { const { [id]: _, ...rest } = words; return { words: rest } })
async function think(id: Id, text: string) { await speak(id, text); hush(id); log(id, text, true) }
async function did(id: Id, text: string, ms = 900) { await wait(ms * (0.7 + Math.random() * 0.6), id); log(id, text) }

const plan = (id: Id, steps: string[], done = 0) => set(({ plans }) => ({ plans: { ...plans, [id]: steps.map((text, i) => ({ text, done: i < done })) } }))
const tick = (id: Id, count = 1) => set(({ plans }) => { let left = count; return { plans: { ...plans, [id]: (plans[id] ?? []).map((step) => (!step.done && left-- > 0 ? { ...step, done: true } : step)) } } })

/** Answers whoever wrote. */
async function say(from: Id, to: Id, text: string) {
  await speak(from, text)
  hush(from)
  const id = newId()
  addTalk({ id, kind: 'say', from, to, text, typing: false })
  if (to === YOU) return
  setMood(from, 'talk')
  const short = text.length > 150 ? `${text.slice(0, 149)}…` : text
  set(({ says }) => ({ says: { ...says, [from]: { id, text: short } } }))
  setTimeout(() => { if (get().says[from]?.id === id) set(({ says }) => ({ says: { ...says, [from]: undefined } })) }, 3200)
  await board.send(from, to, colorOf(from))
}

/** Several helpers at once, each on a part of the work. */
async function help(id: Id, parts: { title: string; kind: string; lines: string[] }[]) {
  const put = (helper: Helper) => set(({ helpers }) => ({ helpers: helpers.some((each) => each.id === helper.id) ? helpers.map((each) => (each.id === helper.id ? helper : each)) : [...helpers, helper] }))
  await Promise.all(parts.map(async ({ title, kind, lines }, i) => {
    await wait(i * 350, id)
    let helper: Helper = { id: `h${newId()}`, agent: id, title, kind, line: '', state: 'going', steps: 0, at: minute() }
    put(helper)
    board.ringAt(id, colorOf(id), 180)
    try { for (const line of lines) { await wait(1100 + Math.random() * 900, id); helper = { ...helper, line, steps: helper.steps + 1 }; put(helper) } } catch (why) { put({ ...helper, state: 'failed', end: minute() }); throw why }
    put({ ...helper, state: 'done', end: minute() })
  }))
}

let answer: { id: number; from: Id; give: (how: Answer) => void } | undefined
/** Stops and waits for the person. */
function ask(from: Id, text: string, more: { always?: boolean; open?: boolean } = {}): Promise<boolean> {
  const id = newId()
  addTalk({ id, kind: 'ask', from, to: YOU, text, ...more })
  setMood(from, 'ask')
  sfx.ask()
  return new Promise((resolve) => {
    answer = { id, from, give: (how) => {
      answer = undefined
      changeTalk(id, { answer: how === 'no' ? 'no' : 'yes', ...(typeof how === 'object' && { reply: how.words }) })
      const may = agentOf(from)?.may
      if (how === 'always' && may) changeAgent(from, { may: { ...may, run: true } })
      free(from)
      resolve(how !== 'no')
    } }
  })
}
const reply = (id: number, how: Answer) => { if (answer?.id === id) answer.give(how) }

/** Something new is on the shelf. The same thing is not made twice. */
export function make(what: Omit<SharedFile, 'id' | 'at' | 'to'>) {
  const old = get().files.find(({ name, by }) => name === what.name && by === what.by)
  if (old) return old
  const file: SharedFile = { ...what, id: newId(), at: minute(), to: [] }
  set(({ files }) => ({ files: [...files, file] }))
  if (what.by !== YOU) log(what.by, `Made ${file.name}`)
  return file
}
async function share(from: Id, to: Id, id: number, text = '') {
  const file = get().files.find((each) => each.id === id)
  if (!file || !agentOf(to)) return
  addTalk({ id: newId(), kind: 'share', from, to, file: id, name: file.name, mime: file.mime, text })
  set(({ files }) => ({ files: files.map((each) => (each.id === id && each.by !== to && !each.to.includes(to) ? { ...each, to: [...each.to, to] } : each)) }))
  await board.send(from, to, colorOf(from), file.name)
}
async function bring(from: Id, to: Id) {
  const files = [...new Set(get().changes.filter((change) => change.by === from && change.state === 'open').flatMap((change) => change.files.map(({ path }) => path)))]
  if (!files.length || !agentOf(to)) return
  addTalk({ id: newId(), kind: 'note', from, to, text: `${nameOf(to)} got what ${nameOf(from)} changed: ${files.join(', ')}` })
  await board.send(from, to, colorOf(from), files.length === 1 ? files[0] : `${files.length} files`)
}

// Turns -----------------------------------------------------------------------

/** What waits for each one. Like real ones, they do one thing after the other. */
const queue = new Map<Id, (() => Promise<void>)[]>()
async function work(id: Id, turn: () => Promise<void>) {
  const mine = queue.get(id) ?? []
  queue.set(id, [...mine, turn])
  if (atWork.has(id)) return
  atWork.add(id)
  try {
    for (let next = queue.get(id)?.shift(); next && agentOf(id); next = queue.get(id)?.shift()) {
      runs.set(id, (runs.get(id) ?? 0) + 1)
      if (get().mood[id] !== 'ask') setMood(id, 'work')
      try { await next(); setMood(id, 'done'); board.ringAt(id, colorOf(id), 300) } catch (why) { if (!(why instanceof Stopped)) throw why }
      hush(id)
    }
  } finally { atWork.delete(id); setTimeout(() => free(id), 900) }
}

function stop(id: Id) {
  queue.set(id, [])
  runs.set(id, (runs.get(id) ?? 0) + 1)
  if (answer?.from === id) answer.give('no')
  const words = get().words[id]
  hush(id)
  if (words) addTalk({ id: newId(), kind: 'say', from: id, to: YOU, text: words, typing: false })
  log(id, 'You stopped it')
  set(({ helpers }) => ({ helpers: helpers.map((helper) => (helper.agent === id && helper.state === 'going' ? { ...helper, state: 'failed', end: minute() } : helper)) }))
}

/** What goes on in the map app when it is opened. They work side by side, and now and then one needs something of another. */
const STORY: Record<Id, () => Promise<void>> = {
  claude: async () => {
    await wait(1200, 'claude')
    await think('claude', 'The switch is in. Now the small text: there are 31 places with a grey of their own, so I look at them side by side.')
    await help('claude', [
      { title: 'Small text on the map pages', kind: 'Explore', lines: ['Read src/map/Legend.tsx', 'Read src/map/Scale.tsx', 'Found 9 greys'] },
      { title: 'Small text in the trip pages', kind: 'Explore', lines: ['Read src/trips/Card.tsx', 'Searched for "#6f6f6f"', 'Found 14 greys', 'Compared them'] },
      { title: 'Small text in the menus', kind: 'Explore', lines: ['Read src/ui/Menu.tsx', 'Found 8 greys'] },
    ])
    await did('claude', 'Changed src/styles/dark.css')
    await did('claude', 'Changed src/map/Legend.tsx')
    tick('claude')
    if (agentOf('claude')?.may.run || !get().askRun || await ask('claude', 'Can I run npm test? It takes about a minute.', { always: true })) {
      await did('claude', 'Ran npm test, 43 passed', 1800)
      tick('claude')
    } else await did('claude', 'Read the tests instead')
    await say('claude', YOU, 'Dark mode is in, and it follows the system until people choose.\n\n- The switch is under **Look**, with `Light`, `Dark` and `System`\n- The choice stays after a restart\n- 31 greys are down to three, and all of them pass for small text\n\nOne thing is left: the page flashes white for a moment when it starts in the dark. Should I fix that too?')
  },
  codex: async () => {
    await wait(9000, 'codex')
    await did('codex', 'Read src/auth/session.ts')
    await did('codex', 'Ran npm test, 40 passed', 2200)
    await say('codex', YOU, 'Both tests for links from outside pass now as well. The change is ready for you to look at.')
  },
  agy: async () => {
    await wait(14_000, 'agy')
    await think('agy', `${nameOf('claude')} has the dark theme in its copy by now. I take that, so that I see the real thing.`)
    await bring('claude', 'agy')
    await browse('agy', 'settings')
    await wait(1200, 'agy')
    const picture = make(SCREEN)
    await share('agy', 'claude', picture.id, 'This is how it looks now. The switch works, but the page is white for one frame when it starts.')
    await browse('agy', 'stores')
    await say('agy', YOU, 'The dark settings page holds up. I could reach everything with the keyboard, and nothing jumps.\n\nThere is one flash of white at the start. I gave Claude Code a picture of it.')
  },
  open: async () => {
    await did('open', 'Changed src/map/colors.ts')
    await did('open', 'Ran npm run build', 2000)
    await think('open', 'Down to 214 KB. The font is next: it loads four weights and uses two.')
    await help('open', [{ title: 'Which weights are used', kind: 'Search', lines: ['Searched for "font-weight"', 'Read 22 files', 'Only 500 and 700'] }, { title: 'Pictures over 100 KB', kind: 'Search', lines: ['Looked at public/', 'Found 3 of them'] }])
    await did('open', 'Changed src/styles/fonts.css')
    await did('open', 'Ran npm run build', 1700)
    await say('open', YOU, 'The first load is at 1.4 seconds on a slow phone, from 4.1.\n\n1. The map only loads on pages that show one\n2. Two font weights are gone\n3. Three pictures are WebP now\n\nNone of this touches what Codex did. Claude Code also changed `src/theme.ts`, on other lines.')
  },
}
/** One of them sends something back once more, so that there is a bit of life later on. */
const LATER: [Id, () => Promise<void>][] = [
  ['codex', async () => {
    const icon = make(ICON)
    await share('codex', 'claude', icon.id, 'You asked for an icon that works in the dark as well. Two hills from above, and the path between them.')
    await did('codex', 'Looked at the shared files')
  }],
  ['claude', async () => {
    await did('claude', 'Looked at the shared files')
    await did('claude', 'Changed src/ui/Logo.tsx')
    await say('claude', 'codex', 'The icon is in, thanks. I took it one size smaller for the menu.')
  }],
]

let started = false
async function start() {
  if (started) return
  started = true
  for (const { id } of get().agents) free(id)
  if (get().project !== 'atlas') return
  for (const [id, turn] of Object.entries(STORY)) void work(id, turn)
  await wait(52_000)
  for (const [id, turn] of LATER) { if (get().project === 'atlas' && agentOf(id)) void work(id, turn); await wait(9000) }
}

// What the person does ----------------------------------------------------------

const trim = (text: string) => { const line = text.trim().split('\n')[0]; return line.length > 60 ? `${line.slice(0, 59).trimEnd()}…` : line }
const ENDS = [
  'Done. It was in one place, so the change is small.\n\n- I changed `src/app/layout.tsx`\n- Everything else stays as it was\n\nHave a look at it in **Changes** when you want.',
  'That works now. I tried it in the light and in the dark, and with the keyboard alone.',
  'I looked into it. There are two ways:\n\n1. **A small one.** It takes the value that is there already. Nothing else has to change.\n2. **A clean one.** It moves the value into the theme, so that nobody has to look for it again.\n\nI would take the second. Should I?',
]
let ended = 0

function tell(to: Id, text: string, files: number[] = []): Promise<void> {
  const agent = agentOf(to)
  if (!agent) return Promise.resolve()
  if (text) addTalk({ id: newId(), kind: 'say', from: YOU, to, text, typing: false })
  for (const file of files) void share(YOU, to, file)
  if (!agent.title || agent.held) changeAgent(to, { title: agent.title ?? (trim(text) || 'A file from you'), held: false })
  board.ringAt(to, '#ffffff', 260)
  return work(to, async () => {
    if (!get().logs[to]?.length) { setMood(to, 'waking'); await did(to, `Starting ${agent.runsOn}`, 700); setMood(to, 'work'); await did(to, 'Connected', 400) }
    plan(to, ['Read the code around it', 'Change it', 'Try it out'])
    if (files.length) await did(to, 'Looked at the file you sent')
    await did(to, 'Read src/app/layout.tsx')
    await did(to, 'Searched for where it is used')
    tick(to)
    await think(to, 'I see where this is decided. It is one line, and three places use it.')
    if (agent.may.write || await ask(to, 'Can I change src/app/layout.tsx?', { always: true })) await did(to, 'Changed src/app/layout.tsx')
    tick(to)
    await did(to, 'Read it once more')
    tick(to)
    await say(to, YOU, ENDS[ended++ % ENDS.length])
  })
}

// Tasks: a list of what should still be done. Whoever gets one works on it like on a message. ----

const stepsFor = () => ['Read the code around it', 'Build it', 'Try it out'].map((text) => ({ text, done: false }))
const isWorking = (id: number) => { const task = get().tasks.find((each) => each.id === id); return !!task?.owner && atWork.has(task.owner) && task.done > 0 }
function take(id: number, to: Id, by: Id = YOU) {
  const task = get().tasks.find((each) => each.id === id)
  if (!task || !agentOf(to)) return
  set(({ tasks, nodes, picked }) => ({ tasks: tasks.map((each) => (each.id === id ? { ...each, owner: to, end: undefined, done: Math.min(each.done, 0.9), trail: [...each.trail, { by, to, at: minute() }] } : each)), nodes: nodes.filter((node) => node.id !== `task-${id}`), picked: picked.filter((each) => each !== `task-${id}`) }))
  addTalk({ id: newId(), kind: 'hand', from: by, to, task: id, title: task.title, there: true })
  if (!agentOf(to)?.title) changeAgent(to, { title: task.title })
  board.ringAt(to, colorOf(to), 260)
  if (by === YOU) sfx.sent(); else sfx.team()
  void work(to, async () => {
    const mine = () => get().tasks.find((each) => each.id === id && each.owner === to && each.done < 1)
    const steps = task.steps?.length || 1
    for (let i = 1; i <= steps && mine(); i++) { await did(to, i === 1 ? 'Read the code around it' : i === steps ? 'Tried it out' : 'Changed src/app/layout.tsx', 1800); changeTask(id, { done: Math.min(0.98, i / steps), steps: mine()?.steps?.map((step, j) => (j < i ? { ...step, done: true } : step)) }) }
    if (!mine()) return
    finish(id)
    await say(to, YOU, `"${task.title}" is done.`)
  })
}
const give = async (to: Id, text: string, files: number[] = []) => {
  const id = newId()
  const title = trim(text)
  const task: Task = { id, title, owner: null, done: 0, steps: stepsFor(), trail: [], ...(title !== text && { note: text }) }
  set(({ tasks }) => ({ tasks: [...tasks, task] }))
  for (const file of files) void share(YOU, to, file)
  take(id, to)
}
function finish(id: number) {
  const task = get().tasks.find((each) => each.id === id)
  if (!task || task.done >= 1) return
  changeTask(id, { done: 1, end: minute(), steps: task.steps?.map((step) => ({ ...step, done: true })) })
  sfx.done()
}

export const sample: Story = {
  start, tell, give, stop, bring, reply, finish, isWorking, stepsFor, free,
  assign: take,
  pass: (id, to) => { const from = get().tasks.find((each) => each.id === id)?.owner; if (from !== to) take(id, to) },
  share: async (from, to, file, text) => { const sent = share(from, to, file, text); if (from === YOU && agentOf(to)) void work(to, async () => { await did(to, 'Looked at the file you sent'); await say(to, YOU, 'I have it. I keep it in mind for what I am doing here.') }); await sent },
  leftOf: () => null,
  drop: (id) => { queue.set(id, []); runs.set(id, (runs.get(id) ?? 0) + 1); if (answer?.from === id) answer.give('no') },
  dropAll: () => { answer = undefined; for (const { id } of get().agents) { queue.set(id, []); runs.set(id, (runs.get(id) ?? 0) + 1) } },
  resume: () => {},
}
