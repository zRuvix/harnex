/** What goes over the whole window: things falling apart into dots. */
import { get } from './store'

interface Bit { x: number; y: number; w: number; h: number; color: string; start: number; seed: number }

let canvas: HTMLCanvasElement | null = null
let bits: Bit[] = []
let frame = 0
export const calm = () => get().calm || matchMedia('(prefers-reduced-motion: reduce)').matches
export const setFx = (element: HTMLCanvasElement | null) => { canvas = element }

function run() {
  if (!frame) frame = requestAnimationFrame(draw)
}

function draw(now: number) {
  frame = 0
  const paint = canvas?.getContext('2d')
  if (!canvas || !paint) { bits = []; return }
  const ratio = Math.min(devicePixelRatio || 1, 2)
  const width = innerWidth
  const height = innerHeight
  if (canvas.width !== Math.round(width * ratio) || canvas.height !== Math.round(height * ratio)) { canvas.width = Math.round(width * ratio); canvas.height = Math.round(height * ratio) }
  paint.setTransform(ratio, 0, 0, ratio, 0, 0)
  paint.clearRect(0, 0, width, height)

  bits = bits.filter(({ start }) => now - start < 420)
  for (const { x, y, w, h, color, start, seed } of bits) {
    const cell = 12
    const time = now - start
    paint.fillStyle = color
    for (let i = 0; i * cell < w; i++) for (let j = 0; j * cell < h; j++) {
      const wait = (((i * 73 + j * 151 + seed) % 97) / 97) * 200
      const part = 1 - Math.min(1, Math.max(0, (time - wait) / 200))
      if (part <= 0) continue
      const size = Math.ceil(part * 3) / 3 * (cell - 2)
      paint.beginPath()
      paint.roundRect(x + (i + 0.5) * cell - size / 2, y + (j + 0.5) * cell - size / 2, size, size, size * 0.34)
      paint.fill()
    }
  }
  if (bits.length) run()
  // As large as the window it costs memory, also when nothing is on it.
  else canvas.width = canvas.height = 1
}

/** This place falls apart into dots. Take the thing itself away at the same time. */
export function crumble(element: Element | null | undefined, color = '#1a1a1a') {
  if (!element || calm()) return
  const { x, y, width, height } = element.getBoundingClientRect()
  if (!width || y > innerHeight || y + height < 0) return
  bits.push({ x, y, w: width, h: Math.min(height, innerHeight - y), color, start: performance.now(), seed: Math.floor(Math.random() * 97) })
  run()
}
