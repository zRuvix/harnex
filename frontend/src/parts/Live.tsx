/** The page an agent has open, live. It is the same on the page of the browser and on the canvas. */
import { useEffect, useRef, useState } from 'react'
import { Icon } from '../icons'
import { link, socket } from '../live/link'
import { Loading } from './Loading'
import { nameOf, type Doing, type Tab } from '../store'

const W = 1280
const H = 800
const HELD = new Set(['Shift', 'Enter', 'Tab', 'Backspace', 'Delete', 'Escape', 'ArrowUp', 'ArrowDown', 'ArrowLeft', 'ArrowRight', 'PageUp', 'PageDown', 'Home', 'End'])

export function Live({ tab }: { tab: Tab }) {
  const { id, owner, taken, holds, busy, doing } = tab
  return <>
    {link.on ? <View id={id} name={nameOf(owner)} taken={taken} holds={taken && !!holds} /> : <Shot tab={tab} />}
    {busy && !taken && doing && <Pointer doing={doing} name={nameOf(owner)} />}
  </>
}

/** Where the agent is on the page. A ring runs out from it with every press. */
function Pointer({ doing, name }: { doing: Doing; name: string }) {
  const { what, x, y, count } = doing
  // In parts of the page, so that it only has to be moved and never laid out.
  return <span className="browser-point" style={{ transform: `translate(${(x / W) * 100}%, ${(y / H) * 100}%)` }}><span>{/press|key|type|pick/.test(what) && <i key={count} />}<Icon name="pointer" size={24} /><b>{name}</b></span></span>
}

