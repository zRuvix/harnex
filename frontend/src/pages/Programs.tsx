/** Every program that can be an agent, with a page of settings for each, and the one provider they can share. */
import { useEffect, useRef, useState, type ReactNode } from 'react'
import { OWN, PROVIDER_ICON, addAccount, again, check, chosenIn, dropAccount, harnessOf, iconOf, look, lookAround, nameAccount, nameFor, newer, saveProvider, saveSetup, stateOf, terminal, turn, update, type Format, type Harness, type Knob, type Variable } from '../data/harnesses'
import { Icon, type IconName } from '../icons'
import { link } from '../live/link'
import { Bare } from '../parts/Bars'
import { Pick } from '../parts/Compose'
import type { Item } from '../parts/Menu'
import { Choice, Info, Key, Toggle } from '../parts/Ui'
import { Copy } from '../parts/Words'
import { set, useStore } from '../store'
import { Endpoints } from './Endpoints'

/** `about` explains it and stays behind its icon. `says` is how things stand right now, and that shows. */
export function Row({ name, about, says, children }: { name: string; about?: string; says?: string; children: ReactNode }) {
  return <div className="setting"><span><b>{name}{about && <Info>{about}</Info>}</b>{says && <small>{says}</small>}</span>{children}</div>
}

/** Text that is saved once somebody is through with it. */
export function Text({ value, label, placeholder, secret, onSave }: { value: string; label: string; placeholder?: string; secret?: boolean; onSave: (value: string) => void }) {
  const [text, setText] = useState(value)
  useEffect(() => setText(value), [value])
  return <input className="field small" type={secret ? 'password' : 'text'} value={text} aria-label={label} placeholder={placeholder} spellCheck={false} autoComplete="off" onChange={(event) => setText(event.target.value)} onBlur={() => { if (text !== value) onSave(text.trim()) }} onKeyDown={(event) => { if (event.key === 'Enter') event.currentTarget.blur() }} />
}

/** A line for the terminal, ready to be copied. */
const Command = ({ text }: { text: string }) => <div className="command"><code>{text}</code><Copy text={text} /></div>

/** Sees by itself what was installed meanwhile: at once, when the person comes back, and all the time while one is `missed`. */
function useFinds(missed: boolean) {
  useEffect(() => {
    let busy = false
    const search = async () => { if (busy || document.hidden) return; busy = true; await again(true); busy = false }
    void search()
    const timer = missed ? setInterval(() => void search(), 3000) : undefined
    addEventListener('focus', search)
    return () => { clearInterval(timer); removeEventListener('focus', search) }
  }, [missed])
}

/** Says what came of it, so that nobody wonders whether it did something. */
function LookAgain({ missed }: { missed?: string }) {
  const [state, setState] = useState<'' | 'busy' | 'done'>('')
  const press = async () => { setState('busy'); await Promise.all([again(), new Promise((resolve) => setTimeout(resolve, 400))]); setState('done') }
  return <><Key icon="reload" disabled={state === 'busy'} onClick={() => void press()}>{state === 'busy' ? 'Looking' : 'Look again'}</Key><span className="soft" role="status">{state === 'done' && (missed ? `${missed} is not here yet.` : 'This is all there is.')}</span></>
}

export function Programs() {
  const harnesses = useStore((state) => state.harnesses)
  const program = useStore((state) => state.program)
  const provider = useStore((state) => state.provider)
  useStore((state) => state.endpoints)
  const loaded = harnesses.length > 0
  useEffect(() => { if (loaded) void lookAround() }, [loaded])
  const one = harnesses.find(({ id }) => id === program)
  useFinds(!!one && !one.program)
  if (one) return <One key={one.id} harness={one} />
  const here = harnesses.filter(({ program }) => program)
  const rest = harnesses.filter(({ program }) => !program)
  return <>
    <h1>Programs<Info>{`Each of these can be an agent in Harnex. HarneX Agent is a part of Harnex and talks to any model you give it. The others run on this computer with your own sign-in${provider ? `, or on ${provider.name}, which they share` : ', or you set one provider that all of them share'}.`}</Info></h1>
    <h2 className="part-head">On this computer</h2>
    <ul className="programs">{here.map((harness) => <Line key={harness.id} harness={harness} />)}{!here.length && <li className="none">None of them yet.</li>}</ul>
    <h2 className="part-head">You can add</h2>
    <ul className="programs">{rest.map((harness) => <Line key={harness.id} harness={harness} />)}</ul>
    {link.on && <div className="keys"><LookAgain /></div>}
  </>
}

