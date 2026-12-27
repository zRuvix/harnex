/** The addresses HarneX Agent talks to directly: as many as somebody likes, each with its own key and models. */
import { useMemo, useState } from 'react'
import { PROVIDER_ICON, dropEndpoint, modelsAt, saveEndpoint, type Endpoint, type Format, type Model } from '../data/harnesses'
import { Icon, type IconName } from '../icons'
import { Bare } from '../parts/Bars'
import { Pick } from '../parts/Compose'
import { Key } from '../parts/Ui'
import { useStore } from '../store'
import { FORMATS, Row } from './Programs'

/** The language each of the known ones is best spoken to in. */
const BEST: Record<string, Format> = { openai: 'responses', gemini: 'google', anthropic: 'anthropic' }
const iconFor = (id: string) => (PROVIDER_ICON[id as keyof typeof PROVIDER_ICON] ?? 'link') as IconName
const short = (tokens: number) => (tokens >= 1_000_000 ? `${+(tokens / 1_000_000).toFixed(1)}M` : tokens ? `${Math.round(tokens / 1000)}k` : '')
/** `128k`, `1M` and `128000` all mean what people think. */
const tokens = (text: string) => { const said = /^([\d.]+)\s*([km]?)$/i.exec(text.trim()); return said ? Math.round(Number(said[1]) * ({ k: 1000, m: 1_000_000 }[said[2].toLowerCase()] ?? 1)) || 0 : 0 }
const placeOf = (url: string) => url.replace(/^https?:\/\//, '')

export function Endpoints() {
  const endpoints = useStore((state) => state.endpoints)
  const presets = useStore((state) => state.presets)
  const [open, setOpen] = useState<string | null>(endpoints.length ? null : 'new')
  const known = (url: string) => presets.find(({ doors }) => doors.some(([, each]) => placeOf(each).split('/')[0] === placeOf(url).split('/')[0]))?.id ?? ''
  return (
    <section className="group">
      <h2>Endpoints</h2>
      <p className="soft">Where its models are. Add as many as you like: every model you pick is in the list when you start a chat.</p>
      {endpoints.length > 0 && <ul className="endpoints">{endpoints.map((each) => <li key={each.id} data-open={open === each.id}>
        <button type="button" className="program" aria-expanded={open === each.id} onClick={() => setOpen(open === each.id ? null : each.id)}><Icon name={iconFor(known(each.url))} size={24} /><b>{each.name}<code>{placeOf(each.url)}</code></b><small>{each.models.length === 1 ? each.models[0].name || each.models[0].id : `${each.models.length} models`}</small><Icon name="down" size={13} /></button>
        {open === each.id && <Form old={each} onDone={() => setOpen(null)} />}
      </li>)}</ul>}
      {open === 'new' ? <Form onDone={endpoints.length ? () => setOpen(null) : undefined} /> : <div className="keys"><Key icon="plus" main={!endpoints.length} onClick={() => setOpen('new')}>Add an endpoint</Key></div>}
    </section>
  )
}

function Form({ old, onDone }: { old?: Endpoint; onDone?: () => void }) {
  const presets = useStore((state) => state.presets)
  const [preset, setPreset] = useState('')
  const [name, setName] = useState(old?.name ?? '')
  const [url, setUrl] = useState(old?.url ?? '')
  const [format, setFormat] = useState<Format>(old?.format ?? 'chat')
  const [key, setKey] = useState('')
  const [models, setModels] = useState<Model[]>(old?.models ?? [])
  const [busy, setBusy] = useState<'' | 'models' | 'save'>('')
  const [sure, setSure] = useState(false)
  const [found, setFound] = useState<Model[] | null>(null)
  const [why, setWhy] = useState('')
  const chosen = presets.find(({ id }) => id === preset)
  const keeps = !!old?.hasKey && old.url === url.trim().replace(/\/+$/, '') && old.format === format
  const at = { ...(old && { id: old.id }), name: name.trim() || placeOf(url.trim()).split('/')[0], format, url: url.trim(), ...(key.trim() && { key: key.trim() }) }
  const reachable = /^https?:\/\/[^/]+/.test(at.url)
  const start = (id: string) => {
    const one = presets.find((each) => each.id === id)
    setPreset(id)
    setFound(null); setWhy(''); setModels([])
    const door = one?.doors.find(([each]) => each === (BEST[id] ?? 'chat')) ?? one?.doors[0]
    setName(one ? one.name.replace(/ on this computer$/, '') : ''); setUrl(door?.[1] ?? ''); setFormat(door?.[0] ?? 'chat')
  }
  const search = async () => {
    setBusy('models'); setWhy('')
    try { const all = await modelsAt(at); setFound(all); if (!all.length) setWhy('It answered, but has no models. Add one by its name.') } catch (error) { setFound(null); setWhy(error instanceof Error ? error.message : String(error)) }
    setBusy('')
  }
  const save = async () => {
    setBusy('save')
    const fine = await saveEndpoint(old?.id ?? null, { ...at, models })
    setBusy('')
    if (fine) { setKey(''); onDone?.() }
  }
  return (
    <form className="endpoint" onSubmit={(event) => { event.preventDefault(); if (reachable && models.length && !busy) void save() }}>
      {!old && <div className="start-apps" role="radiogroup" aria-label="Which endpoint">
        {presets.map((each) => <button key={each.id} type="button" role="radio" aria-checked={each.id === preset} onClick={() => start(each.id)}><Icon name={iconFor(each.id)} size={24} /><b>{each.name.replace(/ on this computer$/, '')}</b></button>)}
        <button type="button" role="radio" aria-checked={preset === 'own'} onClick={() => start('own')}><Icon name="sliders" size={24} /><b>Any other</b></button>
      </div>}
      {(old || preset) && <>
        <Row name="Name"><input className="field small" value={name} maxLength={40} aria-label="Name" placeholder={placeOf(url).split('/')[0] || 'What you call it'} onChange={(event) => setName(event.target.value)} /></Row>
        <Row name="Address" about="Up to the version, like http://localhost:8080/v1"><input className="field small" value={url} aria-label="Address" placeholder="https://" spellCheck={false} onChange={(event) => setUrl(event.target.value)} /></Row>
        <Row name="How it is spoken to" about="Most speak chat completions."><Pick label="How it is spoken to" title="How it is spoken to" name={FORMATS.find(({ value }) => value === format)!.name} items={() => FORMATS.map((each) => ({ label: each.name, checked: each.value === format, run: () => setFormat(each.value) }))} /></Row>
        <Row name="Key" about={keeps ? 'A key is saved. Leave this empty to keep it.' : old?.hasKey ? 'The saved key was for the old address. Paste one for this.' : 'Only when it wants one. It stays on this computer.'}><input className="field small" type="password" value={key} aria-label="Key" autoComplete="off" placeholder={keeps ? 'Saved' : 'Paste it'} onChange={(event) => setKey(event.target.value)} /></Row>
        {chosen?.keys && <p className="soft">You get one at <a className="text-key" href={chosen.keys} target="_blank" rel="noreferrer">{placeOf(chosen.keys)}</a></p>}
        <Models all={models} found={found} onChange={setModels} />
        {why && <p className="oops" role="alert">{why}</p>}
        <div className="keys">
          <Key type="submit" main icon="check" disabled={!reachable || !models.length || !!busy}>{busy === 'save' ? 'Saving' : old ? 'Save' : 'Add it'}</Key>
          <Key icon="reload" disabled={!reachable || !!busy} onClick={() => void search()}>{busy === 'models' ? 'Asking it' : 'See its models'}</Key>
          {old && (sure ? <Key warn icon="trash" onClick={() => void dropEndpoint(old.id)}>Yes, take it out</Key> : <Key icon="trash" onClick={() => setSure(true)}>Take it out</Key>)}
          {onDone && <Key onClick={onDone}>Not now</Key>}
        </div>
      </>}
    </form>
  )
}

/** Those that are picked, and those that could be. */
function Models({ all, found, onChange }: { all: Model[]; found: Model[] | null; onChange: (all: Model[]) => void }) {
  const [words, setWords] = useState('')
  const typed = words.trim()
  const fits = useMemo(() => { const parts = typed.toLowerCase().split(/\s+/); return (found ?? []).filter(({ id, name }) => parts.every((part) => `${id} ${name}`.toLowerCase().includes(part))) }, [found, typed])
  const has = (id: string) => all.some((each) => each.id === id)
  const add = () => { if (!typed || has(typed)) return; onChange([...all, found?.find(({ id }) => id === typed) ?? { id: typed, name: '', context: 0, output: 0 }]); setWords('') }
  const flip = (model: Model) => onChange(has(model.id) ? all.filter(({ id }) => id !== model.id) : [...all, model])
  return (
    <div className="models">
      <span><b>Models</b><small>{found ? 'Tick those you want to use.' : 'See what it has, or type a name the way the endpoint writes it.'}</small></span>
      {all.map((model) => <p key={model.id}><span><b>{model.name || model.id}</b>{model.name && <small>{model.id}</small>}</span>
        <input key={model.context} className="field small" defaultValue={short(model.context)} placeholder="Size" title="How many tokens fit in, like 128k or 1M" aria-label={`How many tokens fit into ${model.name || model.id}`} onBlur={(event) => { const context = tokens(event.target.value); if (context !== model.context && event.target.value !== short(model.context)) onChange(all.map((each) => (each.id === model.id ? { ...each, context } : each))) }} onKeyDown={(event) => { if (event.key === 'Enter') { event.preventDefault(); event.currentTarget.blur() } }} />
        <Bare icon="close" label={`Take out ${model.name || model.id}`} size={16} onClick={() => flip(model)} /></p>)}
      <div className="models-add"><input className="field small" value={words} aria-label={found ? 'Find a model' : 'Name of a model'} placeholder={found ? `Find one of ${found.length}` : 'Name of a model'} spellCheck={false} onChange={(event) => setWords(event.target.value)} onKeyDown={(event) => { if (event.key !== 'Enter') return; event.preventDefault(); if (fits.length === 1) { if (!has(fits[0].id)) flip(fits[0]); setWords('') } else add() }} /><Key icon="plus" disabled={!typed || has(typed)} onClick={add}>Add</Key></div>
      {found && found.length > 0 && <ul aria-label="What it has">{fits.slice(0, 200).map((model) => <li key={model.id}><button type="button" role="checkbox" aria-checked={has(model.id)} onClick={() => flip(model)}><i>{has(model.id) && <Icon name="check" size={16} />}</i><span>{model.name || model.id}</span>{model.name && model.name !== model.id && <code>{model.id}</code>}<small>{short(model.context)}</small></button></li>)}{!fits.length && <li className="none">It has none of that name. Press Add to use it anyway.</li>}{fits.length > 200 && <li className="none">{fits.length - 200} more. Type a part of the name.</li>}</ul>}
    </div>
  )
}
