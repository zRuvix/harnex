/** How much each sample agent used. Made-up numbers, but always the same ones. */
import type { Id } from '../crew'
import type { Span } from '../data/usage'

const seedOf = (text: string) => [...text].reduce((sum, letter) => (sum * 31 + letter.charCodeAt(0)) >>> 0, 7)
const noise = (seed: number, i: number) => { const x = Math.sin(seed * 0.0001 + i * 12.9898) * 43758.5453; return x - Math.floor(x) }

/** Thousand tokens, for each hour or day. */
export function used(id: Id, span: Span): number[] {
  const seed = seedOf(id)
  const size = 0.55 + noise(seed, 99) * 0.9
  if (span === 'day') return Array.from({ length: 14 }, (_, i) => (i < 1 || i > 12 || (i === 6 && seed % 2) ? 0 : Math.round(noise(seed, i + 7) * 46 * size)))
  const month = Array.from({ length: 30 }, (_, i) => { const day = (i + 4) % 7; return i === 29 ? used(id, 'day').reduce((sum, each) => sum + each, 0) : Math.round((day === 5 || day === 6 ? 0.18 : 0.6 + noise(seed, i + 40) * 0.7) * 330 * size) })
  return span === 'month' ? month : month.slice(-7)
}