function Line({ harness }: { harness: Harness }) {
  const { kind, word } = stateOf(harness)
  const version = harness.program && harness.told?.version
  return (
    <li>
      <button type="button" className="program" data-state={kind} onClick={() => set({ program: harness.id })}>
        <Icon name={iconOf(harness.id)} size={26} /><b>{nameFor(harness.id)}{version && <code>{version}</code>}</b>
        <small>{kind !== 'gone' && <Light kind={kind} />}{word}</small><Icon name="right" size={14} />
      </button>
      {harness.program && <Toggle on={!harness.setup.off} label={`Use ${nameFor(harness.id)}`} onChange={(on) => void turn(harness.id, on)} />}
      {newer(harness) && harness.id === harness.of && <Update harness={harness} />}
    </li>
  )
}

/** Green means that it is there and signed in. */
const Light = ({ kind }: { kind: string }) => <i className="light" data-state={kind} aria-hidden="true" />

/** One program at a time, and only when somebody asks for it. */
function Update({ harness }: { harness: Harness }) {
  const [busy, setBusy] = useState(false)
  const go = async () => { setBusy(true); await update(harness.id); setBusy(false) }
  return <Key icon="download" disabled={busy} onClick={() => void go()}>{busy ? 'Updating' : newer(harness) ? `Update to ${harness.told!.latest}` : 'Update'}</Key>
}

/** Every account of one program, and a way to add another. */
function Accounts({ harness, signIn }: { harness: Harness; signIn: (id: string) => void }) {
  const all = useStore((state) => state.harnesses).filter(({ of }) => of === harness.of)
  const [adds, setAdds] = useState(false)
  const [name, setName] = useState('')
  const [busy, setBusy] = useState(false)
  const add = async () => {
    if (!name.trim() || busy) return
    setBusy(true)
    const id = await addAccount(harness.of, name.trim())
    setBusy(false)
    if (id) { signIn(id); set({ program: id }) }
  }
  return <>
    <ul className="accounts">{all.map((each) => {
      const { kind, word } = stateOf(each)
      const about = [each.told?.account?.who, each.told?.account?.plan].filter(Boolean).join(' · ')
      return <li key={each.id}><button type="button" aria-current={each.id === harness.id} onClick={() => set({ program: each.id })}><Light kind={kind} /><span><b>{each.account || nameFor(each.id)}</b><small>{kind === 'ready' ? about || word : word}</small></span>{each.id === harness.id && all.length > 1 && <small>This one</small>}</button></li>
    })}</ul>
    {!harness.accounts ? <p className="soft">It can be signed in to one account at a time.</p>
      : adds ? <form className="account-new" onSubmit={(event) => { event.preventDefault(); void add() }}><input className="field small" autoFocus value={name} maxLength={40} placeholder="Personal, Business" aria-label="Name of the new account" onChange={(event) => setName(event.target.value)} /><Key type="submit" main icon="login" disabled={!name.trim() || busy}>Add and sign in</Key><Key onClick={() => setAdds(false)}>Not now</Key></form>
      : <div className="keys"><Key icon="plus" disabled={!link.on} onClick={() => setAdds(true)}>Add another account</Key></div>}
  </>
}

