/**
 * What is drawn under and over the nodes. The dots are the material of the app: they light up where
 * something passes, a ring of them runs out where something happens, and a new node is built out of them.
 *
 * There are three layers, so that little has to be drawn again. The ground holds the dots and the
 * wires, and changes when the person moves something. The light holds what moves by itself. Things on
 * their way go over the nodes. While nothing moves, nothing is drawn and no frame is asked for.
 */
import { YOU, type Id } from '../crew'
import { sfx } from '../sound'
import { agentOf, get, nodeOf, subscribe, type Node, type Wire } from '../store'
import { GRID, camera, onCamera } from './camera'
import { along, distanceTo, lengthOf, way, wayBetween, type Point, type Side } from './ways'

interface Packet { wire: string; back: boolean; far: number; length: number; speed: number; color: string; title?: string; resolve: () => void }
interface Ring { x: number; y: number; color: string; start: number; most: number }
/** Cells of dots that grow into a node, or a node that falls apart into them. */
interface Build { id: Id; box: { x: number; y: number; w: number; h: number }; color: string; start: number; out: boolean; resolve: () => void }

const BUILD_MS = 460
const CELL_MS = 190
const calm = matchMedia('(prefers-reduced-motion: reduce)')

class Board {
  /** A wire that is being pulled out of a node. */
  pulling: { from: Point; side: Side; to: Point; over: Id | null; color: string } | null = null
  hover: string | null = null
  /** Nodes that are not there yet, or not any more. */
  hidden = new Set<Id>()
  now = 0
  private packets: Packet[] = []
  private rings: Ring[] = []
  private builds: Build[] = []
  private drawn = new Map<string, number>()
  private canvas?: HTMLCanvasElement
  private light?: HTMLCanvasElement
  private shine?: CanvasRenderingContext2D
  private shone = false
  /** Over the nodes, for the tasks on their way. */
  private above?: HTMLCanvasElement
  private used = false
  private paint?: CanvasRenderingContext2D
  private map?: HTMLCanvasElement
  private ratio = 1
  private stirred = true
  private frame = 0
  /** One row of dots at the size they have now. */
  private row = { canvas: null as HTMLCanvasElement | null, key: '' }
  private last = 0
  private ways = new Map<string, { key: string; points: Point[]; length: number }>()

  constructor() {
    let was = get()
    subscribe(() => {
      const now = get()
      const old = was
      was = now
      if (now.page !== 'canvas') return
      // Most news is about words and moods. Only a few things are on the ground.
      if (now.nodes !== old.nodes || now.wires !== old.wires || now.agents !== old.agents || now.picked !== old.picked || now.wire !== old.wire || now.pair !== old.pair || now.dots !== old.dots || now.size !== old.size || now.wireStyle !== old.wireStyle || now.page !== old.page || now.map !== old.map) this.stir()
      else if (now.mood !== old.mood || now.paused !== old.paused) this.wake()
    })
    onCamera(() => this.stir())
  }

  /** The ground is not as it was. */
  stir() { this.stirred = true; this.wake() }
  private wake() { if (!this.frame && this.canvas) this.frame = requestAnimationFrame((time) => this.tick(time)) }

  mount(canvas: HTMLCanvasElement, light: HTMLCanvasElement, above: HTMLCanvasElement) {
    this.canvas = canvas
    this.light = light
    this.above = above
    this.paint = canvas.getContext('2d', { alpha: false })!
    this.shine = light.getContext('2d')!
    this.stir()
    return () => { cancelAnimationFrame(this.frame); this.frame = 0; this.canvas = undefined }
  }

  setMap(map: HTMLCanvasElement | null) { this.map = map ?? undefined; this.stir() }

  resize(width: number, height: number) {
    camera.width = width
    camera.height = height
    if (!this.canvas) return
    this.ratio = Math.min(devicePixelRatio || 1, 2)
    for (const canvas of [this.canvas, this.light!, this.above!]) {
      canvas.width = Math.round(width * this.ratio)
      canvas.height = Math.round(height * this.ratio)
    }
    this.stir()
  }

  // Ways ----------------------------------------------------------------------

