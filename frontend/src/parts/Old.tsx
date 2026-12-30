/** Offers the chats people already had in this folder, so that they can go on in here. */
import { useEffect, useState } from 'react'
import { ago, at } from '../clock'
import { foundOf } from '../crew'
import { Icon } from '../icons'
import { bringOld, oldChats, whose, type OldChat } from '../live/old'
import { useStore } from '../store'
import { Logo } from './Loading'
import { Info, Key } from './Ui'

/** So many are chosen at first. More of them at once is rarely what somebody wants. */
const FIRST = 8
const LATER = 'harnex-old-later'
const later = (): string[] => { try { return JSON.parse(localStorage.getItem(LATER) ?? '[]') as string[] } catch { return [] } }

export function Old() {
  const project = useStore((state) => state.project)
  const [chats, setChats] = useState<OldChat[]>([])
  const [open, setOpen] = useState(false)
  const [picked, setPicked] = useState<string[]>([])
  const [busy, setBusy] = useState(false)
  useEffect(() => {
    let on = true
    setChats([])
    void oldChats().then((found) => { if (on) { setChats(found); setPicked(found.slice(0, FIRST).map(({ id }) => id)); setOpen(!later().includes(project)) } })
    return () => { on = false }
  }, [project])
  if (!chats.length) return null
  const put = () => { setOpen(false); try { localStorage.setItem(LATER, JSON.stringify([...later().filter((id) => id !== project), project].slice(-200))) } catch { /* It is offered again then. */ } }
  const many = chats.length === 1 ? 'a chat' : `${chats.length} chats`
  if (!open) return <button type="button" className="others-add old-more" onClick={() => setOpen(true)}><Icon name="clock" size={17} />Import old chats<small>{chats.length}</small></button>
  const all = picked.length === chats.length
  const bring = async () => { setBusy(true); put(); setOpen(true); await bringOld(chats.filter(({ id }) => picked.includes(id))); setBusy(false) }
  return (
    <section className="old" aria-label="Old chats">
      <header><span><b>You have {many} with {whose(chats)} in this folder<Info>Import them and go on where you stopped. They work right in your folder, as before.</Info></b></span>
        {chats.length > 1 && <button type="button" className="text-key" onClick={() => setPicked(all ? [] : chats.map(({ id }) => id))}>{all ? 'None' : 'All'}</button>}</header>
      <ul>{chats.map(({ app, id, title, at: when }) => { const on = picked.includes(id); return (
        <li key={id}><button type="button" role="checkbox" aria-checked={on} onClick={() => setPicked((now) => (on ? now.filter((each) => each !== id) : [...now, id]))}><Icon name={foundOf(app)?.icon ?? 'cpu'} size={20} /><b title={title}>{title}</b><small>{ago(at(when))}</small><i>{on && <Icon name="check" size={13} />}</i></button></li>
      ) })}</ul>
      <div className="keys"><Key main disabled={busy || !picked.length} onClick={() => void bring()}>{busy ? <><Logo size={17} />Importing</> : `Import ${picked.length || ''}`}</Key><Key disabled={busy} onClick={put}>Not now</Key></div>
    </section>
  )
}
