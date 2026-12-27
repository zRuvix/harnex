import { useEffect, useLayoutEffect, useRef, useState, type PointerEvent, type MouseEvent } from 'react'
import { YOU, type Id } from '../crew'
import { putFile } from '../actions'
import { addFiles } from '../shelf'
import { go } from '../desk'
import { addNote, newTask, connect, copy, cut, everything, fold, hold, listen, loosen, lock, nudge, onGrid, pick, remove, tidy } from '../actions'
import { Icon } from '../icons'
import { agentItems, canvasItems, nodeItems, taskItems, wireItems, write } from '../menus'
import { agentOf, changeNode, get, mark, nodeOf, redo, set, undo, unmark, useStore, type Node } from '../store'
import { assign, pass, share } from '../story'
import { board } from './board'
import { GRID, camera, fit, look, onCamera, pan, toWorld, zoomAt, zoomTo } from './camera'
import { NodeView } from './NodeView'
import { ownerOf } from './pages'
import { port, type Side } from './ways'

type Drag =
  | { kind: 'pan' }
  | { kind: 'move'; from: Map<Id, Node>; x: number; y: number; moved: boolean; only: Id | null; id: Id }
  | { kind: 'box'; x: number; y: number; had: Id[] }
  | { kind: 'wire'; id: Id; side: Side; moved: boolean }
  | { kind: 'size'; id: Id; x: number; y: number; node: Node; moved: boolean }
  | { kind: 'row'; task: number; title: string; x: number; y: number; moved: boolean }
  | { kind: 'press'; wire: string | null; x: number; y: number }

/** Set while somebody drags a task out of the list beside the canvas, so that it can be dropped here. */
export const area = { element: null as HTMLElement | null }

export const nodeAt = (x: number, y: number) => document.elementFromPoint(x, y)?.closest<HTMLElement>('[data-node]')?.dataset.node ?? null

/** Where a dragged task would land: on an agent, on the free canvas, or nowhere. */
export function dropTask(id: number, x: number, y: number) {
  const task = get().tasks.find((each) => each.id === id)
  if (!task) return
  const over = nodeAt(x, y)
  if (over && agentOf(over)) { if (over !== task.owner) (task.owner ? pass : assign)(id, over); return }
  const rect = area.element!.getBoundingClientRect()
  const inside = x > rect.left && x < rect.right && y > rect.top && y < rect.bottom && !document.elementFromPoint(x, y)?.closest('[data-ui]')
  if (inside && !over && task.owner && task.done < 1) { const at = toWorld(x - rect.left, y - rect.top); loosen(id, { x: at.x - 40, y: at.y - 24 }) }
}

