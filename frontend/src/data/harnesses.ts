/** The programs behind the agents: how each is set, what it can do, and the one provider they can share. */
import { termFor } from '../terms'
import { foundOf } from '../crew'
import { ask, link } from '../live/link'
import { found } from '../live/begin'
import { trouble } from '../live/sync'
import { get, set } from '../store'

export type Format = 'anthropic' | 'chat' | 'responses' | 'google'
export interface Choice { value: string; name: string; about?: string }
/** Something the program lets people choose, as it last told: `kind` is model, effort, mode or other. */
export interface Opt { id: string; name: string; kind: string; value: string; choices: Choice[] }
export interface Knob { id: string; name: string; about: string; kind: { as: 'switch' } | { as: 'text' } | { as: 'model' } | { as: 'pick'; of: [string, string][] } }
/** A secret is only known to be there. */
export interface Variable { name: string; value?: string; hidden?: boolean }
export interface Setup { program: string; args: string; env: Variable[]; knobs: Record<string, string>; options: Record<string, string>; helpers: boolean; shared: boolean; /** Nothing starts it. */ off?: boolean }
export interface Seen { state: 'ready' | 'signIn' | 'broken'; why?: string; options: Opt[]; /** How hard each model can think, for those that were used. */ efforts?: Record<string, Opt>; at: number }
/** What the program says of itself. `account` is null when it cannot be asked. */
export interface Told { version: string; latest: string; account: { signedIn: boolean; who: string; plan: string } | null; at: number }
/** One of the windows a plan is measured in. `when` is in the words of the program, when it gives no time. */
export interface Limit { name: string; used: number; resets: number | null; when: string }
export interface Plan { at: number; limits: Limit[] }
/** One account of a program. The first has the id of the program, `of`. */
export interface Harness { id: string; of: string; account: string; accounts: boolean; updates: boolean; told: Told | null; plan?: Plan | null; program: string | null; install: string; signIn: string; docs: string; key: string | null; takes: Format[]; shares: boolean; given: boolean; knobs: Knob[]; setup: Setup; seen: Seen | null }
export interface Door { format: Format; url: string }
export interface Preset { id: string; name: string; keys: string; doors: [Format, string][]; example: string }
export interface Provider { id: string; name: string; doors: Door[]; model: string; hasKey: boolean }
/** One model at an endpoint. `context` is how many tokens fit in, zero when nobody knows. */
export interface Model { id: string; name: string; context: number; output: number }
/** An address HarneX Agent talks to directly. */
export interface Endpoint { id: string; name: string; format: Format; url: string; models: Model[]; hasKey: boolean }
interface All { harnesses: Harness[]; presets: Preset[]; provider: Provider | null; endpoints?: Endpoint[]; mainApp: string | null; atOnce: number }

export const harnessOf = (app: string | undefined) => get().harnesses.find(({ id }) => id === app)
/** The agent that is a part of Harnex. It needs a model and nothing else. */
export const OWN = 'hx'
export const needsModel = ({ of, shares, setup }: Harness) => of === OWN && !get().endpoints.length && !(shares && setup.shared && get().provider?.model)