function One({ harness }: { harness: Harness }) {
  const { id, setup, seen } = harness
  const provider = useStore((state) => state.provider)
  const mainApp = useStore((state) => state.mainApp)
  const [looks, setLooks] = useState(false)
  const name = nameFor(id)
  useStore((state) => state.endpoints)
  const state = stateOf(harness)
  const ours = harness.of === OWN
  const [waits, setWaits] = useState(false)
  const [sure, setSure] = useState(false)
  const extra = id !== harness.of
  const there = useRef(true)
  useEffect(() => { there.current = true; return () => { there.current = false } }, [])
  // The person signs in over there. Harnex sees by itself when that is done.
  const signIn = async (app: string) => {
    await terminal(app, false)
    if (!link.on) return
    setWaits(true)
    for (let i = 0; i < 60; i++) {
      await new Promise((resolve) => setTimeout(resolve, 3000))
      await look(app, true)
      const now = harnessOf(app)
      if (!now || !now.told?.account) break
      if (now.told.account.signedIn) { await check(app); break }
    }
    if (there.current) setWaits(false)
  }
  const save = (edit: Parameters<typeof saveSetup>[1]) => void saveSetup(id, edit)
  const tryIt = async () => { setLooks(true); await look(id); await check(id); setLooks(false) }
  const shares = harness.shares && !!provider
  const own = harness.key && setup.env.some(({ name }) => name === harness.key)
  return <>
    <header className="program-head">
      <Bare icon="back" label="All programs" size={20} onClick={() => set({ program: null })} />
      <Icon name={iconOf(id)} size={38} />
      <span><h1>{name}</h1><small data-state={state.kind}>{harness.program && <Light kind={state.kind} />}{state.word}{harness.told?.version && `, version ${harness.told.version}`}</small></span>
      {harness.program && !setup.off && <Key icon="reload" disabled={looks} onClick={() => void tryIt()}>{looks ? 'Starting it' : 'Check it'}</Key>}
      <a className="key" href={harness.docs} target="_blank" rel="noreferrer"><Icon name="out" size={16} />Its docs</a>
    </header>
    {seen?.why && state.kind === 'broken' && <p className="oops">{seen.why}</p>}

    {!harness.program && harness.install && <section className="group">
      <h2>Install it</h2>
      <p className="soft">Run this in a terminal. This page sees by itself when it is there.</p>
      <Command text={harness.install} />
      <div className="keys"><Key icon="terminal" onClick={() => void terminal(id, true)}>Open a terminal with it</Key>{link.on && <LookAgain missed={name} />}</div>
    </section>}

    {harness.program && <section className="group">
      <Row name={`Use ${name}`} about={setup.off ? 'It is off. Nothing starts it, and its chats wait until you turn it on.' : 'Turn it off to stop it and take it out of new chats. Its chats and what you set here stay.'}><Toggle on={!setup.off} label={`Use ${name}`} onChange={(on) => void turn(id, on)} /></Row>
    </section>}

    {ours && <Endpoints />}
    {ours && shares && <section className="group"><Row name={`Also on ${provider.name}`} about={provider.model ? `The model you set for all programs, ${provider.model}, is in its list too.` : 'Set a model there first, under One provider for all.'}><Toggle on={setup.shared} label={`Also on ${provider.name}`} onChange={(shared) => save({ shared })} /></Row></section>}

    {!ours && <section className="group">
      <h2>Account{!shares && <Info>{provider && !harness.takes.length ? `It only works with its own account, so it cannot use ${provider.name}.` : `It uses its own sign-in${harness.takes.length ? '. It could also run on a provider that all of them share' : ''}.`}</Info>}</h2>
      {shares && <Row name="Runs on" about={setup.shared ? `It uses the key and the model you set for ${provider.name}.` : 'It uses its own sign-in, or a key of its own.'}><Choice label="Runs on" value={setup.shared ? 'shared' : 'own'} onChange={(value) => save({ shared: value === 'shared' })} options={[{ value: 'own', name: 'Its own' }, { value: 'shared', name: provider.name }]} /></Row>}
      {!(shares && setup.shared) && harness.program && (state.kind === 'ready' || extra || harness.accounts) && <Accounts harness={harness} signIn={(app) => void signIn(app)} />}
      {!(shares && setup.shared) && harness.signIn && !['ready', 'off'].includes(state.kind) && <>
        {/* The line alone would sign in the first account. */}
        {!extra && <Command text={harness.signIn} />}
        <div className="keys"><Key icon="login" main disabled={!harness.program || waits} onClick={() => void signIn(id)}>{waits ? 'Waiting for you to sign in' : extra ? `Sign in to ${harness.account}` : 'Sign in'}</Key></div>
      </>}
      {harness.accounts && harness.program && link.on && <Row name="Name of this account" about="You see it wherever you choose an agent."><Text label="Name of this account" value={harness.account} placeholder="Personal" onSave={(value) => { if (value || !extra) void nameAccount(id, value) }} /></Row>}
      {!(shares && setup.shared) && harness.key && (own || !['ready', 'off'].includes(state.kind)) && <Row name="A key instead" about={own ? 'A key is saved. Type another one to change it, or take it out below.' : `Goes to ${name} only, as ${harness.key}.`}><Text secret label="Its key" value="" placeholder={own ? 'Saved' : 'Paste a key'} onSave={(value) => { if (value) save({ env: [...setup.env.filter(({ name }) => name !== harness.key), { name: harness.key!, value }] }) }} /></Row>}
    </section>}

    {harness.program && harness.updates && <section className="group">
      <h2>Version</h2>
      <Row name={harness.told?.version || 'It does not say'} says={newer(harness) ? `${harness.told!.latest} is out.` : harness.told?.version && harness.told.latest ? 'This is the newest one.' : 'Harnex cannot see here whether there is a newer one.'}>{(newer(harness) || !harness.told?.version || !harness.told.latest) && <Update harness={harness} />}</Row>
    </section>}

    {!!seen?.options.length && <section className="group">
      <h2>What new chats start with</h2>
      {[...chosenIn(harness), ...seen.options.filter(({ kind, choices }) => kind !== 'model' && kind !== 'effort' && choices.length)].map((option) => {
        const now = setup.options[option.id] ?? option.value
        const chosen = option.choices.find(({ value }) => value === now)
        return <Row key={option.id} name={option.name} about={chosen?.about}><Pick label={option.name} title={option.name} name={chosen?.name ?? (now || 'Choose')} items={() => option.choices.map((choice): Item => ({ label: choice.name, detail: choice.about, checked: choice.value === now, run: () => save({ options: { ...setup.options, [option.id]: choice.value } }) }))} /></Row>
      })}
    </section>}

    <section className="group">
      <h2>How it works</h2>
      <Row name="Helpers of its own" about={harness.given ? 'It has none itself, so Harnex gives it some.' : 'It may start others for parts of its work. You see them in its chat.'}><Toggle on={setup.helpers} label="Helpers of its own" onChange={(helpers) => save({ helpers })} /></Row>
      {harness.knobs.map((knob) => <KnobRow key={knob.id} knob={knob} models={seen?.options.find(({ kind }) => kind === 'model')?.choices ?? []} value={setup.knobs[knob.id] ?? ''} onSave={(value) => { const { [knob.id]: _, ...rest } = setup.knobs; save({ knobs: value ? { ...rest, [knob.id]: value } : rest }) }} />)}
      {!setup.off && <Row name="The one new chats are with" about="Until you choose another one."><Toggle on={mainApp === id} label="New chats are with this one" onChange={(on) => set({ mainApp: on ? id : '' })} /></Row>}
    </section>

    <section className="group">
      <h2>How it is started</h2>
      {!ours && <>
      <Row name="Program" about="Only when Harnex does not find it, or finds the wrong one."><Text label="Program" value={setup.program} placeholder={harness.program ?? 'Its path'} onSave={(value) => save({ program: value })} /></Row>
      <Row name="More arguments" about="Put behind its own. Quotes keep words together."><Text label="More arguments" value={setup.args} placeholder="None" onSave={(value) => save({ args: value })} /></Row>
      </>}
      <Variables all={setup.env} onSave={(env) => save({ env })} />
    </section>

    {extra && <section className="group">
      <h2>Take this account out</h2>
      <p className="soft">Its sign-in and its history in {name} are deleted from this computer. The account itself stays, and so do your other ones.</p>
      <div className="keys">{sure ? <><Key warn icon="trash" onClick={() => void dropAccount(id).then((gone) => { if (gone) set({ program: harness.of }); else setSure(false) })}>Yes, take it out</Key><Key onClick={() => setSure(false)}>Keep it</Key></> : <Key icon="trash" onClick={() => setSure(true)}>Take it out</Key>}</div>
    </section>}
  </>
}