export function Canvas() {
  const root = useRef<HTMLDivElement>(null)
  const canvas = useRef<HTMLCanvasElement>(null)
  const light = useRef<HTMLCanvasElement>(null)
  const above = useRef<HTMLCanvasElement>(null)
  const world = useRef<HTMLDivElement>(null)
  const drag = useRef<Drag | null>(null)
  const fingers = useRef(new Map<number, { x: number; y: number }>())
  const long = useRef(0)
  const space = useRef(false)
  const last = useRef({ x: 0, y: 0, alt: false })
  const [box, setBox] = useState<{ x: number; y: number; w: number; h: number } | null>(null)
  const nodes = useStore((state) => state.nodes)
  const tool = useStore((state) => state.tool)
  const carry = useStore((state) => state.carry)

  useLayoutEffect(() => {
    const element = root.current!
    area.element = element
    const stop = board.mount(canvas.current!, light.current!, above.current!)
    let wasFar = false
    let rest = 0
    const place = () => {
      const { x, y, z } = camera
      const { style } = world.current!
      style.transform = `translate(${x}px, ${y}px) scale(${z})`
      const far = z < 0.5
      if (far !== wasFar) { wasFar = far; world.current!.toggleAttribute('data-far', far) }
      // While it moves it is one picture that is pushed around. At rest it is drawn sharp again.
      if (!rest) style.willChange = 'transform'
      clearTimeout(rest)
      rest = window.setTimeout(() => { rest = 0; style.willChange = '' }, 180)
    }
    const off = onCamera(place)
    let first = true
    const watch = new ResizeObserver(() => {
      board.resize(element.clientWidth, element.clientHeight)
      if (first && element.clientWidth) { first = false; fit(get().nodes, 1, true) }
    })
    watch.observe(element)
    // React listens passively, and then the page would zoom as well.
    const onWheel = (event: WheelEvent) => {
      if ((event.target as Element).closest('[data-ui], textarea:focus')) return
      event.preventDefault()
      const rect = element.getBoundingClientRect()
      const unit = event.deltaMode === 1 ? 18 : 1
      if (event.ctrlKey || event.metaKey || get().wheelZoom) zoomAt(event.clientX - rect.left, event.clientY - rect.top, camera.z * Math.exp(-Math.max(-60, Math.min(60, event.deltaY * unit)) * (event.ctrlKey && Math.abs(event.deltaY) < 30 ? 0.012 : 0.0036)))
      else if (event.shiftKey && !event.deltaX) pan(-event.deltaY * unit, 0)
      else pan(-event.deltaX * unit, -event.deltaY * unit)
    }
    element.addEventListener('wheel', onWheel, { passive: false })
    place()
    return () => { stop(); off(); watch.disconnect(); element.removeEventListener('wheel', onWheel) }
  }, [])

  useKeys(space, last, root)

  const local = (event: { clientX: number; clientY: number }) => { const rect = root.current!.getBoundingClientRect(); return { x: event.clientX - rect.left, y: event.clientY - rect.top } }
  const inWorld = (event: { clientX: number; clientY: number }) => { const { x, y } = local(event); return toWorld(x, y) }

  const openMenu = (target: Element, clientX: number, clientY: number) => {
    const at = inWorld({ clientX, clientY })
    const row = target.closest<HTMLElement>('[data-row]')
    const node = target.closest<HTMLElement>('[data-node]')?.dataset.node
    if (row) { set({ menu: { x: clientX, y: clientY, ...taskItems(Number(row.dataset.row)) } }); return }
    if (node) {
      if (!get().picked.includes(node)) pick([node])
      set({ menu: { x: clientX, y: clientY, ...nodeItems(node) } })
      return
    }
    const wire = board.wireAt(at.x, at.y)
    if (wire) { set({ wire: wire.id, picked: [], menu: { x: clientX, y: clientY, ...wireItems(wire.id) } }); return }
    set({ picked: [], wire: null, menu: { x: clientX, y: clientY, items: canvasItems(at) } })
  }

  // Moves on by itself while something is held at the edge.
  const edge = useRef(0)
  const atEdge = () => {
    edge.current = requestAnimationFrame(atEdge)
    const now = drag.current
    if (!now || now.kind === 'pan' || now.kind === 'press' || !('moved' in now ? now.moved : true)) return
    const { x, y } = last.current
    const near = (at: number, size: number) => (at < 28 ? 28 - at : at > size - 28 ? size - 28 - at : 0) * 0.35
    const dx = near(x, camera.width)
    const dy = near(y, camera.height)
    if (dx || dy) { pan(Math.max(-14, Math.min(14, dx)), Math.max(-14, Math.min(14, dy))); step() }
  }

  /** Applies where the pointer is to what is being dragged. */
  const step = () => {
    const now = drag.current
    if (!now) return
    const at = toWorld(last.current.x, last.current.y)
    const rect = root.current!.getBoundingClientRect()
    if (now.kind === 'move') {
      const dx = at.x - now.x
      const dy = at.y - now.y
      if (!now.moved) { if (Math.hypot(dx, dy) * camera.z < 4) return; now.moved = true; mark() }
      // The one under the pointer goes to the dots, the others keep their place beside it.
      const lead = now.from.get(now.id)!
      const free = last.current.alt || !get().snap
      const mx = (free ? Math.round(lead.x + dx) : onGrid(lead.x + dx)) - lead.x
      const my = (free ? Math.round(lead.y + dy) : onGrid(lead.y + dy)) - lead.y
      set(({ nodes }) => ({ nodes: nodes.map((node) => { const old = now.from.get(node.id); return old ? { ...node, x: old.x + mx, y: old.y + my } : node }) }))
      if (now.only?.startsWith('task-') || now.only?.startsWith('file-')) {
        const over = under(at.x, at.y, now.only)
        if (over !== get().over) set({ over })
      }
    }
    if (now.kind === 'box') {
      const x = Math.min(now.x, at.x)
      const y = Math.min(now.y, at.y)
      const w = Math.abs(at.x - now.x)
      const h = Math.abs(at.y - now.y)
      setBox({ x, y, w, h })
      const hit = get().nodes.filter((node) => node.x < x + w && node.x + node.w > x && node.y < y + h && node.y + node.h > y).map(({ id }) => id)
      const all = [...new Set([...now.had, ...hit])]
      if (all.length !== get().picked.length || all.some((id) => !get().picked.includes(id))) set({ picked: all, wire: null })
    }
    if (now.kind === 'wire' && board.pulling) {
      now.moved ||= Math.hypot(at.x - board.pulling.from.x, at.y - board.pulling.from.y) * camera.z > 8
      const over = under(at.x, at.y, now.id)
      board.pulling = { ...board.pulling, to: at, over }
      board.stir()
      if (over !== get().over) set({ over })
    }
    if (now.kind === 'size') {
      if (!now.moved) { now.moved = true; mark() }
      const free = last.current.alt || !get().snap
      const w = now.node.w + at.x - now.x
      const more = now.node.more + at.y - now.y
      // A page keeps its shape, so only its width counts.
      if (now.node.kind === 'page') changeNode(now.id, { w: Math.max(336, Math.min(1296, free ? Math.round(w) : Math.round(w / GRID) * GRID)) })
      else changeNode(now.id, { w: Math.max(192, Math.min(720, free ? Math.round(w) : Math.round(w / GRID) * GRID)), more: Math.max(0, Math.min(480, free ? Math.round(more) : Math.round(more / GRID) * GRID)) })
    }
    if (now.kind === 'row') {
      now.moved ||= Math.hypot(last.current.x - now.x, last.current.y - now.y) > 5
      if (now.moved) { const over = under(at.x, at.y, ''); set({ carry: { id: now.task, title: now.title, x: last.current.x + rect.left, y: last.current.y + rect.top, over }, over }) }
    }
  }

  const under = (x: number, y: number, not: Id) => get().nodes.findLast((node) => node.id !== not && node.kind === 'agent' && x > node.x - 8 && x < node.x + node.w + 8 && y > node.y - 8 && y < node.y + node.h + 8)?.id ?? null

  const onDown = (event: PointerEvent<HTMLDivElement>) => {
    const target = event.target as Element
    if (target.closest('[data-ui]')) return
    const at = local(event)
    fingers.current.set(event.pointerId, at)
    last.current = { ...at, alt: event.altKey }
    if (fingers.current.size === 2) { stopDrag(true); drag.current = null; clearTimeout(long.current); return }
    if (event.button === 2) return
    if (target.closest('button, input, textarea') && event.button === 0) return
    ;(document.activeElement as HTMLElement | null)?.blur()
    root.current!.setPointerCapture(event.pointerId)
    cancelAnimationFrame(edge.current)
    edge.current = requestAnimationFrame(atEdge)
    if (event.pointerType === 'touch') {
      clearTimeout(long.current)
      long.current = window.setTimeout(() => { stopDrag(true); drag.current = null; fingers.current.clear(); openMenu(target, event.clientX, event.clientY) }, 480)
    }
    if (event.button === 1 || space.current || get().tool === 'hand') { event.preventDefault(); drag.current = { kind: 'pan' }; root.current!.dataset.panning = ''; return }

    const point = toWorld(at.x, at.y)
    const id = target.closest<HTMLElement>('[data-node]')?.dataset.node
    if (id) {
      const node = nodeOf(id)!
      const side = target.closest<HTMLElement>('[data-port]')?.dataset.port as Side | undefined
      if (side) { drag.current = { kind: 'wire', id, side, moved: false }; board.pulling = { from: port(node, side), side, to: point, over: null, color: agentOf(id)?.color ?? '#ffffff' }; return }
      const row = target.closest<HTMLElement>('[data-row]')
      if (row && row.dataset.done !== 'true') { drag.current = { kind: 'row', task: Number(row.dataset.row), title: row.querySelector('span')!.textContent!, ...at, moved: false }; return }
      const { picked } = get()
      const adds = event.shiftKey || event.ctrlKey || event.metaKey
      if (adds) { pick(picked.includes(id) ? picked.filter((each) => each !== id) : [...picked, id]); return }
      if (!picked.includes(id)) pick([id])
      if (target.closest('[data-size]')) { drag.current = { kind: 'size', id, ...point, node, moved: false }; return }
      if (node.locked) return
      const from = new Map(get().nodes.filter((each) => get().picked.includes(each.id) && !each.locked).map((each) => [each.id, each]))
      drag.current = { kind: 'move', from, ...point, moved: false, only: picked.includes(id) && picked.length > 1 ? null : id, id }
      return
    }
    const wire = board.wireAt(point.x, point.y)
    if (wire) { drag.current = { kind: 'press', wire: wire.id, ...point }; return }
    // A finger moves the canvas. A mouse draws a box.
    if (event.pointerType === 'touch') { drag.current = { kind: 'pan' }; return }
    drag.current = { kind: 'box', ...point, had: event.shiftKey ? get().picked : [] }
    if (!event.shiftKey) set({ picked: [], wire: null, pair: null })
  }

  const onMove = (event: PointerEvent<HTMLDivElement>) => {
    const at = local(event)
    const before = fingers.current.get(event.pointerId)
    if (fingers.current.size === 2 && before) {
      const [other] = [...fingers.current].filter(([id]) => id !== event.pointerId).map(([, point]) => point)
      const old = Math.hypot(before.x - other.x, before.y - other.y)
      const now = Math.hypot(at.x - other.x, at.y - other.y)
      pan((at.x - before.x) / 2, (at.y - before.y) / 2)
      if (old > 10) zoomAt((at.x + other.x) / 2, (at.y + other.y) / 2, camera.z * (now / old))
      fingers.current.set(event.pointerId, at)
      return
    }
    if (before) {
      if (Math.hypot(at.x - before.x, at.y - before.y) > 6 || drag.current?.kind === 'pan') clearTimeout(event.pointerType === 'touch' && Math.hypot(at.x - before.x, at.y - before.y) < 6 ? 0 : long.current)
      if (drag.current?.kind === 'pan') { pan(at.x - before.x, at.y - before.y); fingers.current.set(event.pointerId, at); return }
      last.current = { ...at, alt: event.altKey }
      const now = drag.current
      if (now?.kind === 'press') {
        // Somebody who goes on moving did not mean the wire.
        if (Math.hypot(at.x - before.x, at.y - before.y) < 6) return
        drag.current = event.pointerType === 'touch' ? { kind: 'pan' } : { kind: 'box', x: now.x, y: now.y, had: event.shiftKey ? get().picked : [] }
      }
      step()
      return
    }
    last.current = { ...at, alt: event.altKey }
    const free = !(event.target as Element).closest('[data-node], [data-ui]')
    const point = toWorld(at.x, at.y)
    const hover = free ? board.wireAt(point.x, point.y)?.id ?? null : null
    if (hover !== board.hover) { board.hover = hover; board.stir(); root.current!.toggleAttribute('data-wire', !!hover) }
  }

  /** Lets go. With `quiet` nothing comes of it. */
  const stopDrag = (quiet = false, event?: PointerEvent) => {
    const now = drag.current
    cancelAnimationFrame(edge.current)
    delete root.current!.dataset.panning
    setBox(null)
    if (!now) return
    const over = get().over
    if (now.kind === 'wire') {
      const pulling = board.pulling
      board.pulling = null
      board.stir()
      if (!quiet && pulling && now.moved) {
        if (over) connect(now.id, over)
        // Let go over nothing: what should be there?
        else if (event) set({ menu: { x: event.clientX, y: event.clientY, title: 'Connect here', items: agentItems({ x: pulling.to.x, y: pulling.to.y - 60 }, now.id) } })
      }
    }
    if (now.kind === 'move' && now.moved) {
      if (quiet) { set(({ nodes }) => ({ nodes: nodes.map((node) => now.from.get(node.id) ?? node) })); unmark() }
      else if (over && now.only?.startsWith('task-')) assign(Number(now.only.slice(5)), over)
      else if (over && now.only?.startsWith('file-')) {
        // It was only held out to somebody, so it goes back to where it lay.
        set(({ nodes }) => ({ nodes: nodes.map((node) => now.from.get(node.id) ?? node) })); unmark()
        void share(YOU, over, Number(now.only.slice(5)))
      }
    }
    if (now.kind === 'row') {
      if (now.moved && !quiet && event) dropTask(now.task, event.clientX, event.clientY)
      else if (!now.moved && !quiet) void go('tasks', { task: now.task })
    }
    if (now.kind === 'press' && !quiet) set({ wire: now.wire, picked: [], pair: null })
    set({ over: null, carry: null })
  }

  const onUp = (event: PointerEvent<HTMLDivElement>) => {
    clearTimeout(long.current)
    const had = fingers.current.delete(event.pointerId)
    if (!had) return
    // The finger that is left goes on moving the canvas.
    if (fingers.current.size === 1) { drag.current = { kind: 'pan' }; return }
    stopDrag(event.type === 'pointercancel', event)
    drag.current = null
  }

  const onTwice = (event: MouseEvent) => {
    // The canvas held the pointer, so the event names the canvas and not what lies there.
    const target = document.elementFromPoint(event.clientX, event.clientY)
    if (!target || target.closest('[data-ui], button, input, textarea, [data-row], [data-port]')) return
    const id = target.closest<HTMLElement>('[data-node]')?.dataset.node
    if (id) {
      if (id.startsWith('task-')) dispatchEvent(new CustomEvent('name-task', { detail: id }))
      else if (id.startsWith('file-')) void go('shared', { file: Number(id.slice(5)) })
      else if (nodeOf(id)?.kind === 'page') void go('browser', { watched: ownerOf(nodeOf(id)!) })
      else if (agentOf(id)) { set({ one: id }); void go('chat') }
      return
    }
    const at = inWorld(event)
    const wire = board.wireAt(at.x, at.y)
    if (wire) { listen(wire.id); return }
    set({ menu: { x: event.clientX, y: event.clientY, title: 'Connect here', items: agentItems(at) } })
  }

  return (
    <div
      ref={root}
      className="canvas"
      data-tool={tool}
      role="application"
      aria-label="Canvas"
      onPointerDown={onDown}
      onPointerMove={onMove}
      onPointerUp={onUp}
      onPointerCancel={onUp}
      onDoubleClick={onTwice}
      onDragOver={(event) => { if (!event.dataTransfer.types.includes('Files')) return; event.preventDefault(); const over = nodeAt(event.clientX, event.clientY); const agent = over && agentOf(over) ? over : null; if (agent !== get().over) set({ over: agent }) }}
      onDragLeave={() => set({ over: null })}
      onDrop={(event) => {
        if (!event.dataTransfer.files.length) return
        event.preventDefault()
        const { over } = get()
        const at = inWorld(event)
        set({ over: null })
        void addFiles(event.dataTransfer.files, over ?? undefined).then((ids) => { if (!over) ids.forEach((id, i) => putFile(id, { x: at.x - 96 + i * 216, y: at.y - 84 })) })
      }}
      onContextMenu={(event) => {
        if ((event.target as Element).closest('[data-ui]')) { event.preventDefault(); return }
        if ((event.target as Element).closest('textarea:focus, input:focus')) return
        event.preventDefault()
        // A long press on a phone has opened it already.
        if (!get().menu) openMenu(event.target as Element, event.clientX, event.clientY)
      }}
    >
      <canvas ref={canvas} className="ground" />
      <canvas ref={light} className="ground above" />
      <div ref={world} className="world">
        {nodes.map((node) => <NodeView key={node.id} node={node} />)}
        {box && <i className="box" style={{ transform: `translate(${box.x}px, ${box.y}px)`, width: box.w, height: box.h }} />}
      </div>
      <canvas ref={above} className="ground above" />
      {carry && <div className="carry" data-over={!!carry.over} style={{ left: carry.x, top: carry.y }}><Icon name="tasks" size={16} />{carry.title}</div>}
    </div>
  )
}

