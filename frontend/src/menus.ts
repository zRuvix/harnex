/** What each menu holds, by what was pressed. */
import { addAgent, addNote, putFile, connect, newTask, copy, cut, everything, fold, hold, line, listen, lock, pick, remove, removeTask, tidy, wired } from './actions'
import { ACCESS, FOUND, RIGHTS, accessOf, type Id } from './crew'
import { fit, zoomTo } from './canvas/camera'
import type { Item } from './parts/Menu'
import { agentOf, canRedo, canUndo, changeAgent, get, mark, nameOf, nodeOf, redo, set, undo, type State } from './store'
import { assign, bring, finish, pass, share, tell } from './story'
import { chat, go } from './desk'
import { kindOf } from './parts/Picture'
import { link } from './live/link'
import { startFresh, workHere } from './live/sync'
import { close, step, take } from './tabs'
import { openTerm } from './terms'

const mac = /Mac|iPhone|iPad/.test(navigator.platform)
/** What the system calls the place for all files. */
export const FILES_IN = mac ? 'Finder' : /Win/.test(navigator.platform) ? 'Explorer' : 'your files'
export const mod = (key: string) => (mac ? `⌘${key}` : `Ctrl ${key}`)

type At = { x: number; y: number }

export const agentItems = (at?: At, wiredTo?: Id): Item[] => [
  ...FOUND.filter(({ missing }) => !missing).map((found): Item => ({ label: found.app, icon: found.icon, run: () => void addAgent(found, at, wiredTo) })),
  '-', { label: 'More agents', icon: 'plus', detail: `${FOUND.filter(({ missing, off }) => missing && !off).length} you can install`, run: () => void go('settings', { part: 'programs', program: null }) },
]

/** Opens this one's chat and puts the cursor into it. */
export function write(to: Id) {
  if (!to) return
  if (get().page === 'canvas') set({ panel: true, one: to })
  else chat(to)
  setTimeout(() => dispatchEvent(new CustomEvent('compose')), 30)
}

/** What one can get from another, and what it can give. */
export function shareItems(id: Id): Item[] {
  const all = others(id)
  const { files, changes } = get()
  const changed = (by: Id) => changes.filter((change) => change.by === by && change.state === 'open').flatMap((change) => change.files).length
  const mine = changed(id)
  const row = (from: Id, to: Id, who: Id): Item => { const agent = agentOf(who)!; const count = changed(from); return { label: agent.name, icon: agent.icon, detail: count ? `${count} changed ${count === 1 ? 'file' : 'files'}` : 'Nothing changed yet', disabled: !count, run: () => void bring(from, to) } }
  return [
    { label: 'Get the changes of', icon: 'download', disabled: !all.length, sub: all.map((other) => row(other.id, id, other.id)) },
    { label: 'Give its changes to', icon: 'swap', disabled: !all.length || !mine, sub: all.map((other): Item => ({ label: other.name, icon: other.icon, run: () => void bring(id, other.id) })) },
    { label: 'Give it a file', icon: 'file', disabled: !files.length, sub: files.slice(-12).reverse().map((file): Item => ({ label: file.name, icon: kindOf(file.mime), detail: file.to.includes(id) || file.by === id ? 'It has this one' : `From ${nameOf(file.by)}`, run: () => void share('you', id, file.id) })) },
  ]
}

const toggle = (label: string, key: 'snap' | 'dots' | 'map' | 'wheelZoom' | 'askRun', keys?: string): Item => ({ label, keys, checked: get()[key], run: () => set((state) => ({ [key]: !state[key] }) as Partial<State>) })

export const viewItems = (): Item[] => [
  toggle('Snap to the dots', 'snap', 'G'),
  toggle('Show the dots', 'dots'),
  toggle('Show the map', 'map', 'M'),
  { label: 'Wires', icon: 'route', sub: ([['step', 'Right angles'], ['straight', 'Straight'], ['curve', 'Curved']] as const).map(([style, label]) => ({ label, checked: get().wireStyle === style, run: () => set({ wireStyle: style }) })) },
  '-',
  toggle('Wheel zooms without Ctrl', 'wheelZoom'),
  // Real agents ask by the rights each one has.
  ...(link.on ? [] : [toggle('Ask me before commands run', 'askRun')]),
  { label: 'Sounds', checked: get().sounds.on, run: () => set(({ sounds }) => ({ sounds: { ...sounds, on: !sounds.on } })) },
]

