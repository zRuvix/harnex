// Packs the sample into one page that needs nothing else: node scripts/single.mjs <folder of the build> <out.html>
import fs from 'node:fs'
import path from 'node:path'

const dist = path.resolve(process.argv[2])
const read = (name) => fs.readFileSync(path.join(dist, name), 'utf8')
let page = read('index.html')
const css = page.match(/href="\.\/(assets\/[^"]+\.css)"/)[1]
const js = page.match(/src="\.\/(assets\/[^"]+\.js)"/)[1]
// Only the letters that are used here: the other alphabets stay out.
const style = read(css).replace(/@font-face\{[^}]*\}/g, (face) => {
  const file = face.match(/url\(\.\/([^)]+)\)/)?.[1]
  if (!file || !/-latin-wght/.test(file)) return ''
  return face.replace(/url\([^)]+\)/, `url(data:font/woff2;base64,${fs.readFileSync(path.join(dist, 'assets', file)).toString('base64')})`)
})
page = page
  .replace(/\s*<link rel="modulepreload"[^>]*>/g, '')
  .replace(/<link rel="stylesheet"[^>]*>/, () => `<style>${style}</style>`)
  .replace(/\s*<script type="module"[^>]*><\/script>/, '')
  .replace('</body>', () => `<script type="module">${read(js).replaceAll('</script', '<\\/script')}</script>\n  </body>`)
fs.writeFileSync(process.argv[3], page)
console.log(`${(page.length / 1024).toFixed(0)} KB`)