/** The page itself, picture by picture. */
function View({ id, name, taken, holds }: { id: string; name: string; taken: boolean; holds: boolean }) {
  const canvas = useRef<HTMLCanvasElement>(null)
  const line = useRef<WebSocket | null>(null)
  const [there, setThere] = useState(false)
  useEffect(() => {
    let over = false
    let again = 0
    const open = () => {
      const live = socket(`/live/${encodeURIComponent(id)}`)
      live.binaryType = 'blob'
      line.current = live
      let busy = false
      let next: Blob | null = null
      const draw = async (blob: Blob) => {
        if (busy) { next = blob; return }
        busy = true
        try {
          const picture = await createImageBitmap(blob)
          const element = canvas.current
          if (element) { if (element.width !== picture.width || element.height !== picture.height) { element.width = picture.width; element.height = picture.height } element.getContext('2d')!.drawImage(picture, 0, 0); setThere(true) }
          picture.close()
        } catch { /* Half a picture. The next one is whole. */ }
        busy = false
        if (next) { const blob = next; next = null; void draw(blob) }
      }
      live.onmessage = ({ data }) => void draw(data as Blob)
      live.onclose = () => { if (!over) again = window.setTimeout(open, 1200) }
    }
    open()
    return () => { over = true; clearTimeout(again); line.current?.close() }
  }, [id])
  const send = (what: object) => { if (taken && line.current?.readyState === 1) line.current.send(JSON.stringify(what)) }
  const place = (event: { clientX: number; clientY: number }) => { const box = canvas.current!.getBoundingClientRect(); return { x: Math.round(((event.clientX - box.left) / box.width) * W), y: Math.round(((event.clientY - box.top) / box.height) * H) } }
  // Of many moves in a row only some are sent, and always the last one.
  const move = useRef<{ at: number; wait?: number; say?: { do: 'move'; x: number; y: number; held: number } | { do: 'look'; dx: number; dy: number; held: number } }>({ at: 0 })
  const moves = () => { const { say, wait } = move.current; clearTimeout(wait); if (say) send(say); move.current = { at: performance.now() } }
  // Presses that follow each other quickly count, so that a word can be picked with two of them.
  const last = useRef({ at: 0, x: 0, y: 0, button: 0, count: 0 })
  const keys = useRef(new Set<string>())
  /** Keys that are down come up, or the page would think that they are held for good. */
  const letGo = () => { for (const key of keys.current) send({ do: 'held', key, down: false }); keys.current.clear() }
  const BUTTON = [0, 2, 1]
  // A game gets the mouse the way it would in any browser: how far it goes, and not where it is.
  const [locked, setLocked] = useState(false)
  const spot = useRef({ x: W / 2, y: H / 2 })
  // Without a press just before, the window does not give it. Then the next press asks again.
  const lock = () => { void Promise.resolve(canvas.current?.requestPointerLock()).catch(() => {}) }
  useEffect(() => {
    if (!holds) return
    let had = false
    const change = () => {
      const has = document.pointerLockElement === canvas.current
      setLocked(has)
      moves()
      // The person pressed Esc, so the game hears that it lost the mouse.
      if (had && !has) { letGo(); send({ do: 'free' }) }
      had = has
    }
    document.addEventListener('pointerlockchange', change)
    lock()
    return () => { document.removeEventListener('pointerlockchange', change); setLocked(false); if (document.pointerLockElement === canvas.current) document.exitPointerLock() }
  }, [holds])
  useEffect(() => {
    const element = canvas.current!
    const onWheel = (event: WheelEvent) => { if (!taken) return; event.preventDefault(); send({ do: 'wheel', ...place(event), dx: event.deltaX, dy: event.deltaY }) }
    element.addEventListener('wheel', onWheel, { passive: false })
    if (taken) element.focus()
    return () => { clearTimeout(move.current.wait); letGo(); element.removeEventListener('wheel', onWheel) }
  }, [taken])
  return (
    <>
      <canvas ref={canvas} width={W} height={H} tabIndex={taken ? 0 : -1} aria-label={`What ${name} sees`} onBlur={letGo} onContextMenu={(event) => { if (taken) { event.preventDefault(); event.stopPropagation() } }}
        onPointerDown={(event) => {
          if (!taken || event.button > 2) return
          event.preventDefault()
          event.currentTarget.focus()
          event.currentTarget.setPointerCapture(event.pointerId)
          moves()
          if (holds && !locked) lock()
          const { x, y } = locked ? spot.current : place(event)
          spot.current = { x, y }
          const { at, count, ...old } = last.current
          const again = event.timeStamp - at < 400 && old.button === event.button && Math.abs(old.x - x) < 6 && Math.abs(old.y - y) < 6
          last.current = { at: event.timeStamp, x, y, button: event.button, count: again ? (count % 3) + 1 : 1 }
          send({ do: 'down', x, y, button: BUTTON[event.button], count: last.current.count })
        }}
        onPointerUp={(event) => { moves(); if (event.button <= 2) send({ do: 'up', ...(locked ? spot.current : place(event)), button: BUTTON[event.button], count: last.current.count }) }}
        onPointerMove={(event) => {
          const held = event.buttons & 7
          const before = move.current.say
          move.current.say = locked ? { do: 'look', dx: event.movementX + (before?.do === 'look' ? before.dx : 0), dy: event.movementY + (before?.do === 'look' ? before.dy : 0), held } : { do: 'move', ...place(event), held }
          if (performance.now() - move.current.at > 15) moves(); else move.current.wait ??= window.setTimeout(moves, 15)
        }}
        onPaste={(event) => { const text = event.clipboardData.getData('text'); if (text) send({ do: 'text', text }) }}
        onKeyDown={(event) => {
          if (!taken || event.nativeEvent.isComposing) return
          if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === 'v') return
          event.stopPropagation()
          event.preventDefault()
          // Held down, a key says so again and again. A game would jump or duck each time.
          if (locked && event.repeat) return
          if (locked && (event.key === 'Control' || event.key === 'Alt')) { keys.current.add(event.key); send({ do: 'held', key: event.key, down: true }); return }
          const alone = locked || (!event.ctrlKey && !event.metaKey && !event.altKey)
          // These go down and come up like on a keyboard, for games and the like.
          if (alone && (/^[a-z0-9 ]$/i.test(event.key) || HELD.has(event.key)) && !(event.shiftKey && HELD.has(event.key) && event.key !== 'Shift')) { keys.current.add(event.key); send({ do: 'held', key: event.key, down: true }) }
          else if (event.key.length === 1 && alone) send({ do: 'text', text: event.key })
          else if (!['Shift', 'Control', 'Alt', 'Meta', 'CapsLock'].includes(event.key)) send({ do: 'key', key: `${event.ctrlKey || event.metaKey ? 'Control+' : ''}${event.altKey ? 'Alt+' : ''}${event.shiftKey && event.key.length > 1 ? 'Shift+' : ''}${event.key}` })
        }}
        onKeyUp={(event) => {
          if (!taken) return
          // With Shift let go first, a letter comes up as another one than went down.
          for (const key of keys.current) if (key.toLowerCase() === event.key.toLowerCase()) { keys.current.delete(key); send({ do: 'held', key, down: false }) }
        }} />
      {holds && <p key={String(locked)} className="browser-hold">{locked ? <>The page has your mouse. <kbd>Esc</kbd> gives it back</> : 'Press the page to play'}</p>}
      {!there && <Loading className="browser-wait">Waiting for the first picture</Loading>}
    </>
  )
}

/** The sample has drawn pages. */
const Shot = ({ tab }: { tab: Tab }) => (tab.shot ? <img src={tab.shot} alt={tab.title} draggable={false} /> : <p className="browser-wait">This is a sample, so no real page opens here.</p>)