export function canvasItems(at: At): Item[] {
  return [
    { label: 'Connect an agent', icon: 'plug', sub: agentItems(at) },
    { label: 'Put a file here', icon: 'file', disabled: !get().files.length, sub: get().files.slice(-14).reverse().map((file): Item => ({ label: file.name, icon: kindOf(file.mime), checked: !!nodeOf(`file-${file.id}`), run: () => putFile(file.id, at) })) },
    { label: 'New task', icon: 'tasks', keys: 'T', run: () => void newTask(at) },
    { label: 'New note', icon: 'note', keys: 'N', run: () => addNote(at) },
    '-',
    { label: 'Undo', icon: 'undo', keys: mod('Z'), disabled: !canUndo(), run: undo },
    { label: 'Redo', icon: 'redo', keys: mod('⇧Z'), disabled: !canRedo(), run: redo },
    { label: 'Select everything', keys: mod('A'), run: everything },
    '-',
    { label: 'Tidy up', icon: 'sort', keys: '⇧A', run: tidy },
    { label: 'Show everything', icon: 'fit', keys: '1', run: () => fit() },
    { label: 'Actual size', keys: '0', run: () => zoomTo(1) },
    { label: 'View', icon: 'gear', sub: viewItems() },
  ]
}

const others = (id: Id) => get().agents.filter((agent) => agent.id !== id)

function nodeCommon(ids: Id[]): Item[] {
  const nodes = ids.map(nodeOf)
  const locked = nodes.every((node) => node?.locked)
  const agents = nodes.filter((node) => node?.kind === 'agent')
  const folded = agents.length > 0 && agents.every((node) => node?.folded)
  return [
    ...(agents.length ? [{ label: folded ? 'Unfold' : 'Fold', icon: 'shrink' as const, keys: 'F', run: () => fold(agents.map((node) => node!.id), !folded) }] : []),
    { label: 'Lock in place', icon: 'lock', keys: 'L', checked: locked, run: () => lock(ids, !locked) },
    { label: ids.length > 1 ? 'Zoom to them' : 'Zoom to it', icon: 'fit', keys: '2', run: () => fit(ids.map((id) => nodeOf(id)!).filter(Boolean), 1.4) },
  ]
}

export function nodeItems(id: Id): { title: string; items: Item[] } {
  const { picked } = get()
  if (picked.length > 1 && picked.includes(id)) return manyItems(picked)
  const agent = agentOf(id)
  if (agent) {
    const held = agent.held
    return { title: agent.name, items: [
      { label: 'Write to it', icon: 'chat', keys: 'Enter', run: () => write(id) },
      { label: 'Open its chat', icon: 'full', run: () => { set({ one: id }); void go('chat') } },
      '-',
      ...shareItems(id),
      ...(link.on ? [{ label: agent.here ? 'Terminal in the folder' : 'Terminal in its copy', icon: 'terminal' as const, run: () => void openTerm({ agent: id }) }] : []),
      { label: 'Connect to', icon: 'link', disabled: !others(id).length, sub: others(id).map((other): Item => ({ label: other.name, icon: other.icon, checked: !!wired(id, other.id), run: () => { const wire = wired(id, other.id); if (wire) cut(wire.id); else connect(id, other.id) } })) },
      '-',
      { label: 'Access', icon: accessOf(agent.may).icon, sub: [...ACCESS.map((access): Item => ({ label: access.name, detail: access.about, icon: access.icon, checked: accessOf(agent.may) === access, run: () => { const now = agentOf(id); if (now) changeAgent(id, { may: { ...now.may, ...access.may } }) } })), '-', ...RIGHTS.filter(({ right }) => right !== 'write' && right !== 'run').map(({ right, icon, text }): Item => ({ label: text, icon, checked: agent.may[right], run: () => { const now = agentOf(id); if (now) changeAgent(id, { may: { ...now.may, [right]: !now.may[right] } }) } }))] },
      ...(link.on && !agent.race ? [{ label: 'Right in your folder', icon: 'folder' as const, checked: !!agent.here, run: () => workHere(id, !agent.here) }] : []),
      { label: held ? 'Let it go on' : 'Pause it', icon: held ? 'play' : 'pause', keys: 'P', run: () => hold([id], !held) },
      ...(link.on ? [{ label: 'Start fresh', icon: 'reload' as const, run: () => startFresh(id) }] : []),
      '-',
      { label: 'Rename', icon: 'pen', keys: 'F2', run: () => { mark(); set({ naming: id }) } },
      { label: 'Duplicate', icon: 'copy', keys: mod('D'), run: () => copy([id]) },
      ...(get().page === 'canvas' ? nodeCommon([id]) : []),
      '-',
      { label: 'Remove', icon: 'trash', danger: true, keys: get().page === 'canvas' ? 'Del' : undefined, disabled: !!nodeOf(id)?.locked, run: () => void remove([id]) },
    ] }
  }
  const file = get().files.find((each) => `file-${each.id}` === id)
  if (file) return { title: file.name, items: [
    { label: 'Give it to', icon: 'swap', disabled: !get().agents.length, sub: get().agents.map((other): Item => ({ label: other.name, icon: other.icon, checked: file.by === other.id || file.to.includes(other.id), run: () => void share('you', other.id, file.id) })) },
    { label: 'Open it', icon: kindOf(file.mime), run: () => void go('shared', { file: file.id }) },
    ...nodeCommon([id]), '-',
    { label: 'Take off the canvas', icon: 'trash', danger: true, keys: 'Del', run: () => void remove([id]) },
  ] }
  const tab = get().tabs.find(({ owner }) => `page-${owner}` === id)
  if (tab) return { title: tab.title || 'A page', items: [
    { label: tab.taken ? 'Hand it back' : 'Take control', icon: 'pointer', run: () => take(tab.id, !tab.taken) },
    { label: 'Load it again', icon: 'reload', run: () => step(tab.id, 'reload') },
    { label: 'Open it large', icon: 'full', run: () => void go('browser', { watched: tab.id }) },
    ...nodeCommon([id]), '-',
    { label: 'Close the page', icon: 'trash', danger: true, keys: 'Del', disabled: !!nodeOf(id)?.locked, run: () => close(tab.id) },
  ] }
  const task = get().tasks.find((each) => `task-${each.id}` === id)
  if (task) return { title: task.title, items: [...taskItems(task.id).items.slice(0, -2), { label: 'Duplicate', icon: 'copy', keys: mod('D'), run: () => copy([id]) }, ...nodeCommon([id]), ...taskItems(task.id).items.slice(-2)] }
  const words = nodeOf(id)?.text?.trim()
  return { title: 'Note', items: [{ label: 'Tell it to', icon: 'chat', disabled: !words || !get().agents.length, sub: get().agents.map((other): Item => ({ label: other.name, icon: other.icon, run: () => void tell(other.id, words!) })) }, { label: 'Duplicate', icon: 'copy', keys: mod('D'), run: () => copy([id]) }, ...nodeCommon([id]), '-', { label: 'Delete', icon: 'trash', danger: true, keys: 'Del', disabled: !!nodeOf(id)?.locked, run: () => void remove([id]) }] }
}