function useKeys(space: { current: boolean }, last: { current: { x: number; y: number } }, root: { current: HTMLElement | null }) {
  useEffect(() => {
    const typing = (event: KeyboardEvent) => (event.target as Element).closest?.('input, textarea, .menu')
    const down = (event: KeyboardEvent) => {
      if (typing(event)) return
      if (get().page !== 'canvas' || get().find) return
      if (get().menu) { if (event.key === 'Escape') set({ menu: null }); return }
      const { key, shiftKey } = event
      const mod = event.ctrlKey || event.metaKey
      const { picked, wire, view } = { ...get(), view: { x: camera.width / 2, y: camera.height / 2 } }
      const pointer = root.current?.matches(':hover') ? toWorld(last.current.x, last.current.y) : undefined
      const letter = key.toLowerCase()
      const act: (() => void) | undefined =
        key === ' ' && !(event.target as Element).closest?.('button') ? () => { space.current = true; root.current!.dataset.space = '' }
        : mod && letter === 'z' ? (shiftKey ? redo : undo)
        : mod && letter === 'y' ? redo
        : mod && letter === 'a' ? everything
        : mod && letter === 'd' ? () => copy()
        : mod && (key === '=' || key === '+') ? () => zoomAt(view.x, view.y, camera.z * 1.25)
        : mod && key === '-' ? () => zoomAt(view.x, view.y, camera.z / 1.25)
        : mod && key === '0' ? () => zoomTo(1)
        : mod || event.altKey ? undefined
        : key === 'Delete' || key === 'Backspace' ? () => { if (picked.length) void remove(); else if (wire) cut(wire) }
        : key === 'Escape' ? () => set({ picked: [], wire: null, pair: null })
        : key.startsWith('Arrow') && picked.length ? () => { const by = shiftKey ? GRID * 4 : get().snap ? GRID : 4; nudge(key === 'ArrowLeft' ? -by : key === 'ArrowRight' ? by : 0, key === 'ArrowUp' ? -by : key === 'ArrowDown' ? by : 0) }
        : key.startsWith('Arrow') ? () => pan(key === 'ArrowLeft' ? 80 : key === 'ArrowRight' ? -80 : 0, key === 'ArrowUp' ? 80 : key === 'ArrowDown' ? -80 : 0)
        : key === 'Enter' && picked.length === 1 && agentOf(picked[0]) && !(event.target as Element).closest?.('button') ? () => write(picked[0])
        : key === 'F2' && picked.length === 1 && agentOf(picked[0]) ? () => { mark(); set({ naming: picked[0] }) }
        : key === '/' ? () => write(get().one)
        : key === '+' || key === '=' ? () => zoomAt(view.x, view.y, camera.z * 1.25)
        : key === '-' ? () => zoomAt(view.x, view.y, camera.z / 1.25)
        : key === '0' ? () => zoomTo(1)
        : key === '1' ? () => fit()
        : key === '2' && picked.length ? () => fit(picked.map((id) => nodeOf(id)!).filter(Boolean), 1.4)
        : shiftKey && letter === 'a' ? tidy
        : letter === 'v' ? () => set({ tool: 'pick' })
        : letter === 'h' ? () => set({ tool: 'hand' })
        : letter === 'g' ? () => set(({ snap }) => ({ snap: !snap }))
        : letter === 'm' ? () => set(({ map }) => ({ map: !map }))
        : letter === 'b' ? () => set(({ panel }) => ({ panel: !panel }))
        : letter === 'n' ? () => addNote(pointer)
        : letter === 't' ? () => void newTask(pointer)
        : letter === 'f' && picked.length ? () => { const agents = picked.filter(agentOf); if (agents.length) fold(agents, !agents.every((id) => nodeOf(id)?.folded)) }
        : letter === 'l' && picked.length ? () => lock(picked, !picked.every((id) => nodeOf(id)?.locked))
        : letter === 'p' ? () => { const agents = picked.filter(agentOf); if (agents.length) hold(agents, !agents.every((id) => agentOf(id)?.held)); else set(({ paused }) => ({ paused: !paused })) }
        : undefined
      if (!act) return
      event.preventDefault()
      act()
    }
    const up = (event: KeyboardEvent) => { if (event.key === ' ') { space.current = false; delete root.current?.dataset.space } }
    addEventListener('keydown', down)
    addEventListener('keyup', up)
    return () => { removeEventListener('keydown', down); removeEventListener('keyup', up) }
  }, [])
}

/** For the list beside the canvas. */
export const lookAt = (id: Id) => { const node = nodeOf(id); if (node) fit([node], 1) }
export { look }
