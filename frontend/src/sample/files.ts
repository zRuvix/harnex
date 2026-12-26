/** What is on the shelf of the sample. The pictures are drawn here, out of the dots of the canvas. */
import type { SharedFile } from '../store'

const picture = (w: number, h: number, inside: string) => `data:image/svg+xml,${encodeURIComponent(`<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 ${w} ${h}" width="${w}" height="${h}">${inside}</svg>`)}`
const field = (w: number, h: number, pitch: number, dot: (x: number, y: number) => { r: number; color: string } | null) => {
  let all = ''
  for (let y = pitch / 2; y < h; y += pitch) for (let x = pitch / 2; x < w; x += pitch) { const each = dot(x, y); if (each) all += `<circle cx="${x}" cy="${y}" r="${each.r.toFixed(1)}" fill="${each.color}"/>` }
  return all
}
const hill = (x: number, y: number, cx: number, cy: number, size: number) => Math.exp(-((x - cx) ** 2 + (y - cy) ** 2) / (2 * size ** 2))

/** Two hills seen from above. The higher it is, the larger the dot. */
const icon = picture(480, 480, `<rect width="480" height="480" fill="#0b1f14"/>${field(480, 480, 24, (x, y) => {
  const high = hill(x, y, 180, 270, 92) + hill(x, y, 330, 165, 62) * 0.8
  const path = Math.abs(y - (400 - x * 0.55 + Math.sin(x / 42) * 34)) < 13
  return path ? { r: 6.5, color: '#ffffff' } : { r: 1.8 + high * 9, color: high > 0.72 ? '#d8ffe6' : high > 0.36 ? '#2fcf7f' : '#1c6b42' }
})}`)

const card = (x: number, back: string, front: string, name: string) => `<rect x="${x}" y="60" width="220" height="280" rx="34" fill="${back}"/><rect x="${x + 28}" y="96" width="120" height="16" rx="8" fill="#fff"/>${[0, 1, 2, 3, 4].map((i) => `<rect x="${x + 28}" y="${140 + i * 26}" width="${[164, 150, 158, 132, 88][i]}" height="9" rx="4.5" fill="${front}"/>`).join('')}<text x="${x + 28}" y="310" font-family="monospace" font-size="19" fill="${front}">${name}</text>`
const greys = picture(840, 400, `<rect width="840" height="400" fill="#000"/>${card(50, '#141414', '#6f6f6f', '3.7 to 1')}${card(310, '#1a1a1a', '#a6a6a6', '7.1 to 1')}${card(570, '#272727', '#c4c4c4', '8.6 to 1')}`)

/** The settings page of the map app, in the dark. */
export const settings = (dark: boolean) => {
  const [back, box, text, soft] = dark ? ['#0c0c0c', '#1a1a1a', '#ffffff', '#a6a6a6'] : ['#ffffff', '#f0f0ee', '#161616', '#6c6c6c']
  const row = (y: number, name: string, about: string, end: string) => `<rect x="360" y="${y}" width="560" height="84" rx="24" fill="${box}"/><text x="388" y="${y + 38}" font-size="19" font-weight="600" fill="${text}">${name}</text><text x="388" y="${y + 62}" font-size="15" fill="${soft}">${about}</text>${end}`
  return picture(1280, 800, `<g font-family="Helvetica, Arial, sans-serif"><rect width="1280" height="800" fill="${back}"/><text x="60" y="74" font-size="25" font-weight="700" fill="${text}">Atlas</text>${['Map', 'Trips', 'Offline', 'Settings'].map((name, i) => `<text x="60" y="${140 + i * 42}" font-size="18" fill="${i === 3 ? text : soft}">${name}</text>`).join('')}<text x="360" y="112" font-size="36" font-weight="700" fill="${text}">Settings</text>
  ${row(160, 'Theme', 'Follows your computer unless you choose', ['Light', 'Dark', 'System'].map((name, i) => `<rect x="${672 + i * 78}" y="180" width="72" height="42" rx="15" fill="${(dark ? 1 : 0) === i ? '#2fcf7f' : back}"/><text x="${708 + i * 78}" y="207" text-anchor="middle" font-size="15" fill="${(dark ? 1 : 0) === i ? '#06240f' : soft}">${name}</text>`).join(''))}
  ${row(260, 'Text size', 'Also changes the names on the map', `<rect x="730" y="300" width="160" height="6" rx="3" fill="${soft}"/><circle cx="800" cy="303" r="11" fill="${text}"/>`)}
  ${row(360, 'Units', 'Kilometers and meters', `<text x="890" y="410" text-anchor="end" font-size="16" fill="${soft}">Change</text>`)}
  ${row(460, 'Offline maps', '3 regions, 412 MB', `<text x="890" y="510" text-anchor="end" font-size="16" fill="${soft}">Look at them</text>`)}</g>`)
}

const NOTES = `# What small text needs

Text under 18 px needs at least 4.5 to 1 against what is behind it.

- #6f6f6f on #141414 is 3.7 to 1. Too little.
- #a6a6a6 on #1a1a1a is 7.1 to 1. Fine.
- #c4c4c4 on #272727 is 8.6 to 1. Fine.

Use the middle one for cards.`

export const ATLAS_FILES: SharedFile[] = [
  { id: 1, name: 'contrast.md', mime: 'text/markdown', size: NOTES.length, by: 'agy', to: ['claude'], at: -8.4, note: 'What I found on small text', src: `data:text/plain,${encodeURIComponent(NOTES)}`, words: NOTES },
  { id: 2, name: 'three-greys.png', mime: 'image/png', size: 48_210, by: 'agy', to: ['claude'], at: -8.2, note: 'The three greys side by side', w: 840, h: 400, src: greys },
]
/** Made while the sample plays. */
export const ICON: Omit<SharedFile, 'id' | 'at' | 'to'> = { name: 'app-icon.png', mime: 'image/png', size: 212_400, by: 'codex', note: 'Two hills from above, and the path between them', w: 480, h: 480, src: icon }
export const SCREEN: Omit<SharedFile, 'id' | 'at' | 'to'> = { name: 'settings-dark.png', mime: 'image/png', size: 96_830, by: 'agy', note: 'How it looks in the browser now', w: 1280, h: 800, src: settings(true) }
