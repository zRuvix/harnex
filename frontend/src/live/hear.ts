/** What happens in Harnex, as it happens. Each piece of news changes the store and lights up the canvas. */
import { board } from '../canvas/board'
import { minute } from '../clock'
import { YOU, type Id } from '../crew'
import { PROJECTS } from '../data/projects'
import { NO_TABS, agentOf, forget, get, set, talkKept, together, type Fact, type Helper, type Line, type Mood, type State, type Tab, type Talk, type Todo } from '../store'
import { sfx } from '../sound'
import { heardTerms, type Term } from '../terms'
import { limitsSoon, sawHarness, type Seen } from '../data/harnesses'
import { callBack, type Alert } from './alerts'
import { ask, link, socket } from './link'
import { agentFrom, changeFrom, factFrom, fileFrom, helperFrom, lineFrom, logsFrom, looseNode, nodesFrom, projectFrom, talkFrom, taskFrom, type Overview, type RawAgent, type RawCanvas, type RawChange, type RawFile, type RawProject, type RawTask, type Snapshot } from './shape'
import { agentNews, at, canvasNews, leaving, pauseNews, settle, taskNews, trouble } from './sync'

type News =
  | { type: 'project'; data: RawProject } | { type: 'projectGone'; data: string }
  | { type: 'agent'; data: RawAgent } | { type: 'agentGone'; data: Id }
  | { type: 'mood'; data: { id: Id; mood: Mood } } | { type: 'log'; data: { id: Id; line: Line } } | { type: 'turn'; data: { id: Id; task: number | null } }
  | { type: 'task'; data: RawTask } | { type: 'taskGone'; data: number }
  | { type: 'talk'; data: Talk }
  | { type: 'file'; data: RawFile } | { type: 'fileGone'; data: number }
  | { type: 'canvas'; data: RawCanvas } | { type: 'fact'; data: Fact }
  | { type: 'words'; data: { id: Id; text: string; fresh: boolean } } | { type: 'helper'; data: Helper } | { type: 'plan'; data: { id: Id; steps: Todo[] } }
  | { type: 'changes' } | { type: 'usage'; data: { id: Id } } | { type: 'alert'; data: Alert } | { type: 'tabs'; data: Tab[] } | { type: 'terminals'; data: Term[] } | { type: 'seen'; data: { app: string; seen: Seen } } | { type: 'trouble'; data: string }
type Event = News & { seq: number; project: string }

const colorOf = (id: Id) => agentOf(id)?.color ?? '#ffffff'
/** How much of what somebody is saying is kept. The rest comes with the message. */
const WORDS = 4000
const short = (text: string, most: number) => (text.length > most ? `${text.slice(0, most - 1).trimEnd()}…` : text)
/** Whoever draws the usage draws it again. */
export const usageNews = new EventTarget()

/** News that arrives while a project is being opened waits until it is there. */
let early: Event[] | null = null
let seq = 0

/** Opens a project and fills the store with it. */
export async function load(id: string, more: Partial<State> = {}) {
  early = []
  try {
    const raw = await ask<Snapshot>('GET', `/projects/${id}`)
    const agents = raw.agents.map(agentFrom)
    const tasks = raw.tasks.map(taskFrom)
    const nodes = nodesFrom(raw.canvas, agents, tasks)
    const wires = raw.canvas.wires.filter(({ a, b }) => a !== YOU && b !== YOU)
    // Whoever was last talked to is open.
    const last = raw.talk.findLast(({ from, to }) => from === YOU || to === YOU)
    const first = agents.find(({ id }) => id === last?.from || id === last?.to)?.id ?? agents[0]?.id ?? ''
    forget()
    set({ project: id, agents, tasks, nodes, wires, paused: raw.project.paused, talk: raw.talk.map(talkFrom), files: raw.files.map((file) => fileFrom(id, file)), facts: raw.facts.map(factFrom), logs: logsFrom(raw.logs), plans: raw.plans ?? {}, words: raw.words ?? {}, helpers: (raw.helpers ?? []).map(helperFrom), mood: raw.moods, turns: raw.turns, says: {}, changes: get().project === id ? get().changes : [], tabs: NO_TABS, picked: [], wire: null, pair: null, change: null, task: null, file: null, place: null, watched: null, one: first, seen: Object.fromEntries(agents.map(({ id }) => [id, minute()])), ...more })
    settle()
    seq = raw.seq
    const missed = early
    early = null
    together(() => missed.filter((news) => news.seq >= seq).forEach(hear))
    void changes()
    void ask<Tab[]>('GET', `/projects/${id}/tabs`).then((tabs) => set({ tabs })).catch(trouble)
  } catch (why) { early = null; throw why }
}

