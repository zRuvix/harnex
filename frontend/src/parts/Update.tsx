/** A newer Harnex: a key at the top right while there is one, and what is new under it. */
import { useEffect, useRef, useState } from 'react'
import { Icon } from '../icons'
import { loadUpdate, startUpdate, type Update } from '../live/update'
import { set, useStore } from '../store'
import { openAsks } from './Needs'
import { Loading } from './Loading'
import { Key } from './Ui'
import { Words } from './Words'

const percent = ({ part }: Update) => `${Math.floor(Math.min(1, part) * 100)}%`
const nameOf = (update: Update) => ({ rest: 'Update', loading: percent(update), ready: 'Restart', starting: 'Restarting' })[update.step]

export function UpdateKey() {
  const update = useStore((state) => state.update)
  const open = useStore((state) => !!state.updateBox)
  if (!update?.latest) return null
  return <button type="button" className="update-key" data-step={update.step} aria-label={`Harnex ${update.latest} is out. ${nameOf(update)}`} title={`Harnex ${update.latest} is out`} aria-expanded={open} onClick={() => set({ updateBox: open ? null : 'asked' })}><Icon name={update.step === 'ready' ? 'reload' : 'download'} size={16} /><span>{nameOf(update)}</span></button>
}

export function UpdateBox() {
  const update = useStore((state) => state.update)
  const how = useStore((state) => state.updateBox)
  // What came up by itself makes room for what is more important.
  const other = useStore((state) => state.needs || !!state.planBox || !!state.trouble || state.away || openAsks(state.talk).length > 0)
  const box = useRef<HTMLDivElement>(null)
  const open = !!update?.latest && !!how && !(how === 'itself' && other)
  useEffect(() => {
    if (!open) return
    const close = () => set({ updateBox: null })
    // When it came by itself, a press somewhere else was not meant for it.
    const onPress = (event: PointerEvent) => { if (how === 'asked' && !(event.target as Element).closest('.update-box, .update-key')) close() }
    const onKey = (event: KeyboardEvent) => { if (event.key === 'Escape') close() }
    addEventListener('pointerdown', onPress, true)
    addEventListener('keydown', onKey)
    // Nor does it take the keyboard from somebody who is writing.
    if (how === 'asked') box.current?.focus({ preventScroll: true })
    return () => { removeEventListener('pointerdown', onPress, true); removeEventListener('keydown', onKey) }
  }, [open, how])
  if (!open) return null
  return <div ref={box} className="update-box" role={how === 'asked' ? 'dialog' : 'status'} aria-label="A newer Harnex" tabIndex={-1}><Inside update={update} /></div>
}

function Inside({ update }: { update: Update }) {
  const { step } = update
  return <>
    <header><b>Harnex {update.latest}</b><small>You have {update.here}</small></header>
    {update.notes && <div className="update-notes"><Words text={update.notes} /></div>}
    {step === 'loading' && <i className="update-bar" role="progressbar" aria-label="Download" aria-valuemin={0} aria-valuemax={100} aria-valuenow={Math.floor(update.part * 100)}><i style={{ width: percent(update) }} /></i>}
    {step === 'starting' && <Loading>Harnex opens again in a moment</Loading>}
    {step === 'ready' && <p>Harnex closes and opens again. What agents are doing right now stops.</p>}
    {update.trouble && <p className="update-trouble" role="alert">{update.trouble}</p>}
    <footer>
      <UpdateDoes update={update} />
      {step !== 'starting' && <Key onClick={() => set({ updateBox: null })}>{step === 'loading' ? 'Hide' : 'Later'}</Key>}
    </footer>
  </>
}

/** The one thing to do next. Also in the settings. */
export function UpdateDoes({ update }: { update: Update }) {
  const [busy, setBusy] = useState(false)
  const does = (what: () => Promise<void>) => async () => { setBusy(true); await what(); setBusy(false) }
  if (!update.can) return <a className="key key-main" href={update.page ?? undefined} target="_blank" rel="noreferrer">Get it</a>
  if (update.step === 'ready') return <Key main disabled={busy} onClick={() => void does(startUpdate)()}>Restart now</Key>
  if (update.step === 'rest') return <Key main disabled={busy} onClick={() => void does(loadUpdate)()}>{update.trouble ? 'Try again' : 'Update'}{update.size ? ` (${Math.max(1, Math.round(update.size / 1e6))} MB)` : ''}</Key>
  return <Key main disabled>{step(update)}</Key>
}
const step = (update: Update) => (update.step === 'loading' ? `Getting it, ${percent(update)}` : 'Restarting')
