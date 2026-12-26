/** Nine dots that run: somebody is at work. */

/** The order they light up in, around the edge and then the middle. */
const ORDER = [0, 1, 2, 5, 8, 7, 6, 3]
const SIZE = 14
/** All eight steps are drawn once, one below the other. Each place only moves the strip along, so it costs next to nothing. */
function strip(whole: boolean) {
  let dots = ''
  for (let step = 0; step < (whole ? 1 : 8); step++) for (let i = 0; i < 9; i++) {
    const age = (step - ORDER.indexOf(i) + 8) % 8
    const light = whole ? 1 : i === 4 ? 0.22 : [1, 0.7, 0.42][age] ?? 0.22
    dots += `<circle cx="${2 + (i % 3) * 5}" cy="${step * SIZE + 2 + Math.floor(i / 3) * 5}" r="1.8" fill-opacity="${light}"/>`
  }
  return `data:image/svg+xml,${encodeURIComponent(`<svg xmlns="http://www.w3.org/2000/svg" width="${SIZE}" height="${SIZE * (whole ? 1 : 8)}" fill="#fff">${dots}</svg>`)}`
}
const RUNS = strip(false)
const RESTS = strip(true)

export const Nine = ({ rests }: { rests?: boolean }) => <i className="nine" role={rests ? undefined : 'img'} aria-label={rests ? undefined : 'Working'}><img src={rests ? RESTS : RUNS} alt="" data-runs={!rests} draggable={false} /></i>
