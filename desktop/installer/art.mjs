// Makes the pictures of the Windows installer and of the README: the app itself, playing its sample, photographed by
// Edge. Run it again when the app looks different: `node desktop/installer/art.mjs`
import { execSync, spawn } from 'node:child_process'
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { createServer } from 'node:http'
import { tmpdir } from 'node:os'
import { extname, join } from 'node:path'
import { fileURLToPath } from 'node:url'

const here = fileURLToPath(new URL('.', import.meta.url)), root = join(here, '../..')
const made = mkdtempSync(join(tmpdir(), 'harnex-art-')), sample = join(made, 'sample')
const wait = (ms) => new Promise((done) => setTimeout(done, ms))
const edge = process.env.EDGE ?? 'C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe'

execSync(`npx vite build --mode sample --outDir "${sample}" --emptyOutDir`, { cwd: join(root, 'frontend'), stdio: 'ignore' })
const types = { '.html': 'text/html', '.js': 'text/javascript', '.css': 'text/css', '.svg': 'image/svg+xml', '.woff2': 'font/woff2' }
const server = createServer((asked, answer) => {
  const path = asked.url.split('?')[0]
  if (path === '/blank') return answer.writeHead(200, { 'content-type': 'text/html' }).end('')
  try { const file = readFileSync(join(sample, path === '/' ? 'index.html' : path)); answer.writeHead(200, { 'content-type': types[extname(path)] ?? 'text/html' }).end(file) } catch { answer.writeHead(404).end() }
})
await new Promise((done) => server.listen(0, '127.0.0.1', done))
const site = `http://127.0.0.1:${server.address().port}`

const browser = spawn(edge, ['--headless=new', '--remote-debugging-port=9472', `--user-data-dir=${join(made, 'edge')}`, '--hide-scrollbars', '--no-first-run', `${site}/blank`], { stdio: 'ignore' })
let page
while (!page) { try { page = (await (await fetch('http://127.0.0.1:9472/json')).json()).find(({ url }) => url.startsWith(site)) } catch {} await wait(100) }
const line = new WebSocket(page.webSocketDebuggerUrl), waits = new Map()
await new Promise((done) => (line.onopen = done))
line.onmessage = ({ data }) => { const { id, result } = JSON.parse(data); waits.get(id)?.(result) }
const send = (method, params = {}) => new Promise((done) => { const id = waits.size + 1; waits.set(id, done); line.send(JSON.stringify({ id, method, params })) })
const run = async (expression) => (await send('Runtime.evaluate', { expression, awaitPromise: true, returnByValue: true })).result?.value
const size = (width, height) => send('Emulation.setDeviceMetricsOverride', { width, height, deviceScaleFactor: 2, mobile: false })
const photo = async () => (await send('Page.captureScreenshot', { format: 'png' })).data
const draw = async (name, width, height, body) => {
  await send('Page.navigate', { url: `${site}/blank` }); await wait(300); await size(width, height)
  await run(`document.body.style.cssText='margin:0;background:#000;overflow:hidden';document.body.innerHTML=${JSON.stringify(body)};Promise.all([...document.images].map((image)=>image.decode()))`)
  writeFileSync(join(here, 'art', `${name}.png`), Buffer.from(await photo(), 'base64'))
}

/** The app stands in the picture as in docs/media/og.png and goes on past the edges. `left` is what is cut from it. */
const scene = async (name, tab, left = 0) => {
  await size(1180, 860); await send('Page.navigate', { url: site }); await wait(4500)
  if (tab) { await run(`[...document.querySelectorAll('button')].find((key) => key.textContent.trim().startsWith('${tab}')).click()`); await wait(1800) }
  const app = await photo()
  await draw(name, 500, 540, `<div style="position:absolute;left:28px;top:44px;width:900px;height:640px;border-radius:14px;overflow:hidden;box-shadow:0 0 0 1px #363636"><img style="position:absolute;left:${-left * 0.68}px;top:0;width:${1180 * 0.68}px" src="data:image/png;base64,${app}"></div>`)
}
await scene('start', '')
await scene('installing', 'Canvas', 230)
await scene('ready', 'Changes', 230)

/** The whole window, for the README. */
const whole = async (name, tab) => {
  await size(1280, 800); await send('Page.navigate', { url: site }); await wait(4500)
  await run(`[...document.querySelectorAll('button')].find((key) => key.textContent.trim().startsWith('${tab}')).click()`); await wait(1800)
  writeFileSync(join(root, 'docs/media', `${name}.png`), Buffer.from(await photo(), 'base64'))
}
await whole('canvas', 'Canvas')
await whole('changes', 'Changes')

const logo = readFileSync(join(root, 'docs/media/logo.svg'), 'utf8')
await draw('logo', 40, 40, logo.replace('<svg ', '<svg style="display:block" width="40" height="40" '))
// Only the knot, large and quiet, for when Harnex goes.
await draw('gone', 500, 540, logo.replace('<svg ', '<svg style="position:absolute;left:-10px;top:-70px" width="680" height="680" ').replace(/<rect[^>]*>/, '').replace('#f3f0e8', '#1a1a1a'))

const box = (on) => `<div style="width:20px;height:20px;border-radius:7px;background:${on ? '#f0461f' : '#363636'}">${on ? '<svg width="20" height="20" fill="none" stroke="#000" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round"><path d="M5.5 10.4l3 3 6-6.6"/></svg>' : ''}</div>`
await draw('on', 20, 20, box(true)); await draw('off', 20, 20, box(false))
for (const [name, colour] of [['button', '#f0461f'], ['button-over', '#ff6a45']]) await draw(name, 344, 48, `<div style="height:48px;border-radius:15px;background:${colour}"></div>`)

await send('Browser.close'); server.close(); await wait(800)
try { rmSync(made, { recursive: true, force: true }) } catch {}
process.exit()
