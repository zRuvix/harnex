/** The servers of the person: a VPS or any other computer that can be reached over SSH. */
import { useEffect, useState } from 'react'
import { addressOf, checkServer, dropServer, saveServer, serverTerm, type Checked, type NewServer, type Server } from '../data/servers'
import { Icon } from '../icons'
import { Key } from '../parts/Ui'
import { useStore } from '../store'
import { Row } from './Programs'

export function Servers() {
  const servers = useStore((state) => state.servers)
  const [open, setOpen] = useState<string | null>(servers.length ? null : 'new')
  return <>
    <h1>Servers</h1>
    <p className="soft setting-text">Add a VPS, and agents can build, test and run things on it. They still change files here, and you look over the changes as always. What changed goes to the server just before a command runs.</p>
    {servers.length > 0 && <ul className="endpoints">{servers.map((each) => <li key={each.id} data-open={open === each.id}>
      <button type="button" className="program" aria-expanded={open === each.id} onClick={() => setOpen(open === each.id ? null : each.id)}><Icon name="server" size={24} /><b>{each.name}<code>{addressOf(each)}</code></b><Icon name="down" size={13} /></button>
      {open === each.id && <Form key={JSON.stringify(each)} old={each} onDone={() => setOpen(null)} />}
    </li>)}</ul>}
    {open === 'new' ? <Form onDone={servers.length ? () => setOpen(null) : undefined} onSaved={setOpen} /> : <div className="keys server-add"><Key icon="plus" main={!servers.length} onClick={() => setOpen('new')}>Add a server</Key></div>}
    <p className="soft setting-text">Choose which chat uses a server when you start it, or beside the chat. Harnex signs in with your SSH keys and never sees a password.</p>
  </>
}

function Form({ old, onDone, onSaved }: { old?: Server; onDone?: () => void; onSaved?: (id: string) => void }) {
  const [now, setNow] = useState<NewServer>(old ?? { name: '', host: '', user: '', port: 0, key: '', folder: '' })
  const [more, setMore] = useState(!!old && (!!old.key || old.folder !== 'harnex'))
  const [busy, setBusy] = useState(false)
  const [seen, setSeen] = useState<Checked | null>(null)
  const [sure, setSure] = useState(false)
  /** The terminal in which the person sets something right. When it is gone, it is looked at again. */
  const [wait, setWait] = useState<string | null>(null)
  const runs = useStore((state) => !!wait && state.terms.some(({ id, ended }) => id === wait && ended === null))
  const change = (part: Partial<NewServer>) => { setNow((all) => ({ ...all, ...part })); setSeen(null) }
  const field = (key: 'name' | 'host' | 'user' | 'key' | 'folder', label: string, placeholder: string) => <input className="field small" value={now[key]} aria-label={label} placeholder={placeholder} spellCheck={false} autoComplete="off" onChange={(event) => change({ [key]: event.target.value })} />
  const look = async (what: NewServer) => { setBusy(true); const found = await checkServer(what); setSeen(found); setBusy(false) }
  const save = async () => {
    setBusy(true)
    const id = await saveServer(old?.id ?? null, now)
    setBusy(false)
    // It shows in the list as it was saved, and says there how it is.
    if (id && !old) onSaved?.(id)
  }
  useEffect(() => { if (old) void look(old) }, []) // once, when it is opened
  useEffect(() => { if (wait && !runs) { setWait(null); void look(now) } }, [wait, runs])
  const mend = async (key: boolean) => { const term = await serverTerm(old!.id, key); if (term) setWait(term.id) }
  const same = !!old && (Object.keys(now) as (keyof NewServer)[]).every((key) => now[key] === old[key])
  return (
    <form className="endpoint" onSubmit={(event) => { event.preventDefault(); if (now.host.trim() && !busy) void save() }}>
      <Row name="Address" about="Like 203.0.113.7, root@vps.example.com, or a name from your SSH settings">{field('host', 'Address', 'vps.example.com')}</Row>
      <Row name="User">{field('user', 'User', 'As in your SSH settings')}</Row>
      <Row name="Name">{field('name', 'Name', now.host.split('@').at(-1) || 'What you call it')}</Row>
      {more ? <>
        <Row name="Port"><input className="field small" inputMode="numeric" value={now.port || ''} aria-label="Port" placeholder="22" onChange={(event) => change({ port: Math.min(65535, Number(event.target.value.replace(/\D/g, ''))) })} /></Row>
        <Row name="Key file" about="Only when SSH does not find it by itself">{field('key', 'Key file', 'The usual ones')}</Row>
        <Row name="Folder" about="Each agent works in a folder of its own below this one">{field('folder', 'Folder', 'harnex')}</Row>
      </> : <p><button type="button" className="text-key" onClick={() => setMore(true)}>Port, key and folder</button></p>}
      {old && (busy ? <p className="server-says" role="status"><i className="light" data-state="wait" />Looking at it</p> : seen && <div className="server-says" role="status"><i className="light" data-state={seen.ok ? 'ready' : 'broken'} />{seen.ok ? <span>It lets Harnex in. {[seen.system, seen.cores && `${seen.cores} ${seen.cores === 1 ? 'core' : 'cores'}`, seen.has?.filter((each) => each !== 'tar').join(', ')].filter(Boolean).join(', ')}</span> : <span>{seen.why}{seen.fix === 'key' && ' Put your key there once. You type the password into a terminal, and it is not needed again.'}</span>}</div>)}
      <div className="keys">
        {!same && <Key type="submit" main icon="check" disabled={!now.host.trim() || busy}>{old ? 'Save' : 'Add it'}</Key>}
        {old && same && <>
          {seen?.fix === 'key' && <Key main icon="key" onClick={() => void mend(true)}>Put my key there</Key>}
          <Key icon="terminal" main={seen?.fix === 'know'} onClick={() => void mend(false)}>Open a terminal</Key>
          <Key icon="reload" disabled={busy} onClick={() => void look(now)}>Look again</Key>
          {sure ? <Key warn icon="trash" onClick={() => void dropServer(old.id)}>Yes, take it out</Key> : <Key icon="trash" onClick={() => setSure(true)}>Take it out</Key>}
        </>}
        {onDone && <Key onClick={onDone}>{old ? 'Close' : 'Not now'}</Key>}
      </div>
    </form>
  )
}