  private wayOf(wire: Wire) {
    const a = nodeOf(wire.a)
    const b = nodeOf(wire.b)
    if (!a || !b) return null
    const style = get().wireStyle
    const key = `${a.x},${a.y},${a.w},${a.h},${b.x},${b.y},${b.w},${b.h},${style}`
    const old = this.ways.get(wire.id)
    if (old?.key === key) return old
    const points = way(a, b, style)
    const made = { key, points, length: lengthOf(points) }
    this.ways.set(wire.id, made)
    return made
  }

  wireAt(x: number, y: number) {
    let best: Wire | null = null
    let near = 9 / camera.z
    for (const wire of get().wires) {
      const found = this.wayOf(wire)
      const distance = found ? distanceTo(found.points, x, y) : Infinity
      if (distance < near) { near = distance; best = wire }
    }
    return best
  }

  /** Over which wires something gets from one to another. Null when there is no way. */
  route(from: Id, to: Id): { wire: string; back: boolean }[] | null {
    const came = new Map<Id, { from: Id; wire: Wire }>()
    const queue = [from]
    const seen = new Set(queue)
    while (queue.length) {
      const at = queue.shift()!
      if (at === to) {
        const hops: { wire: string; back: boolean }[] = []
        for (let id = to; id !== from;) { const step = came.get(id)!; hops.unshift({ wire: step.wire.id, back: step.wire.a !== step.from }); id = step.from }
        return hops
      }
      for (const wire of get().wires) {
        const other = wire.a === at ? wire.b : wire.b === at ? wire.a : null
        if (other === null || seen.has(other)) continue
        seen.add(other)
        came.set(other, { from: at, wire })
        queue.push(other)
      }
    }
    return null
  }

  /** Goes over the wires, one after the other. False when a wire was taken away under it, or there was none. */
  async send(from: Id, to: Id, color: string, title?: string): Promise<boolean> {
    if (from === YOU) sfx.sent(); else if (to !== YOU) sfx.team()
    // The person is not on the canvas. What they say lights up where it arrives.
    if (from === YOU || to === YOU) { this.ringAt(from === YOU ? to : from, color, 260); return true }
    if (get().page !== 'canvas') return true
    const hops = this.route(from, to)
    if (!hops) return false
    for (const { wire, back } of hops) {
      const made = get().wires.find(({ id }) => id === wire)
      const found = made && this.wayOf(made)
      if (!found) return false
      await new Promise<void>((resolve) => { this.packets.push({ wire, back, far: 0, length: found.length, speed: title ? 420 : 640, color, title, resolve }); this.stir() })
      if (!get().wires.some(({ id }) => id === wire)) return false
    }
    this.ringAt(to, color, title ? 200 : 110)
    return true
  }

  // Dots ----------------------------------------------------------------------

  ring(x: number, y: number, color = '#ffffff', most = 260) {
    if (calm.matches || get().calm || get().page !== 'canvas') return
    this.rings.push({ x, y, color, most, start: this.now })
    this.stir()
  }

  ringAt(id: Id, color?: string, most?: number) {
    const node = nodeOf(id)
    if (node) this.ring(node.x + node.w / 2, node.y + node.h / 2, color, most)
  }

  /** The dots of its place grow until they are the node. */
  build(id: Id): Promise<void> { return this.cells(id, false) }
  /** The node falls apart into dots. */
  scatter(id: Id): Promise<void> { return this.cells(id, true) }

  private cells(id: Id, out: boolean) {
    const node = nodeOf(id)
    if (!node || calm.matches || get().calm || get().page !== 'canvas') { if (!out) this.reveal(id); return Promise.resolve() }
    this.hidden.add(id)
    this.stir()
    this.show(id)
    return new Promise<void>((resolve) => {
      const build = { id, box: { x: node.x, y: node.y, w: node.w, h: node.h }, color: agentOf(node.kind === 'page' ? id.slice(5) : id)?.color ?? '#ffffff', start: this.now, out, resolve: () => { this.hidden.delete(id); if (!out) this.show(id); this.stirred = true; resolve() } }
      this.builds.push(build)
      // Where frames are rare it would take many seconds. Nobody waits that long to see it.
      setTimeout(() => { if (!this.builds.includes(build)) return; this.builds = this.builds.filter((each) => each !== build); build.resolve(); this.stir() }, 2 * (BUILD_MS + CELL_MS))
    })
  }