function manyItems(ids: Id[]): { title: string; items: Item[] } {
  const agents = ids.filter(agentOf)
  const held = agents.length > 0 && agents.every((id) => agentOf(id)?.held)
  return { title: `${ids.length} selected`, items: [
    { label: 'Line up on the left', icon: 'align', run: () => line('left') },
    { label: 'Line up on top', icon: 'alignTop', run: () => line('top') },
    { label: 'Same gap across', run: () => line('across') },
    { label: 'Same gap down', run: () => line('down') },
    '-',
    ...(agents.length ? [{ label: held ? 'Let them go on' : 'Pause them', icon: held ? 'play' as const : 'pause' as const, keys: 'P', run: () => hold(agents, !held) }] : []),
    { label: 'Duplicate', icon: 'copy', keys: mod('D'), run: () => copy(ids) },
    ...nodeCommon(ids),
    '-',
    { label: 'Remove', icon: 'trash', danger: true, keys: 'Del', run: () => void remove(ids) },
  ] }
}

export function taskItems(id: number): { title: string; items: Item[] } {
  const task = get().tasks.find((each) => each.id === id)
  if (!task) return { title: 'Task', items: [] }
  const done = task.done >= 1
  return { title: task.title, items: [
    { label: task.owner ? 'Hand to' : 'Give to', icon: 'swap', disabled: done, sub: others(task.owner ?? '').map((other) => ({ label: other.name, icon: other.icon, run: () => (task.owner ? pass(id, other.id) : assign(id, other.id)) })) },
    { label: 'Mark as done', icon: 'check', disabled: done || !task.owner, run: () => finish(id) },
    { label: 'Open it', icon: 'route', run: () => void go('tasks', { task: id }) },
    '-',
    { label: 'Delete', icon: 'trash', danger: true, run: () => removeTask(id) },
  ] }
}

export function wireItems(id: string): { title: string; items: Item[] } {
  const wire = get().wires.find((each) => each.id === id)
  if (!wire) return { title: 'Wire', items: [] }
  return { title: `${nameOf(wire.a)} and ${nameOf(wire.b)}`, items: [
    { label: 'Listen to these two', icon: 'chat', run: () => listen(id) },
    { label: 'Select both ends', run: () => pick([wire.a, wire.b]) },
    { label: 'All wires', icon: 'route', sub: (viewItems()[3] as Exclude<Item, '-'>).sub },
    '-',
    { label: 'Cut the wire', icon: 'trash', danger: true, keys: 'Del', run: () => cut(id) },
  ] }
}
