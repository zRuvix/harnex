/** The page an agent has open, live. It is the same on the page of the browser and on the canvas. */
import { useEffect, useRef, useState } from 'react'
import type { Id } from '../crew'
import { Icon } from '../icons'
import { link, socket } from '../live/link'
import { nameOf, type Doing, type Tab } from '../store'

const W = 1280
const H = 800

export function Live({ tab }: { tab: Tab }) {
  const { owner, taken, busy, doing } = tab
  return <>
    {link.on ? <View owner={owner} taken={taken} /> : <Shot tab={tab} />}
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
function View({ owner, taken }: { owner: Id; taken: boolean }) {
  const canvas = useRef<HTMLCanvasElement>(null)
  const line = useRef<WebSocket | null>(null)
  const [there, setThere] = useState(false)
  useEffect(() => {
    let over = false
    let again = 0
    const open = () => {
      const live = socket(`/live/${owner}`)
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
  }, [owner])
  const send = (what: object) => { if (taken && line.current?.readyState === 1) line.current.send(JSON.stringify(what)) }
  const place = (event: { clientX: number; clientY: number }) => { const box = canvas.current!.getBoundingClientRect(); return { x: Math.round(((event.clientX - box.left) / box.width) * W), y: Math.round(((event.clientY - box.top) / box.height) * H) } }
  const moved = useRef(0)
  useEffect(() => {
    const element = canvas.current!
    const onWheel = (event: WheelEvent) => { if (!taken) return; event.preventDefault(); send({ do: 'wheel', ...place(event), dx: event.deltaX, dy: event.deltaY }) }
    element.addEventListener('wheel', onWheel, { passive: false })
    if (taken) element.focus()
    return () => element.removeEventListener('wheel', onWheel)
  }, [taken])
  return (
    <>
      <canvas ref={canvas} width={W} height={H} tabIndex={taken ? 0 : -1} aria-label={`What ${nameOf(owner)} sees`}
        onPointerDown={(event) => { if (!taken || event.button) return; event.currentTarget.focus(); event.currentTarget.setPointerCapture(event.pointerId); send({ do: 'down', ...place(event) }) }}
        onPointerUp={(event) => { if (!event.button) send({ do: 'up', ...place(event) }) }}
        onPointerMove={(event) => { if (event.timeStamp - moved.current > 30) { moved.current = event.timeStamp; send({ do: 'move', ...place(event) }) } }}
        onPaste={(event) => { const text = event.clipboardData.getData('text'); if (text) send({ do: 'text', text }) }}
        onKeyDown={(event) => {
          if (!taken || event.nativeEvent.isComposing) return
          if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === 'v') return
          event.stopPropagation()
          event.preventDefault()
          if (event.key.length === 1 && !event.ctrlKey && !event.metaKey && !event.altKey) send({ do: 'text', text: event.key })
          else if (!['Shift', 'Control', 'Alt', 'Meta', 'CapsLock'].includes(event.key)) send({ do: 'key', key: `${event.ctrlKey || event.metaKey ? 'Control+' : ''}${event.altKey ? 'Alt+' : ''}${event.shiftKey && event.key.length > 1 ? 'Shift+' : ''}${event.key}` })
        }} />
      {!there && <p className="browser-wait">Waiting for the first picture</p>}
    </>
  )
}

/** The sample has drawn pages. */
const Shot = ({ tab }: { tab: Tab }) => (tab.shot ? <img src={tab.shot} alt={tab.title} draggable={false} /> : <p className="browser-wait">This is a sample, so no real page opens here.</p>)
