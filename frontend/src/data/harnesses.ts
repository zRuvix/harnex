/** The programs behind the agents: how each is set, what it can do, and the one provider they can share. */
import { foundOf } from '../crew'
import { ask, link } from '../live/link'
import { found } from '../live/begin'
import { trouble } from '../live/sync'
import { get, set } from '../store'

export type Format = 'anthropic' | 'chat' | 'responses' | 'google'
export interface Choice { value: string; name: string; about?: string }
/** Something the program lets people choose, as it last told: `kind` is model, effort, mode or other. */
export interface Opt { id: string; name: string; kind: string; value: string; choices: Choice[] }
export interface Knob { id: string; name: string; about: string; kind: { as: 'switch' } | { as: 'text' } | { as: 'pick'; of: [string, string][] } }
/** A secret is only known to be there. */
export interface Variable { name: string; value?: string; hidden?: boolean }
export interface Setup { program: string; args: string; env: Variable[]; knobs: Record<string, string>; options: Record<string, string>; helpers: boolean; shared: boolean }
export interface Seen { state: 'ready' | 'signIn' | 'broken'; why?: string; options: Opt[]; at: number }
/** What the program says of itself. `account` is null when it cannot be asked. */
export interface Told { version: string; latest: string; account: { signedIn: boolean; who: string; plan: string } | null; at: number }
/** One account of a program. The first has the id of the program, `of`. */
export interface Harness { id: string; of: string; account: string; accounts: boolean; updates: boolean; told: Told | null; program: string | null; install: string; signIn: string; docs: string; key: string | null; takes: Format[]; shares: boolean; given: boolean; knobs: Knob[]; setup: Setup; seen: Seen | null }
export interface Door { format: Format; url: string }
export interface Preset { id: string; name: string; keys: string; doors: [Format, string][]; example: string }
export interface Provider { id: string; name: string; doors: Door[]; model: string; hasKey: boolean }
interface All { harnesses: Harness[]; presets: Preset[]; provider: Provider | null; mainApp: string | null; atOnce: number }

export const harnessOf = (app: string | undefined) => get().harnesses.find(({ id }) => id === app)
export const stateOf = (harness: Harness) => {
  if (!harness.program) return { word: 'Not installed', kind: 'gone' as const }
  const { seen, told, setup } = harness
  if (seen?.state === 'broken') return { word: 'Does not start', kind: 'broken' as const }
  if (harness.shares && setup.shared) return { word: `On ${get().provider?.name ?? 'the shared provider'}`, kind: 'ready' as const }
  if (told?.account?.signedIn) return { word: 'Connected', kind: 'ready' as const }
  // It knows nothing of a key that only Harnex gives it, so then it counts what came of the last start.
  const key = setup.env.some(({ name }) => name === harness.key)
  if (told?.account && !key) return { word: 'Not signed in', kind: 'wait' as const }
  if (!seen) return { word: 'Not checked yet', kind: 'new' as const }
  return seen.state === 'ready' ? { word: 'Connected', kind: 'ready' as const } : { word: 'Not signed in', kind: 'wait' as const }
}

/** Whether there is a newer one than the one that is here. */
export function newer({ told }: Harness) {
  if (!told?.version || !told.latest) return false
  const [here, there] = [told.version, told.latest].map((version) => version.split(/[-+]/)[0].split('.').map(Number))
  for (let i = 0; i < Math.max(here.length, there.length); i++) if ((here[i] ?? 0) !== (there[i] ?? 0)) return (there[i] ?? 0) > (here[i] ?? 0)
  return false
}

const put = (all: All) => set({ harnesses: all.harnesses, presets: all.presets, provider: all.provider, mainApp: all.mainApp ?? '', atOnce: all.atOnce })
const swap = (harness: Harness) => set(({ harnesses }) => ({ harnesses: harnesses.map((each) => (each.id === harness.id ? harness : each)) }))

export async function loadHarnesses() {
  if (link.on) { try { put(await ask<All>('GET', '/harnesses')) } catch (why) { trouble(why) } return }
  const { HARNESSES } = await import('../sample/harnesses')
  put({ ...HARNESSES, harnesses: HARNESSES.harnesses.map((each) => ({ ...each, of: each.id, account: '', accounts: false, updates: false, told: null })) })
}