function KnobRow({ knob, models, value, onSave }: { knob: Knob; models: { value: string; name: string; about?: string }[]; value: string; onSave: (value: string) => void }) {
  const { kind } = knob
  return (
    <Row name={knob.name} about={knob.about}>
      {kind.as === 'switch' ? <Toggle on={value === 'true'} label={knob.name} onChange={(on) => onSave(on ? 'true' : '')} />
        : kind.as === 'text' ? <Text label={knob.name} value={value} placeholder="Usual" onSave={onSave} />
        : kind.as === 'model' ? <Pick label={knob.name} title={knob.name} name={models.find((model) => model.value === value)?.name ?? (value || 'None')} items={() => [{ label: 'None', checked: !value, run: () => onSave('') }, ...models.map((model): Item => ({ label: model.name, detail: model.about, checked: model.value === value, run: () => onSave(model.value) }))]} />
        : kind.as === 'pick' && <Pick label={knob.name} title={knob.name} name={kind.of.find(([id]) => id === value)?.[1] ?? 'Usual'} items={() => [{ label: 'Usual', checked: !value, run: () => onSave('') }, ...kind.of.map(([id, name]): Item => ({ label: name, checked: id === value, run: () => onSave(id) }))]} />}
    </Row>
  )
}

function Variables({ all, onSave }: { all: Variable[]; onSave: (all: Variable[]) => void }) {
  const [name, setName] = useState('')
  const [value, setValue] = useState('')
  const add = () => { if (!/^[A-Za-z_][A-Za-z0-9_]*$/.test(name)) return; onSave([...all.filter((each) => each.name !== name), { name, value }]); setName(''); setValue('') }
  return (
    <div className="variables">
      <span><b>Variables<Info>Only this program sees them. Secret ones are never shown again.</Info></b></span>
      {all.map((each) => <p key={each.name}><code>{each.name}</code><code>{each.hidden ? 'Saved' : each.value}</code><Bare icon="close" label={`Take out ${each.name}`} size={16} onClick={() => onSave(all.filter(({ name }) => name !== each.name))} /></p>)}
      <form onSubmit={(event) => { event.preventDefault(); add() }}><input className="field small" value={name} placeholder="NAME" aria-label="Name of the variable" spellCheck={false} onChange={(event) => setName(event.target.value.trim())} /><input className="field small" value={value} placeholder="Value" aria-label="Its value" spellCheck={false} onChange={(event) => setValue(event.target.value)} /><Key type="submit" icon="plus" disabled={!name}>Add</Key></form>
    </div>
  )
}

