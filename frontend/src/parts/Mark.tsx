/** A sign in dots that every project has of its own, made from where it lies. The same folder always gets the same one. */
const WIDE = 7
const HIGH = 5
const STEP = 9

const marks = new Map<string, { path: string; from: number }>()
function dots(seed: string) {
  const old = marks.get(seed)
  if (old) return old
  let number = 2166136261
  for (const letter of seed.toLowerCase()) number = Math.imul(number ^ letter.charCodeAt(0), 16777619) >>> 0
  const next = () => { number ^= number << 13; number ^= number >>> 17; number ^= number << 5; return (number >>> 0) / 4294967296 }
  let path = ''
  let from = WIDE
  const dot = (x: number, y: number) => { path += `M${x * STEP + 1.4} ${y * STEP + 4.5}a3.1 3.1 0 1 0 6.2 0a3.1 3.1 0 1 0-6.2 0` }
  for (let y = 0; y < HIGH; y++) for (let x = 0; x <= (WIDE - 1) / 2; x++) {
    // More in the middle than at the edge, so that it looks like one thing. The right half mirrors the left.
    if (next() > 0.24 + x * 0.14) continue
    dot(x, y)
    from = Math.min(from, x)
    if (x * 2 < WIDE - 1) dot(WIDE - 1 - x, y)
  }
  const mark = { path, from: from === WIDE ? 0 : from }
  marks.set(seed, mark)
  return mark
}

/** With `left` it begins right at the edge, to stand over words. */
export function Mark({ of, left }: { of: string; left?: boolean }) {
  const { path, from } = dots(of)
  return <svg className="mark" viewBox={`${left ? from * STEP + 1.4 : 0} 0 ${WIDE * STEP} ${HIGH * STEP}`} aria-hidden="true"><path d={path} fill="currentColor" /></svg>
}