export async function saveSetup(app: string, edit: Partial<Setup>) {
  const old = harnessOf(app)
  if (!old) return
  // A key is sent once and never comes back.
  const shown = { ...edit, ...(edit.env && { env: edit.env.map(({ name, value }) => (/KEY|TOKEN|SECRET|PASSWORD|AUTH/i.test(name) ? { name, hidden: true } : { name, value })) }) }
  swap({ ...old, setup: { ...old.setup, ...shown } })
  if (!link.on) return
  try { swap(await ask<Harness>('PUT', `/harnesses/${app}`, edit)); if ('program' in edit) void again() } catch (why) { swap(old); trouble(why) }
}

/** Looks what is on this computer once more. */
export async function again() {
  if (!link.on) return
  try { link.hello = await ask('GET', '/hello'); found(); set(({ listed }) => ({ listed: listed + 1 })) } catch (why) { trouble(why) }
}

export async function check(app: string) {
  if (link.on) { try { const seen = await ask<Seen>('POST', `/harnesses/${app}/check`, {}); const old = harnessOf(app); if (old) swap({ ...old, seen }) } catch (why) { trouble(why) } return }
  await new Promise((resolve) => setTimeout(resolve, 700))
  const old = harnessOf(app)
  if (old?.seen) swap({ ...old, seen: { ...old.seen, state: 'ready' } })
}

/** Asks a program for its version and account. Quick, and nothing is started for real. */
export async function look(app: string, quiet = false) {
  if (!link.on) return
  try { swap(await ask<Harness>('POST', `/harnesses/${app}/look`)) } catch (why) { if (!quiet) trouble(why) }
}

let looking = false
/** Looks at everything on this computer, a few at a time. Those that cannot say who is signed in are started once. */
export async function lookAround() {
  if (!link.on || looking) return
  looking = true
  const old = get().harnesses.filter(({ program, told, seen }) => program && (Date.now() - (told?.at ?? 0) > 60_000 || (!told?.account && !seen))).map(({ id }) => id)
  const work = async () => {
    for (let id = old.shift(); id; id = old.shift()) {
      await look(id, true)
      const now = harnessOf(id)
      if (now && !now.told?.account && !now.seen) await check(id)
    }
  }
  await Promise.all([work(), work(), work()])
  looking = false
}

export async function update(app: string) {
  if (!link.on) return
  try { await ask('POST', `/harnesses/${app}/update`) } catch (why) { trouble(why) }
  await loadHarnesses()
}

/** Adds an account to a program. Gives back its id. */
export async function addAccount(app: string, name: string) {
  try {
    const made = await ask<Harness>('POST', `/harnesses/${app}/account`, { name })
    await loadHarnesses()
    await again()
    return made.id
  } catch (why) { trouble(why) }
}
export async function nameAccount(app: string, name: string) {
  try { swap(await ask<Harness>('PUT', `/harnesses/${app}/account`, { name })); await again() } catch (why) { trouble(why) }
}
export async function dropAccount(app: string) {
  try { await ask('DELETE', `/harnesses/${app}`); await loadHarnesses(); await again(); return true } catch (why) { trouble(why); return false }
}

/** Opens a terminal with the command in it. The person goes on in there. */
export async function terminal(app: string, install: boolean) {
  if (!link.on) { set({ trouble: 'This is a sample, so no terminal opens here. Copy the line and run it on your computer.' }); return }
  try { await ask('POST', `/harnesses/${app}/terminal`, { install }) } catch (why) { trouble(why) }
}

export async function saveProvider(next: { id: string; name?: string; doors?: Door[]; model: string; key?: string } | null) {
  if (link.on) {
    try { await ask('PUT', '/provider', next); await loadHarnesses() } catch (why) { trouble(why) }
    return
  }
  const preset = get().presets.find(({ id }) => id === next?.id)
  const doors = preset ? preset.doors.map(([format, url]) => ({ format, url })) : next?.doors ?? []
  set(({ harnesses, provider }) => ({ provider: next && { id: next.id, name: preset?.name ?? next.name ?? 'My own', doors, model: next.model, hasKey: !!next.key || (provider?.id === next.id && provider.hasKey) }, harnesses: harnesses.map((each) => ({ ...each, shares: !!next && each.takes.some((format) => doors.some((door) => door.format === format)) })) }))
}

export const iconOf = (app: string) => foundOf(app)?.icon ?? 'cpu'
export const nameFor = (app: string) => foundOf(app)?.app ?? app
export const PROVIDER_ICON = { openrouter: 'openrouter', anthropic: 'anthropic', openai: 'openaiCompany', gemini: 'google', xai: 'xai', ollama: 'ollama' } as const
