// Makes the logo that draws itself again and again out of the one that does it once:
// node scripts/loading.mjs. Run it when `desktop/icons/icon-animated.svg` has changed.
import fs from 'node:fs'

const from = new URL('../../desktop/icons/icon-animated.svg', import.meta.url)
const to = new URL('../public/loading.svg', import.meta.url)
const logo = fs.readFileSync(from, 'utf8')

// It draws itself, stays for a moment, goes back the way it came, and begins anew.
const [DRAW, STAY, BACK, REST] = [1.15, 0.35, 0.8, 0.1]
const ALL = DRAW + STAY + BACK + REST
const round = (number, digits = 1) => String(Number(number.toFixed(digits))).replace(/^(-?)0\./, '$1.')

/** Whole numbers, each point seen from the one before: nobody sees the difference at this size, and it is half as large. */
function shorter(path) {
  const points = [...path.matchAll(/([ML])(-?[\d.]+) (-?[\d.]+)/g)].map(([, , x, y]) => [Math.round(x), Math.round(y)])
  return points.map(([x, y], i) => (i ? `l${x - points[i - 1][0]} ${y - points[i - 1][1]}` : `M${x} ${y}`)).join('') + 'z'
}

const drawn = logo.match(/<g class="drawn"[^>]*>([\s\S]*?)<set /)?.[1]
const whole = logo.match(/<g class="whole"[^>]*>([\s\S]*?)<animate /)?.[1]
const tile = logo.match(/<rect [^>]*\/>/)?.[0]
if (!drawn || !whole || !tile) throw new Error('The logo is built another way now, so this has to be as well')

const moves = drawn
  .replace(/ d="([^"]+)"/, (_, path) => ` d="${shorter(path)}"`)
  .replace(/dur="[^"]*" values="([^"]+)" fill="freeze"/g, (_, values) => {
    const there = values.split(';').map((value) => (value.startsWith('M') ? shorter(value) : round(Number(value))))
    const times = there.map((_, i) => i / (there.length - 1))
    const at = [...times.map((time) => time * DRAW), ...times.map((time) => DRAW + STAY + time * BACK), ALL]
    return `dur="${ALL.toFixed(2)}s" repeatCount="indefinite" keyTimes="${at.map((time) => round(time / ALL, 4)).join(';')}" values="${[...there, ...there.toReversed(), there[0]].join(';')}"`
  })

const made = `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 512 512">
<style>.whole{display:none}@media (prefers-reduced-motion:reduce){.moves{display:none}.whole{display:inline}}</style>
${tile}<g class="moves" fill="#f3f0e8">${moves}</g><g class="whole" fill="#f3f0e8">${whole}</g></svg>
`
fs.writeFileSync(to, made)
console.log(`${(made.length / 1024).toFixed(0)} KB`)
