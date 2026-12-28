/** The last step: what is in the folder goes into a commit, to GitHub, and into a pull request. */
import { useCallback, useEffect, useRef, useState } from 'react'
import type { Changed } from '../data/changes'
import { branchFrom, commit, fileOf, fix, harbor, openPull, pull, push, saidBy, words, type Harbor, type Pull } from '../data/git'
import { chat } from '../desk'
import { Icon } from '../icons'
import { Bare } from '../parts/Bars'
import { Code } from '../parts/Code'
import { Later } from '../parts/Later'
import { Logo } from '../parts/Loading'
import { Key, Toggle, menuUnder } from '../parts/Ui'
import { get, useStore } from '../store'

/** Asked for again when somebody comes back to the window, because git is used elsewhere as well. */
export function useHarbor() {
  const [now, setNow] = useState<Harbor | null>(null)
  const changes = useStore((state) => state.changes)
  const turn = useRef(0)
  // Only the newest answer counts, also when an older one takes longer.
  const look = useCallback(async () => { const mine = ++turn.current; const next = await harbor(); if (next && mine === turn.current) setNow(next); return next }, [])
  useEffect(() => { void look() }, [look, changes])
  useEffect(() => { const on = () => void look(); addEventListener('focus', on); return () => removeEventListener('focus', on) }, [look])
  return [now, look] as const
}
const many = (count: number, one: string) => `${count} ${one}${count === 1 ? '' : 's'}`