let turn = 0
async function changes() {
  const mine = ++turn
  const { project } = get()
  try {
    const raw = await ask<RawChange[]>('GET', at('/changes'))
    if (mine === turn && project === get().project) set(({ changes }) => ({ changes: raw.map((each) => changeFrom(each, changes.find(({ id }) => id === String(each.id)))) }))
  } catch (why) { trouble(why) }
}

/** All projects in short, for the start page. */
export async function projects(raw?: Overview[]) {
  try {
    const all = raw ?? await ask<Overview[]>('GET', '/projects')
    PROJECTS.splice(0, Infinity, ...all.map(projectFrom).sort((a, b) => b.when - a.when))
    set(({ listed }) => ({ listed: listed + 1 }))
  } catch (why) { trouble(why) }
}
let later = 0
const projectsSoon = () => { later ||= window.setTimeout(() => { later = 0; void projects() }, 600) }

/** An agent is through and says so to the person. */
const answers = (talk: Talk) => talk.kind === 'say' && talk.to === YOU && talk.from !== YOU && !talk.typing

/** Words go over the wires, and stay above whoever said them for as long as it takes to read them. */
function goes(talk: Talk) {
  const { from, to } = talk
  if (talk.kind === 'note' || talk.kind === 'ask') { if (talk.kind === 'ask' && !talk.answer) sfx.ask(); return }
  const title = talk.kind === 'hand' ? talk.title : talk.kind === 'share' ? talk.name : undefined
  // What they do with each other lights up on the canvas.
  void board.send(from, to, colorOf(from), title && short(title, 40))
  const words = talk.kind === 'say' || talk.kind === 'share' ? talk.text : ''
  if (from === YOU || !words) return
  const text = short(words.replace(/\s+/g, ' '), 150)
  set(({ says }) => ({ says: { ...says, [from]: { id: talk.id, text } } }))
  setTimeout(() => { if (get().says[from]?.id === talk.id) set(({ says }) => ({ says: { ...says, [from]: undefined } })) }, 2500 + text.split(' ').length * 200)
}