  /** It is simply there. */
  reveal(id: Id) { this.hidden.delete(id); this.show(id); this.stir() }

  private show(id: Id) { document.querySelector(`[data-node="${id}"]`)?.toggleAttribute('data-hidden', this.hidden.has(id)) }

  // Each frame ----------------------------------------------------------------

  private tick(time: number) {
    this.frame = 0
    // After a rest the first step is a small one.
    const dt = time - this.last > 200 ? 0.016 : Math.min(0.05, (time - this.last) / 1000)
    this.last = time
    this.now += dt * 1000
    const { paused, page, mood, agents } = get()
    if (this.packets.length) {
      const wires = new Set(get().wires.map(({ id }) => id))
      this.packets = this.packets.filter((packet) => {
        if (!paused) packet.far += packet.speed * dt
        if (packet.far < packet.length && wires.has(packet.wire) && page === 'canvas') return true
        packet.resolve()
        return false
      })
    }
    if (this.rings.length) this.rings = this.rings.filter(({ start, most }) => (this.now - start) * 0.62 < most)
    if (this.builds.length) this.builds = this.builds.filter((build) => {
      if (this.now - build.start < BUILD_MS + CELL_MS && page === 'canvas') return true
      build.resolve()
      return false
    })
    if (page !== 'canvas') return
    const asks = !paused && agents.some(({ id }) => mood[id] === 'ask')
    // A new wire grows for a moment, and one more frame draws all of it.
    const growing = () => [...this.drawn.values()].some((start) => this.now - start < 300)
    if (this.stirred || growing() || this.pulling) { this.stirred = false; this.ground() }
    const grows = growing()
    const moves = (this.packets.length > 0 && !paused) || this.rings.length > 0 || this.builds.length > 0 || asks
    if (moves || this.shone || this.packets.length) this.lights()
    if (moves || grows || this.pulling || this.shone) this.wake()
  }

  private ground() {
    const paint = this.paint
    if (!paint || !camera.width) return
    const { x, y, z, width, height } = camera
    const { ratio } = this
    paint.setTransform(1, 0, 0, 1, 0, 0)
    paint.fillStyle = '#0a0a0a'
    paint.fillRect(0, 0, width * ratio + 1, height * ratio + 1)
    if (get().dots) this.dots(paint)
    paint.setTransform(ratio * z, 0, 0, ratio * z, ratio * x, ratio * y)
    this.wires(paint)
    this.little()
  }

  /** From far away every second dot is left out, so they never run together. */
  private grid() {
    const { x, y, z } = camera
    let gap = GRID
    while (gap * z < 15) gap *= 2
    const size = gap * z
    return { gap, size, left: Math.floor(-x / size), top: Math.floor(-y / size), r: Math.min(1.7, Math.max(0.9, 1.25 * Math.sqrt(z))) * get().size }
  }

  /** One row is drawn once for each zoom, and then laid down as often as there are rows. */
  private dots(paint: CanvasRenderingContext2D) {
    const { x, y, width, height } = camera
    const { ratio } = this
    const { size, left, top, r } = this.grid()
    const columns = Math.ceil(width / size) + 2
    const key = `${size.toFixed(3)} ${r} ${columns} ${ratio}`
    const high = Math.ceil(r * 2 * ratio) + 2
    if (this.row.key !== key) {
      const canvas = this.row.canvas ??= document.createElement('canvas')
      canvas.width = Math.ceil(columns * size * ratio) + high
      canvas.height = high
      const row = canvas.getContext('2d')!
      row.fillStyle = '#383838'
      row.beginPath()
      for (let i = 0; i < columns; i++) { const at = Math.round(i * size * ratio) + high / 2; row.moveTo(at + r * ratio, high / 2); row.arc(at, high / 2, r * ratio, 0, 6.3) }
      row.fill()
      this.row.key = key
    }
    const from = Math.round((x + left * size) * ratio - high / 2)
    const rows = Math.ceil(height / size) + 1
    for (let j = 0; j <= rows; j++) paint.drawImage(this.row.canvas!, from, Math.round((y + (top + j) * size) * ratio - high / 2))
  }