export function Ship({ now, look, onBack }: { now: Harbor; look: () => Promise<unknown>; onBack: () => void }) {
  // What looks like a key stays out until somebody wants it in.
  const [left, setLeft] = useState<Record<string, boolean>>({})
  const isIn = (path: string, secret: boolean) => left[path] === undefined ? !secret : !left[path]
  const chosen = new Set(now.files.filter((file) => isIn(file.path, file.private)).map(({ path }) => path))
  const [typed, setTyped] = useState<string | null>(null)
  const message = typed ?? saidBy(now, chosen)
  const [fresh, setFresh] = useState(false)
  const [name, setName] = useState<string | null>(null)
  const branch = name ?? branchFrom(message)
  const [busy, setBusy] = useState<string | null>(null)
  const [said, setSaid] = useState<string | null>(null)
  /** What the last commit was about is what the pull request is about, most of the time. */
  const [last, setLast] = useState('')
  const [request, setRequest] = useState<Pull | null | 'none' | string>('none')
  const agents = useStore((state) => state.agents)
  const alive = useRef(true)
  useEffect(() => { alive.current = true; return () => { alive.current = false } }, [])

  const askPull = useCallback(async () => {
    if (!now.web || !now.sent) { setRequest('none'); return }
    try { const next = await pull(); if (alive.current) setRequest(next) } catch (why) { if (alive.current) setRequest(why instanceof Error ? why.message : String(why)) }
  }, [now.web, now.sent, now.branch])
  useEffect(() => { void askPull() }, [askPull])
  const waits = typeof request === 'object' && !!request?.checks.some(({ state }) => state === 'wait')
  useEffect(() => { if (!waits) return; const timer = setInterval(() => { if (!document.hidden) void askPull() }, 20_000); return () => clearInterval(timer) }, [waits, askPull])

  const does = async (what: string, work: () => Promise<unknown>) => { setBusy(what); setSaid(null); try { await work() } finally { if (alive.current) { setBusy(null); await look() } } }
  const send = (then: boolean) => void does(then ? 'push' : 'commit', async () => {
    const made = await commit(message, [...chosen], fresh ? branch : null)
    if (!made) return
    setLast(message.trim().split('\n')[0]); setTyped(null); setFresh(false); setName(null)
    setSaid(`Committed as ${made.commit}.`)
    if (then && await push()) { setSaid(`Committed as ${made.commit}, and pushed.`); await askPull() }
  })
  const writes = () => {
    const by = now.kept.findLast(({ by }) => agents.some(({ id }) => id === by))?.by ?? (agents.some(({ id }) => id === get().one) ? get().one : agents[0]?.id)
    if (by) void does('words', async () => { const made = await words(by, [...chosen]); if (made && alive.current) setTyped(made.message) })
  }
  const blocked = !!busy || !chosen.size || !message.trim() || (fresh && !branch) || now.files.some(({ how }) => how === 'clash')
  const clash = now.files.find(({ how }) => how === 'clash')

  return (
    <section className="reading diff ship">
      <header>
        <Bare icon="back" label="All changes" size={20} onClick={onBack} />
        <div><h1>Commit and push</h1>
          <p className="ship-where"><span><Icon name="branch" size={16} />{now.branch || 'No branch'}</span>{now.ahead > 0 && <span>{many(now.ahead, 'commit')} not pushed yet</span>}{now.behind > 0 && <span>{many(now.behind, 'commit')} behind</span>}{!now.remote && <span>Only on this computer</span>}</p></div>
      </header>
      <div className="ship-in">
        {now.files.length ? <>
          <ul className="ship-files">{now.files.map((file) => <File key={`${file.path}${file.how}`} path={file.path} how={file.how} secret={file.private} on={chosen.has(file.path)} onChange={(on) => setLeft((old) => ({ ...old, [file.path]: !on }))} />)}</ul>
          {clash && <p className="ship-warn">Git still waits for you to sort out {clash.path}. Do that first, in your editor.</p>}
          <div className="ship-words">
            <textarea className="field area" rows={4} value={message} maxLength={8000} placeholder="What did you change?" aria-label="Message of the commit" onChange={(event) => setTyped(event.target.value)} />
            <Key icon="sparkle" disabled={!!busy || !agents.length || !chosen.size} onClick={writes}>{busy === 'words' ? 'Writing…' : 'Write it for me'}</Key>
          </div>
          <div className="right" data-on={fresh}><Icon name="branch" size={18} /><span>On a new branch</span><Toggle on={fresh} label="On a new branch" onChange={setFresh} /></div>
          {fresh && <input className="field small" value={branch} maxLength={100} spellCheck={false} placeholder="name-of-the-branch" aria-label="Name of the new branch" onChange={(event) => setName(event.target.value.replace(/\s+/g, '-'))} />}
          <div className="ship-keys">
            <Key icon="check" main={!now.remote} disabled={blocked} onClick={() => send(false)}>{busy === 'commit' ? 'Committing…' : chosen.size ? `Commit ${many(chosen.size, 'file')}` : 'Commit'}</Key>
            {now.remote && <Key icon="send" main disabled={blocked} onClick={() => send(true)}>{busy === 'push' ? 'Pushing…' : 'Commit and push'}</Key>}
          </div>
        </> : <p className="none">Everything in your folder is in a commit.</p>}
        {!now.files.length && now.remote && (now.ahead > 0 || !now.sent) && now.branch && <div className="ship-keys"><Key icon="send" main disabled={!!busy} onClick={() => void does('push', async () => { if (await push()) { setSaid('Pushed.'); await askPull() } })}>{busy === 'push' ? 'Pushing…' : `Push ${now.branch}`}</Key></div>}
        {said && <p className="ship-said" role="status"><Icon name="check" size={16} />{said}</p>}
        {now.web && <Request key={now.branch} now={now} request={request} last={last} busy={busy} does={does} onNew={askPull} />}
        {now.remote && !now.web && <p className="soft">Pull requests work with GitHub. For {now.remote}, open one on its own page.</p>}
      </div>
    </section>
  )
}

function File({ path, how, secret, on, onChange }: { path: string; how: string; secret: boolean; on: boolean; onChange: (on: boolean) => void }) {
  const [open, setOpen] = useState(false)
  const [what, setWhat] = useState<Changed | null>(null)
  const show = () => { setOpen(!open); if (!open) void fileOf(path).then((files) => { if (files?.[0]) setWhat(files[0]) }) }
  const word = secret ? 'May hold a key' : { new: 'New', gone: 'Goes away', clash: 'Both changed it' }[how]
  return (
    <li>
      <div className="ship-file" data-on={on}>
        <input type="checkbox" checked={on} aria-label={`Commit ${path}`} onChange={(event) => onChange(event.target.checked)} />
        <button type="button" aria-expanded={open} onClick={show}><span>{path}</span>{word && <small data-warn={secret || how === 'clash'}>{word}</small>}<Icon name="down" size={14} /></button>
      </div>
      {open && (what ? what.parts.length ? what.parts.map((part, i) => <Later key={part.id} first={i < 8} stays height={`${Math.min(part.lines.length, 300) * 21 + 28}px`}>{() => <Code part={part} />}</Later>) : <p className="soft ship-none">{what.binary ? 'A picture or another file without lines.' : 'It is empty.'}</p> : <p className="soft ship-none loads"><Logo />Looking…</p>)}
    </li>
  )
}

