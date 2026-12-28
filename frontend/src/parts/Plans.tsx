/** How much is used of what the person pays for: a number for each plan that is always in sight, and all of it on a press. */
import { useEffect, useRef, useState } from 'react'
import { ago, at } from '../clock'
import { FULL, NEARLY, iconOf, loadLimits, nameFor, planRows, resetIn, usedOf, type Harness, type Limit } from '../data/harnesses'
import { go } from '../desk'
import { Icon } from '../icons'
import { get, set, useStore } from '../store'
import { Bare } from './Bars'
import { Logo } from './Loading'

const heat = (used: number) => (used >= FULL ? 'full' : used >= NEARLY ? 'near' : undefined)
const usePlans = () => planRows(useStore((state) => state.harnesses))
/** Goes on by itself, so that the time that is left is right. */
function useMinute() {
  const [, again] = useState(0)
  useEffect(() => { const timer = setInterval(() => again((n) => n + 1), 30_000); return () => clearInterval(timer) }, [])
}

/** The fullest window of each plan, the one that runs out first in front. */
export function PlanKey({ up = false }: { up?: boolean }) {
  const open = useStore((state) => !!state.planBox)
  const all = usePlans().filter(({ most }) => most)
  useMinute()
  if (!all.length) return null
  const press = (event: React.MouseEvent<HTMLButtonElement>) => {
    const box = event.currentTarget.getBoundingClientRect()
    set({ planBox: open ? null : up ? { left: box.left, bottom: innerHeight - box.top + 6 } : { left: box.left, top: box.bottom + 8 } })
  }
  return (
    <button type="button" className="plan-key" aria-label="How much of your plans is used" aria-expanded={open} onClick={press}>
      {all.map(({ harness, most }) => { const used = Math.round(usedOf(most!)); return <span key={harness.id} data-heat={heat(used)} title={`${nameFor(harness.id)}, ${most!.name}: ${used}% used`}><Icon name={iconOf(harness.id)} size={16} />{used}%</span> })}
    </button>
  )
}

export function PlanBox() {
  const place = useStore((state) => state.planBox)
  const [busy, setBusy] = useState(false)
  const box = useRef<HTMLDivElement>(null)
  const open = !!place
  const look = async (now: boolean) => { setBusy(true); await loadLimits(now); setBusy(false) }
  useEffect(() => {
    if (!open) return
    const close = () => set({ planBox: null })
    const onPress = (event: PointerEvent) => { if (!(event.target as Element).closest('.plan-box, .plan-key')) close() }
    const onKey = (event: KeyboardEvent) => { if (event.key === 'Escape') close() }
    addEventListener('pointerdown', onPress, true)
    addEventListener('keydown', onKey)
    addEventListener('resize', close)
    box.current?.focus({ preventScroll: true })
    void look(false)
    return () => { removeEventListener('pointerdown', onPress, true); removeEventListener('keydown', onKey); removeEventListener('resize', close) }
  }, [open])
  if (!place) return null
  // Never over the edge, wherever it was opened.
  return <div ref={box} className="plan-box" role="dialog" aria-label="Your plans" tabIndex={-1} style={{ ...place, left: Math.max(8, Math.min(place.left, innerWidth - Math.min(384, innerWidth - 16) - 8)) }}><Rows busy={busy} onLook={() => void look(true)} /></div>
}

function Rows({ busy, onLook }: { busy: boolean; onLook: () => void }) {
  const all = usePlans()
  const asking = useStore((state) => state.asking)
  useMinute()
  const seen = Math.max(0, ...all.map(({ harness }) => harness.plan?.at ?? 0))
  const leave = (page: 'usage' | 'settings', program?: string) => { set({ planBox: null }); void go(page, page === 'settings' ? { part: 'programs', program: program ?? null } : undefined) }
  return <>
    <header><b>Your plans</b><small className="loads" role="status">{busy ? <><Logo size={16} />Looking…</> : seen ? ago(at(seen)) : ''}</small><Bare icon="reload" label="Look again" size={18} disabled={busy} onClick={onLook} /></header>
    <ul>{all.map(({ harness, most }) => (
      <li key={harness.id}><button type="button" onClick={() => leave('settings', harness.id)}>
        <Icon name={iconOf(harness.id)} size={22} />
        <span className="plan-top"><b>{nameFor(harness.id)}</b><small title={harness.told?.account?.who}>{harness.told?.account?.plan}</small></span>
        {most ? <span className="plan-windows">{harness.plan!.limits.map((limit) => <Window key={limit.name} limit={limit} />)}</span> : <small className="plan-none">{nothing(harness, asking.includes(harness.id))}</small>}
      </button></li>
    ))}</ul>
    {!all.length && <p className="none">None of your agents can say how much of a plan is used. Claude Code, Codex, Grok and Antigravity can.</p>}
    <footer><button type="button" onClick={() => leave('usage')}>Tokens of each agent<Icon name="right" size={16} /></button><button type="button" onClick={() => leave('settings')}>Your accounts<Icon name="right" size={16} /></button></footer>
  </>
}
const nothing = ({ told, plan }: Harness, busy: boolean) => (told?.account && !told.account.signedIn ? 'Not signed in' : plan && !plan.limits.length ? 'No plan with a limit' : busy ? 'Looking…' : 'It did not say')

function Window({ limit }: { limit: Limit }) {
  const used = Math.round(usedOf(limit))
  return <span className="plan-window" data-heat={heat(used)}><small>{limit.name}</small><i><i style={{ width: `${Math.max(used && 3, Math.min(100, used))}%` }} /></i><b>{used}%</b><small>{resetIn(limit)}</small></span>
}
/** Opens it from anywhere, beside the numbers when they are in sight. */
export function showPlans() {
  const box = document.querySelector('.plan-key')?.getBoundingClientRect()
  const low = !!box && box.top > innerHeight / 2
  set({ planBox: get().planBox ? null : low ? { left: box.left, bottom: innerHeight - box.top + 6 } : { left: box?.left ?? innerWidth, top: (box?.bottom ?? 50) + 6 } })
}