function hear(event: Event) {
  const { project } = get()
  if (event.type === 'project') {
    const known = PROJECTS.find(({ id }) => id === event.data.id)
    if (!known) projectsSoon()
    if (event.data.id === project) pauseNews(event.data.paused)
    return
  }
  if (event.type === 'alert') { callBack(event.project, event.data); return }
  if (event.type === 'seen') { sawHarness(event.data.app, event.data.seen); return }
  if (event.type === 'terminals') { heardTerms(event.data); return }
  if (event.type === 'projectGone') {
    const place = PROJECTS.findIndex(({ id }) => id === event.data)
    if (place >= 0) PROJECTS.splice(place, 1)
    set(({ listed }) => (event.data === project ? { listed: listed + 1, project: '', page: 'home', agents: [], tasks: [], nodes: [], wires: [], talk: [], files: [], changes: [], tabs: [] } : { listed: listed + 1 }))
    return
  }
  if (event.project !== project) {
    if (event.type === 'talk' || event.type === 'changes' || event.type === 'task') projectsSoon()
    // Agents of other projects call as well.
    if (event.type === 'talk' && event.data.kind === 'ask' && !event.data.answer) sfx.ask()
    if (event.type === 'talk' && answers(event.data)) sfx.done()
    if (event.type === 'mood' && event.data.mood === 'lost') sfx.fail()
    return
  }
  switch (event.type) {
    case 'agent': {
      if (leaving.has(event.data.id)) return
      const news = agentFrom(event.data)
      set(({ agents, nodes }) => {
        const here = agents.find(({ id }) => id === news.id)
        const next = agentNews(here, news)
        return here ? { agents: agents.map((each) => (each === here ? next : each)) } : { agents: [...agents, next], nodes: nodes.some(({ id }) => id === news.id) ? nodes : [...nodes, { ...looseNode(0, nodes), id: news.id, kind: 'agent', w: 288, h: 204 }] }
      })
      break
    }
    case 'agentGone': set(({ agents, nodes, wires }) => ({ agents: agents.filter(({ id }) => id !== event.data), nodes: nodes.filter(({ id }) => id !== event.data), wires: wires.filter(({ a, b }) => a !== event.data && b !== event.data) })); break
    case 'mood': {
      const { id, mood } = event.data
      if (mood === 'lost' && get().mood[id] !== 'lost') sfx.fail()
      set((state) => ({ mood: { ...state.mood, [id]: mood } }))
      break
    }
    case 'turn': set(({ turns }) => { const { [event.data.id]: _, ...rest } = turns; return { turns: event.data.task === null ? rest : { ...rest, [event.data.id]: event.data.task } } }); break
    case 'log': set(({ logs }) => ({ logs: { ...logs, [event.data.id]: [...(logs[event.data.id] ?? []), lineFrom(event.data.line)].slice(-200) } })); break
    case 'task': {
      if (leaving.has(event.data.id)) return
      const news = taskFrom(event.data)
      const old = get().tasks.find(({ id }) => id === news.id)
      const loose = news.owner === null && news.done < 1
      set(({ tasks, nodes, picked }) => {
        const next = taskNews(old, news)
        const node = `task-${news.id}`
        const there = nodes.some(({ id }) => id === node)
        return { tasks: old ? tasks.map((each) => (each.id === news.id ? next : each)) : [...tasks, next], ...(loose && !there ? { nodes: [...nodes, looseNode(news.id, nodes)] } : !loose && there ? { nodes: nodes.filter(({ id }) => id !== node), picked: picked.filter((id) => id !== node) } : {}) }
      })
      if (old && old.done < 1 && news.done >= 1) { sfx.done(); if (news.owner) board.ringAt(news.owner, colorOf(news.owner), 320) }
      break
    }
    case 'taskGone': set(({ tasks, nodes, task }) => ({ tasks: tasks.filter(({ id }) => id !== event.data), nodes: nodes.filter(({ id }) => id !== `task-${event.data}`), task: task === event.data ? null : task })); break
    case 'talk': {
      const talk = talkFrom(event.data)
      const old = get().talk.find(({ id }) => id === talk.id)
      set(({ talk: all, agents }) => ({ talk: old ? all.map((each) => (each.id === talk.id ? talk : each)) : [...all, talk].slice(-talkKept(agents.length)) }))
      if (answers(talk) && (!old || !answers(old))) sfx.done()
      if (!old) goes(talk)
      else if (talk.kind === 'ask' && talk.answer && old.kind === 'ask' && !old.answer) void board.send(YOU, talk.from, '#ffffff')
      break
    }
    case 'file': { const file = fileFrom(project, event.data); set(({ files }) => ({ files: files.some(({ id }) => id === file.id) ? files.map((each) => (each.id === file.id ? { ...file, words: each.words } : each)) : [...files, file] })); break }
    case 'words': {
      const { id, text, fresh } = event.data
      set(({ words }) => {
        if (fresh && !text) { const { [id]: _, ...rest } = words; return { words: rest } }
        return { words: { ...words, [id]: `${fresh ? '' : words[id] ?? ''}${text}`.slice(-WORDS) } }
      })
      break
    }
    case 'helper': {
      const news = helperFrom(event.data)
      const same = (helper: Helper) => helper.id === news.id && helper.agent === news.agent
      const old = get().helpers.find(same)
      set(({ helpers }) => ({ helpers: old ? helpers.map((each) => (each === old ? news : each)) : [...helpers.slice(-120), news] }))
      if (!old || (old.state === 'going' && news.state !== 'going')) board.ringAt(news.agent, colorOf(news.agent), 180)
      break
    }
    case 'plan': set(({ plans }) => ({ plans: { ...plans, [event.data.id]: event.data.steps } })); break
    case 'fileGone': set(({ files, file }) => ({ files: files.filter(({ id }) => id !== event.data), file: file === event.data ? null : file })); break
    case 'canvas': canvasNews(event.data); break
    case 'fact': { const fact = factFrom(event.data); set(({ facts }) => { const rest = facts.filter(({ key }) => key !== fact.key); return { facts: fact.text.trim() ? [...rest, fact] : rest } }); break }
    case 'changes': void changes(); break
    case 'usage': usageNews.dispatchEvent(new CustomEvent('news')); limitsSoon(agentOf(event.data.id)?.app); break
    case 'tabs': set({ tabs: event.data }); break
    case 'trouble': set({ trouble: event.data }); break
  }
}

/** Listens for as long as the app is open. When Harnex was gone, everything is asked for once more. */
export function listen() {
  let again = false
  const open = () => {
    const line = socket('/events')
    line.onopen = () => {
      if (again) { set({ away: false }); void projects(); refresh() }
      again = true
    }
    line.onmessage = ({ data }) => {
      // Everything that happened within one frame comes in one piece, and is drawn once.
      const news = JSON.parse(data as string) as (Event | { type: 'again' })[]
      together(() => {
        for (const event of news) {
          if (event.type === 'again') { refresh(); void projects() }
          else if (early) early.push(event)
          else if (event.seq >= seq) hear(event)
        }
      })
    }
    line.onclose = () => { set({ away: true }); setTimeout(open, 1000) }
  }
  open()
}
function refresh() {
  const { project, page, one, picked, task, file, seen } = get()
  if (project) load(project, { page, one, picked, task, file, seen }).catch(trouble)
}
export const browserHere = () => !link.on || !!link.hello?.browser