function Request({ now, request, last, busy, does, onNew }: { now: Harbor; request: Pull | null | string; last: string; busy: string | null; does: (what: string, work: () => Promise<unknown>) => Promise<void>; onNew: () => Promise<void> }) {
  const [title, setTitle] = useState<string | null>(null)
  const [body, setBody] = useState('')
  const [draft, setDraft] = useState(false)
  const agents = useStore((state) => state.agents)
  if (now.branch === now.main) return <><h2>Pull request</h2><p className="soft">Commit on a new branch to open one. This is {now.main}, where everything ends up.</p></>
  if (!now.branch) return null
  if (typeof request === 'string' && request !== 'none') return <><h2>Pull request</h2><p className="soft">{request}</p>{now.sent && <p><a className="text-key" href={`${now.web}/compare/${encodeURIComponent(now.branch)}?expand=1`} target="_blank" rel="noreferrer">Open one on GitHub instead</a></p>}</>
  if (request && typeof request === 'object') {
    const bad = request.checks.filter(({ state }) => state === 'bad').length
    return <>
      <h2>Pull request</h2>
      <a className="ship-pull" href={request.url} target="_blank" rel="noreferrer"><b>{request.title}</b><small>#{request.number}, {request.state}</small></a>
      {request.checks.length > 0 && <ul className="ship-checks">{request.checks.map((check, i) => <li key={i} data-state={check.state}><Icon name={{ good: 'check' as const, bad: 'close' as const, wait: 'clock' as const }[check.state]} size={16} />{check.name}<small>{{ good: '', bad: 'Failed', wait: 'Running' }[check.state]}</small></li>)}</ul>}
      {request.remarks.length > 0 && <ul className="ship-remarks">{request.remarks.map((remark, i) => <li key={i}><b>{remark.by}</b>{remark.place && <small>{remark.place}</small>}<p>{remark.text}</p></li>)}</ul>}
      <div className="ship-keys">
        <Key icon="reload" disabled={!!busy} onClick={() => void onNew()}>Look again</Key>
        {(bad > 0 || request.remarks.length > 0) && agents.length > 0 && <Key icon="swap" main disabled={!!busy} onClick={(event) => menuUnder(event.currentTarget, { title: 'Who should fix it?', items: agents.map((agent) => ({ label: agent.name, icon: agent.icon, detail: agent.title, run: () => void does('fix', async () => { if (await fix(agent.id)) chat(agent.id) }) })) })}>{busy === 'fix' ? 'Sending…' : bad ? `Let an agent fix ${bad === 1 ? 'the failed check' : 'the failed checks'}` : 'Give the comments to an agent'}</Key>}
      </div>
    </>
  }
  const wanted = title ?? (last || now.branch.replace(/^.*\//, '').replace(/[-_]+/g, ' ').replace(/^\w/, (letter) => letter.toUpperCase()))
  return <>
    <h2>Pull request</h2>
    <form className="ship-new" onSubmit={(event) => { event.preventDefault(); void does('pull', async () => { if (await openPull(wanted, body, draft)) await onNew() }) }}>
      <input className="field small" value={wanted} maxLength={200} aria-label="Title of the pull request" onChange={(event) => setTitle(event.target.value)} />
      <textarea className="field area" rows={3} value={body} maxLength={20000} placeholder="What should people know before they look at it?" aria-label="Text of the pull request" onChange={(event) => setBody(event.target.value)} />
      <div className="right" data-on={draft}><span>Not ready yet, only a draft</span><Toggle on={draft} label="Only a draft" onChange={setDraft} /></div>
      <div className="ship-keys"><Key icon="out" type="submit" disabled={!!busy || !wanted.trim()}>{busy === 'pull' ? 'Opening…' : `Open it into ${now.main || 'the main branch'}`}</Key>{now.files.length > 0 && <small className="soft">Only what is committed goes into it.</small>}</div>
    </form>
  </>
}
/** The row in the list of changes that leads here. */
export function ShipRow({ now, on, onOpen }: { now: Harbor; on: boolean; onOpen: () => void }) {
  const about = now.files.length ? `${many(now.files.length, 'file')} not committed` : now.ahead ? `${many(now.ahead, 'commit')} not pushed` : 'Everything is committed'
  return <button type="button" className="chat ship-row" aria-pressed={on} onClick={onOpen}><Icon name="branch" size={20} /><span><b>Commit and push</b><small>{about}</small></span></button>
}