  /** What moves by itself: lit dots, small packets, and nodes that are being built. */
  private lights() {
    const paint = this.shine
    if (!paint || !camera.width) return
    const { x, y, z } = camera
    const { ratio } = this
    paint.setTransform(1, 0, 0, 1, 0, 0)
    if (this.shone) paint.clearRect(0, 0, this.light!.width, this.light!.height)
    this.shone = this.packets.length > 0 || this.rings.length > 0 || this.builds.length > 0
    paint.setTransform(ratio, 0, 0, ratio, 0, 0)
    this.lit(paint)
    paint.setTransform(ratio * z, 0, 0, ratio * z, ratio * x, ratio * y)
    this.small(paint)
    this.cellsOf(paint)
    this.tasks()
  }

  private lit(paint: CanvasRenderingContext2D) {
    const { x, y, width, height } = camera
    const { agents, mood, paused } = get()
    const { gap, size, left, top, r } = this.grid()
    const rings: { x: number; y: number; at: number; most: number; color: string }[] = this.rings.map((ring) => ({ ...ring, at: (this.now - ring.start) * 0.62 }))
    if (!paused) for (const { id, color } of agents) if (mood[id] === 'ask') {
      const node = nodeOf(id)
      // It keeps calling until there is an answer.
      if (node) for (const lag of [0, 700]) rings.push({ x: node.x + node.w / 2, y: node.y + node.h / 2, color, most: 360, at: ((this.now + lag) % 1400) * 0.17 + 120 })
    }
    if (rings.length) this.shone = true
    /** Dots of one color and one strength are filled together. */
    const groups = new Map<string, Path2D>()
    const light = (i: number, j: number, color: string, level: number) => {
      const sx = x + i * size
      const sy = y + j * size
      if (sx < -8 || sy < -8 || sx > width + 8 || sy > height + 8) return
      const key = `${level}${color}`
      let path = groups.get(key)
      if (!path) groups.set(key, path = new Path2D())
      const big = r + level * 0.85
      path.moveTo(sx + big, sy)
      path.arc(sx, sy, big, 0, 6.3)
    }
    for (const packet of this.packets) {
      const at = this.placeOf(packet)
      if (!at) continue
      const reach = packet.title ? 74 : 44
      for (let i = Math.ceil((at.x - reach) / gap); i * gap <= at.x + reach; i++) for (let j = Math.ceil((at.y - reach) / gap); j * gap <= at.y + reach; j++) {
        const far = Math.hypot(i * gap - at.x, j * gap - at.y) / reach
        if (far < 1) light(i, j, packet.color, far < 0.45 ? 3 : far < 0.75 ? 2 : 1)
      }
    }
    const right = left + Math.ceil(width / size) + 1
    const low = top + Math.ceil(height / size) + 1
    for (const ring of rings) {
      // Only the dots near the ring itself are looked at, not all of those inside it.
      const dim = ring.at > ring.most * 0.7 ? 1 : 0
      const out = ring.at + 26
      const inner = Math.max(0, ring.at - 26)
      for (let j = Math.max(top, Math.ceil((ring.y - out) / gap)); j <= low && j * gap <= ring.y + out; j++) {
        const dy = j * gap - ring.y
        const half = Math.sqrt(Math.max(0, out * out - dy * dy))
        const hole = Math.abs(dy) < inner ? Math.sqrt(inner * inner - dy * dy) : 0
        const put = (from: number, to: number) => { for (let i = Math.max(left, Math.ceil(from / gap)); i <= right && i * gap <= to; i++) { const off = Math.abs(Math.hypot(i * gap - ring.x, dy) - ring.at); if (off < 26) light(i, j, ring.color, Math.max(1, (off < 10 ? 3 : off < 18 ? 2 : 1) - dim)) } }
        if (hole) { put(ring.x - half, ring.x - hole); put(ring.x + hole, ring.x + half) } else put(ring.x - half, ring.x + half)
      }
    }
    for (const [key, path] of groups) {
      paint.globalAlpha = [0, 0.4, 0.7, 1][Number(key[0])]
      paint.fillStyle = key.slice(1)
      paint.fill(path)
    }
    paint.globalAlpha = 1
  }