export const FORMATS: { value: Format; name: string }[] = [{ value: 'chat', name: 'Chat completions' }, { value: 'responses', name: 'Responses' }, { value: 'anthropic', name: 'Anthropic messages' }, { value: 'google', name: 'Google' }]

/** One key for everybody. */
export function ProviderPage() {
  const provider = useStore((state) => state.provider)
  const presets = useStore((state) => state.presets)
  const harnesses = useStore((state) => state.harnesses)
  const [id, setId] = useState(provider?.id ?? '')
  const [key, setKey] = useState('')
  const [model, setModel] = useState(provider?.model ?? '')
  const [url, setUrl] = useState(provider?.id === 'own' ? provider.doors[0]?.url ?? '' : '')
  const [format, setFormat] = useState<Format>(provider?.id === 'own' ? provider.doors[0]?.format ?? 'chat' : 'chat')
  const preset = presets.find((each) => each.id === id)
  const own = id === 'own'
  const same = provider?.id === id
  const doors = preset ? preset.doors.map(([format]) => format) : own ? [format] : []
  const able = harnesses.filter(({ takes }) => takes.some((each) => doors.includes(each)))
  const ready = !!id && !!model.trim() && (!own || /^https?:\/\//.test(url))
  return <>
    <h1>One provider for all<Info>One key and one model for every agent that can use it. You don't need any of this when your programs are signed in themselves.</Info></h1>
    <div className="start-apps" role="radiogroup" aria-label="Provider">
      <button type="button" role="radio" aria-checked={!id} onClick={() => { setId(''); if (provider) void saveProvider(null) }}><Icon name="user" size={26} /><b>None</b></button>
      {presets.map((each) => <button key={each.id} type="button" role="radio" aria-checked={each.id === id} onClick={() => { setId(each.id); setModel(provider?.id === each.id ? provider.model : ''); setKey('') }}><Icon name={(PROVIDER_ICON[each.id as keyof typeof PROVIDER_ICON] ?? 'cpu') as IconName} size={26} /><b>{each.name}</b></button>)}
      <button type="button" role="radio" aria-checked={own} onClick={() => { setId('own'); setModel(provider?.id === 'own' ? provider.model : '') }}><Icon name="sliders" size={26} /><b>My own</b></button>
    </div>
    {id && <form className="group" onSubmit={(event) => { event.preventDefault(); if (ready) { void saveProvider({ id, model: model.trim(), ...(key && { key }), ...(own && { name: 'My own', doors: [{ format, url: url.trim() }] }) }); setKey('') } }}>
      {own && <><Row name="Address" about="Up to the version, like http://localhost:8080/v1"><input className="field small" value={url} aria-label="Address" placeholder="https://" spellCheck={false} onChange={(event) => setUrl(event.target.value)} /></Row><Row name="How it is spoken to"><Pick label="How it is spoken to" title="How it is spoken to" name={FORMATS.find(({ value }) => value === format)!.name} items={() => FORMATS.map((each) => ({ label: each.name, checked: each.value === format, run: () => setFormat(each.value) }))} /></Row></>}
      <Row name="Key" about={same && provider?.hasKey ? 'A key is saved. Leave this empty to keep it.' : preset?.keys ? 'It stays on this computer, in a file only you can read.' : 'Only when it wants one.'}><input className="field small" type="password" value={key} aria-label="Key" autoComplete="off" placeholder={same && provider?.hasKey ? 'Saved' : 'Paste it'} onChange={(event) => setKey(event.target.value)} /></Row>
      {preset?.keys && <p className="soft">You get one at <a className="text-key" href={preset.keys} target="_blank" rel="noreferrer">{preset.keys.replace(/^https:\/\//, '')}</a></p>}
      <Row name="Model" about="Written the way the provider writes it."><input className="field small" value={model} aria-label="Model" placeholder={preset?.example ?? 'Its name'} spellCheck={false} onChange={(event) => setModel(event.target.value)} /></Row>
      <div className="keys"><Key type="submit" main icon="check" disabled={!ready}>Save</Key></div>
      <h2 className="part-head">Who can use it</h2>
      <ul className="able">{harnesses.map((harness) => <li key={harness.id} data-on={able.includes(harness)} title={able.includes(harness) ? undefined : 'Only works with its own account, or speaks to it in another way'}><Icon name={iconOf(harness.id)} size={22} />{nameFor(harness.id)}</li>)}</ul>
    </form>}
  </>
}
