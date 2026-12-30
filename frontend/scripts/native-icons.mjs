/** Writes the icons and logos of the app as SVG files for the native one: `node scripts/native-icons.mjs` in `frontend/`. */
import { readFileSync, writeFileSync } from 'node:fs'
import { createElement } from 'react'
import { renderToStaticMarkup } from 'react-dom/server'

const to = new URL('../../native/assets/', import.meta.url)
const source = readFileSync(new URL('../src/icons.tsx', import.meta.url), 'utf8')
const files = Object.fromEntries([...source.matchAll(/^import (\w+) from '(reicon-react\/icons\/\w+)'/gm)].map(([, name, from]) => [name, from]))
const list = source.slice(source.indexOf('const ICONS = {'), source.indexOf('} satisfies'))
const names = []
for (const [, name, drawing] of list.matchAll(/(\w+): (\w+)/g)) {
  if (!files[drawing]) continue
  const { default: Drawing } = await import(files[drawing])
  writeFileSync(new URL(`icons/${name}.svg`, to), renderToStaticMarkup(createElement(Drawing.default ?? Drawing, { weight: 'Filled', size: 24, color: '#000' })) + '\n')
  names.push(name)
}
const { LOGOS } = await import('../src/logos.ts')
for (const [name, { box, body }] of Object.entries(LOGOS)) writeFileSync(new URL(`logos/${name}.svg`, to), `<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" viewBox="${box}">${body}</svg>\n`)
console.log(`${names.length} icons, ${Object.keys(LOGOS).length} logos`)