export const stateOf = (harness: Harness) => {
  if (!harness.program) return { word: 'Not installed', kind: 'gone' as const }
  const { seen, told, setup } = harness
  if (setup.off) return { word: 'Turned off', kind: 'off' as const }
  if (needsModel(harness)) return { word: 'Needs an endpoint', kind: 'wait' as const }
  if (seen?.state === 'broken') return { word: 'Does not start', kind: 'broken' as const }
  if (harness.of === OWN) { const { endpoints } = get(); return { word: endpoints.length ? `${endpoints.length} endpoint${endpoints.length > 1 ? 's' : ''}` : `On ${get().provider?.name}`, kind: 'ready' as const } }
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

/** Claude gives the time in words: `Dec 29, 4:30pm`. It is the next such time after it was asked. */
function momentOf(when: string, asked: number) {
  const said = /^(?:([A-Z][a-z]{2}) (\d{1,2})(?:,| at)? )?(\d{1,2})(?::(\d{2}))?(am|pm)$/.exec(when.trim())
  if (!said) return null
  const [, month, day, hour, minute, half] = said
  const time = new Date(asked)
  time.setHours((Number(hour) % 12) + (half === 'pm' ? 12 : 0), Number(minute ?? 0), 0, 0)
  if (month) {
    time.setMonth('JanFebMarAprMayJunJulAugSepOctNovDec'.indexOf(month) / 3, Number(day))
    if (time.getTime() < asked - 86_400_000) time.setFullYear(time.getFullYear() + 1)
  } else if (time.getTime() < asked) time.setDate(time.getDate() + 1)
  return time.getTime()
}
const timed = (harness: Harness): Harness => (harness.plan ? { ...harness, plan: { ...harness.plan, limits: harness.plan.limits.map((limit) => ({ ...limit, resets: limit.resets ?? momentOf(limit.when, harness.plan!.at) })) } } : harness)

/** When each one was last set here. An answer that was asked for before that does not know of it. */
const saved = new Map<string, number>()
const newest = (harness: Harness, asked: number): Harness => timed(asked !== Infinity && (saved.get(harness.id) ?? 0) >= asked ? { ...harness, setup: harnessOf(harness.id)?.setup ?? harness.setup } : harness)

const put = (all: All, asked = Infinity) => set({ harnesses: all.harnesses.map((each) => newest(each, asked)), presets: all.presets, provider: all.provider, endpoints: all.endpoints ?? [], mainApp: all.mainApp ?? '', atOnce: all.atOnce })
const swap = (harness: Harness, asked = Infinity) => set(({ harnesses }) => ({ harnesses: harnesses.map((each) => (each.id === harness.id ? newest(harness, asked) : each)) }))

/** Harnex found out more about a program while it ran. */
export const sawHarness = (app: string, seen: Seen) => { const old = harnessOf(app); if (old) swap({ ...old, seen }) }
/** Model and effort, set the way a chat has them: its own choice, or that of the program. */
export function chosenIn(harness: Harness | undefined, options: Record<string, string> = {}): Opt[] {
  if (!harness?.seen) return []
  const { seen, setup } = harness
  const value = (option: Opt) => options[option.id] ?? setup.options[option.id] ?? option.value
  const model = seen.options.find(({ kind }) => kind === 'model')
  // Each model has its own efforts.
  return seen.options.filter(({ kind }) => kind === 'model' || kind === 'effort').map((option) => ({ ...(option.kind === 'effort' && model && seen.efforts?.[value(model)] || option), value: value(option) })).filter(({ choices }) => choices.length > 0)
}

export async function loadHarnesses() {
  if (link.on) { const asked = performance.now(); try { put(await ask<All>('GET', '/harnesses'), asked) } catch (why) { trouble(why) } return }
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
  // Whatever is asked for until this is through may still have the old one in it.
  saved.set(app, Infinity)
  try { swap(await ask<Harness>('PUT', `/harnesses/${app}`, edit)); saved.set(app, performance.now()); if ('program' in edit) void again() } catch (why) { swap(old); saved.set(app, performance.now()); trouble(why) }
}

/** Turns one on or off. Its chats stay, and wait. */
export async function turn(app: string, on: boolean) {
  await saveSetup(app, { off: !on })
  const now = harnessOf(app)
  const listed = foundOf(app)
  if (!now || !listed) return
  listed.off = !!now.setup.off
  listed.missing = !now.program || listed.off || needsModel(now)
  set(({ listed }) => ({ listed: listed + 1 }))
  if (!listed.off) await meet(app)
}

/** Looks what is on this computer once more, and gets to know what is new. A quiet look says nothing when it fails. */
export async function again(quiet = false) {
  if (!link.on) return
  const old = new Set(get().harnesses.filter(({ program }) => program).map(({ id }) => id))
  const asked = performance.now()
  try {
    const all = await ask<All>('GET', '/harnesses')
    put(all, asked)
    const fresh = all.harnesses.filter(({ id, program }) => program && !old.has(id))
    if (quiet && !fresh.length) return
    link.hello = await ask('GET', '/hello')
    found()
    set(({ listed }) => ({ listed: listed + 1 }))
    for (const { id } of fresh) await meet(id)
  } catch (why) { if (!quiet) trouble(why) }
}
/** One that cannot say who is signed in is started once. */
async function meet(id: string) {
  await look(id, true)
  const now = harnessOf(id)
  if (now && !now.setup.off && !now.told?.account && !now.seen) await check(id)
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
  const asked = performance.now()
  try { swap(await ask<Harness>('POST', `/harnesses/${app}/look`), asked) } catch (why) { if (!quiet) trouble(why) }
}

/** Those that can say how much of a plan is used. */
const PLANS = ['claude', 'codex', 'grok', 'antigravity']
const canSay = ({ of, program, setup, shares }: Harness) => PLANS.includes(of) && !!program && !setup.off && !(shares && setup.shared)
export const withPlan = () => get().harnesses.filter((each) => canSay(each) && each.told?.account?.signedIn !== false)
/** From here on somebody should know. */
export const NEARLY = 80
export const FULL = 100
/** One that has started again since it was looked at is empty. */
export const usedOf = ({ used, resets }: Limit) => (resets && resets < Date.now() ? 0 : used)

/** All that can say it, the one with the least left first, each with its fullest window. */
export const planRows = (harnesses: Harness[]) => harnesses.filter((each) => canSay(each) && (each.told || each.plan)).map((harness) => ({ harness, most: harness.plan && harness.told?.account?.signedIn !== false ? harness.plan.limits.toSorted((a, b) => usedOf(b) - usedOf(a))[0] : undefined })).toSorted((a, b) => (b.most ? usedOf(b.most) : -1) - (a.most ? usedOf(a.most) : -1))
/** How long until it starts again, in few words. */
export function resetIn({ resets, when }: Limit) {
  if (!resets) return when
  const minutes = Math.round((resets - Date.now()) / 60_000)
  if (minutes <= 0) return 'started again'
  if (minutes < 60) return `${minutes} min`
  const hours = Math.floor(minutes / 60)
  return hours < 24 ? `${hours} h ${minutes % 60} min` : `${Math.floor(hours / 24)} d ${hours % 24} h`
}

/** Asks all of them how much of their plan is used. Quick, and it costs nothing. What is less than a minute old is good enough, unless the person wants to know. */
export async function loadLimits(now = true) {
  if (!link.on) return
  // Somebody who looks again may just have signed in.
  const all = now ? get().harnesses.filter((each) => canSay(each) && each.told) : withPlan()
  await Promise.all(all.filter(({ plan }) => now || Date.now() - (plan?.at ?? 0) > 60_000).map(({ id }) => askOne(id)))
}
async function askOne(id: string) {
  asked.set(id, Date.now())
  set(({ asking }) => ({ asking: [...asking, id] }))
  try {
    const { told, of } = harnessOf(id) ?? {}
    // Antigravity never says who is signed in.
    if (!told || told.account?.signedIn === false || (!told.account && of !== 'antigravity')) await look(id, true)
    if (harnessOf(id)?.told?.account?.signedIn !== false) await askLimits(id)
  } finally {
    // It may be asked twice at once, and then the other one still goes on.
    set(({ asking }) => ({ asking: asking.toSpliced(asking.indexOf(id), 1) }))
  }
}
/** Keeps the numbers right while somebody looks: every ten minutes, one after the other. */
export function watchPlans() {
  let busy = false
  const turn = async () => {
    if (busy || document.hidden || !link.on) return
    busy = true
    for (const { id, plan } of withPlan()) if (Date.now() - Math.max(asked.get(id) ?? 0, plan?.at ?? 0) > 600_000) await askOne(id)
    busy = false
  }
  void turn()
  setInterval(() => void turn(), 60_000)
  document.addEventListener('visibilitychange', () => void turn())
}
const askLimits = async (id: string) => { const asked = performance.now(); try { swap(await ask<Harness>('POST', `/harnesses/${id}/limits`), asked) } catch { /* What it said before still stands there, with its time. */ } }

const asked = new Map<string, number>()
/** After some work, at most every five minutes, so that a warning comes in time. */
export function limitsSoon(app: string | undefined) {
  if (!app || document.hidden || Date.now() - (asked.get(app) ?? 0) < 300_000 || !withPlan().some(({ id }) => id === app)) return
  asked.set(app, Date.now())
  void askLimits(app)
}

let looking = false
/** Looks at everything on this computer, a few at a time. */
export async function lookAround() {
  if (!link.on || looking) return
  looking = true
  const old = get().harnesses.filter(({ program, told, seen, setup }) => program && !setup.off && (Date.now() - (told?.at ?? 0) > 60_000 || (!told?.account && !seen))).map(({ id }) => id)
  const work = async () => {
    for (let id = old.shift(); id; id = old.shift()) await meet(id)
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
  await termFor(app, install)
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

/** What came of a change: which models there are, and whether new chats can be with it. */
async function settled() {
  await again()
  await check(OWN)
}
/** Saves an endpoint. A key that is left out stays the one it was. Says whether it worked. */
export async function saveEndpoint(id: string | null, next: { name: string; format: Format; url: string; key?: string; models: Model[] }) {
  if (!link.on) {
    const { key, ...rest } = next
    set(({ endpoints }) => { const old = endpoints.find((each) => each.id === id); const made = { ...rest, id: id ?? `e${Date.now()}`, hasKey: !!key || !!old?.hasKey }; return { endpoints: old ? endpoints.map((each) => (each === old ? made : each)) : [...endpoints, made] } })
    return true
  }
  try { set({ endpoints: await ask<Endpoint[]>(id ? 'PUT' : 'POST', id ? `/endpoints/${id}` : '/endpoints', next) }); void settled(); return true } catch (why) { trouble(why); return false }
}
export async function dropEndpoint(id: string) {
  if (!link.on) { set(({ endpoints }) => ({ endpoints: endpoints.filter((each) => each.id !== id) })); return }
  try { set({ endpoints: await ask<Endpoint[]>('DELETE', `/endpoints/${id}`) }); void settled() } catch (why) { trouble(why) }
}
/** Asks an endpoint which models it has, also before it is saved. */
export async function modelsAt(at: { id?: string; name: string; format: Format; url: string; key?: string }): Promise<Model[]> {
  if (link.on) return ask<Model[]>('POST', '/endpoints/models', at)
  await new Promise((resolve) => setTimeout(resolve, 500))
  return ['large', 'medium', 'small', 'quick', 'coder', 'coder-small', 'reasoner', 'vision', 'draft', 'long'].map((id, i) => ({ id: `sample-${id}`, name: '', context: i % 3 ? 128_000 : 1_000_000, output: 0 }))
}

export const iconOf = (app: string) => foundOf(app)?.icon ?? 'cpu'
export const nameFor = (app: string) => foundOf(app)?.app ?? app
export const PROVIDER_ICON = { openrouter: 'openrouter', anthropic: 'anthropic', openai: 'openaiCompany', gemini: 'google', xai: 'xai', ollama: 'ollama' } as const