  private line(paint: CanvasRenderingContext2D, points: Point[], bend = 10) {
    paint.beginPath()
    paint.moveTo(points[0].x, points[0].y)
    for (let i = 1; i < points.length - 1; i++) {
      if (points.length > 6) { paint.lineTo(points[i].x, points[i].y); continue }
      const before = Math.hypot(points[i].x - points[i - 1].x, points[i].y - points[i - 1].y)
      const after = Math.hypot(points[i + 1].x - points[i].x, points[i + 1].y - points[i].y)
      paint.arcTo(points[i].x, points[i].y, points[i + 1].x, points[i + 1].y, Math.min(bend, before / 2, after / 2))
    }
    const last = points[points.length - 1]
    paint.lineTo(last.x, last.y)
    paint.stroke()
  }

  private wires(paint: CanvasRenderingContext2D) {
    const { wires, wire: picked, pair, picked: nodes } = get()
    const thin = Math.max(1.5, 1.5 / camera.z)
    for (const wire of wires) {
      const found = this.wayOf(wire)
      if (!found || this.hidden.has(wire.a) || this.hidden.has(wire.b)) continue
      if (!this.drawn.has(wire.id)) this.drawn.set(wire.id, this.now)
      const grown = calm.matches ? 1 : Math.min(1, (this.now - this.drawn.get(wire.id)!) / 240)
      const on = picked === wire.id || this.hover === wire.id || !!pair && pair.includes(wire.a) && pair.includes(wire.b)
      const near = nodes.length > 0 && (nodes.includes(wire.a) || nodes.includes(wire.b))
      paint.strokeStyle = on ? '#ffffff' : near ? '#9a9a9a' : pair ? '#2c2c2c' : '#555555'
      paint.lineWidth = on ? thin * 1.6 : thin
      if (grown < 1) { paint.setLineDash([found.length * grown, found.length]) }
      this.line(paint, found.points)
      paint.setLineDash([])
      const ends = grown < 1 ? [found.points[0]] : [found.points[0], found.points[found.points.length - 1]]
      paint.fillStyle = paint.strokeStyle
      for (const end of ends) { paint.beginPath(); paint.roundRect(end.x - 4, end.y - 4, 8, 8, 2.5); paint.fill() }
    }
    // A page hangs on whoever opened it. Nothing goes over this one, so it is only dashes.
    for (const node of get().nodes) {
      const owner = node.kind === 'page' ? nodeOf(node.id.slice(5)) : undefined
      if (!owner || this.hidden.has(node.id) || this.hidden.has(owner.id)) continue
      paint.strokeStyle = agentOf(owner.id)?.color ?? '#555555'
      paint.lineWidth = thin
      paint.setLineDash([5, 6])
      this.line(paint, way(owner, node, get().wireStyle))
      paint.setLineDash([])
    }
    for (const id of this.drawn.keys()) if (!wires.some((wire) => wire.id === id)) this.drawn.delete(id)

    if (this.pulling) {
      const { from, side, to, over, color } = this.pulling
      paint.strokeStyle = color
      paint.lineWidth = thin * 1.6
      if (!over) paint.setLineDash([6, 6])
      this.line(paint, wayBetween(from, side, to, get().wireStyle))
      paint.setLineDash([])
      paint.fillStyle = color
      paint.beginPath(); paint.roundRect(to.x - 6, to.y - 6, 12, 12, 4); paint.fill()
    }

  }

  private small(paint: CanvasRenderingContext2D) {
    for (const packet of this.packets) {
      const at = packet.title ? null : this.placeOf(packet)
      if (!at) continue
      const [w, h] = at.flat ? [26, 8] : [8, 26]
      paint.fillStyle = packet.color
      paint.beginPath(); paint.roundRect(at.x - w / 2, at.y - h / 2, w, h, 3); paint.fill()
    }
  }

  private placeOf(packet: Packet) {
    const wire = get().wires.find(({ id }) => id === packet.wire)
    const found = wire && this.wayOf(wire)
    return found ? along(found.points, packet.back ? found.length - packet.far : packet.far) : null
  }

  /** A task goes over as what it is: a card with its name on it, above everything. */
  private tasks() {
    const cards = this.packets.filter(({ title }) => title)
    if (!cards.length && !this.used) return
    if (cards.length) this.shone = true
    const { x, y, z, width, height } = camera
    const paint = this.above!.getContext('2d')!
    paint.setTransform(this.ratio, 0, 0, this.ratio, 0, 0)
    paint.clearRect(0, 0, width, height)
    this.used = cards.length > 0
    paint.setTransform(this.ratio * z, 0, 0, this.ratio * z, this.ratio * x, this.ratio * y)
    paint.font = `600 13px 'Onest Variable', sans-serif`
    paint.textBaseline = 'middle'
    paint.textAlign = 'center'
    for (const packet of cards) {
      const at = this.placeOf(packet)
      if (!at) continue
      const title = packet.title!
      const text = title.length > 26 ? `${title.slice(0, 25).trimEnd()}…` : title
      const wide = paint.measureText(text).width + 24
      paint.fillStyle = packet.color
      paint.beginPath(); paint.roundRect(at.x - wide / 2, at.y - 15, wide, 30, 9); paint.fill()
      paint.fillStyle = '#000000'
      paint.fillText(text, at.x, at.y + 1)
    }
  }

  private cellsOf(paint: CanvasRenderingContext2D) {
    for (const build of this.builds) {
      const { x, y, w, h } = build.box
      const columns = Math.max(1, Math.round(w / GRID))
      const rows = Math.max(1, Math.round(h / GRID))
      const cw = w / columns
      const ch = h / rows
      const gone = this.now - build.start
      for (let i = 0; i < columns; i++) for (let j = 0; j < rows; j++) {
        // From the middle to the edges, a little out of step.
        const far = Math.hypot((i + 0.5) / columns - 0.5, (j + 0.5) / rows - 0.5) / 0.71
        const noise = ((i * 73 + j * 151) % 17) / 17
        const t = (gone - (far * 0.72 + noise * 0.28) * BUILD_MS) / CELL_MS
        // Four sizes and nothing in between.
        const level = build.out ? 4 - Math.min(4, Math.max(0, Math.ceil(t * 4))) : Math.min(4, Math.max(0, Math.ceil(t * 4)))
        if (!level) continue
        const cx = x + (i + 0.5) * cw
        const cy = y + (j + 0.5) * ch
        const size = [0, 5, 11, 18, Math.max(cw, ch) + 0.5][level]
        paint.fillStyle = level === 4 ? '#1a1a1a' : build.color
        paint.beginPath()
        paint.roundRect(cx - size / 2, cy - size / 2, size, size, level === 4 ? 0 : size * 0.32)
        paint.fill()
      }
    }
  }

  // The map ------------------------------------------------------------------

  mapScale() {
    const { nodes } = get()
    const view = { left: -camera.x / camera.z, top: -camera.y / camera.z, width: camera.width / camera.z, height: camera.height / camera.z }
    const left = Math.min(view.left, ...nodes.map(({ x }) => x)) - 60
    const top = Math.min(view.top, ...nodes.map(({ y }) => y)) - 60
    const right = Math.max(view.left + view.width, ...nodes.map(({ x, w }) => x + w)) + 60
    const bottom = Math.max(view.top + view.height, ...nodes.map(({ y, h }) => y + h)) + 60
    const scale = Math.min(176 / (right - left), 112 / (bottom - top))
    return { view, scale, x: (176 - (right - left) * scale) / 2 - left * scale, y: (112 - (bottom - top) * scale) / 2 - top * scale }
  }

  private little() {
    const map = this.map
    const paint = map?.getContext('2d')
    if (!map || !paint) return
    if (map.width !== 176 * this.ratio) { map.width = 176 * this.ratio; map.height = 112 * this.ratio }
    const { view, scale, x, y } = this.mapScale()
    paint.setTransform(this.ratio, 0, 0, this.ratio, 0, 0)
    paint.clearRect(0, 0, 176, 112)
    paint.fillStyle = '#333333'
    paint.beginPath()
    paint.roundRect(x + view.left * scale, y + view.top * scale, view.width * scale, view.height * scale, 6)
    paint.fill()
    for (const node of get().nodes) {
      if (this.hidden.has(node.id)) continue
      paint.fillStyle = this.colorOf(node)
      paint.beginPath()
      paint.roundRect(x + node.x * scale, y + node.y * scale, Math.max(3, node.w * scale), Math.max(3, node.h * scale), 2.5)
      paint.fill()
    }
  }

  private colorOf(node: Node) { return node.kind === 'agent' ? agentOf(node.id)?.color ?? '#888888' : '#8a8a8a' }
}

export const board = new Board()
