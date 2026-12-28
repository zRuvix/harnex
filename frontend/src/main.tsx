import { createRoot } from 'react-dom/client'
import '@fontsource-variable/onest/wght.css'
import '@fontsource-variable/geist-mono/wght.css'
import './styles/app.css'
import './styles/canvas.css'
import './styles/chat.css'
import './styles/pages.css'
import './styles/shared.css'
import App from './App'
import { board } from './canvas/board'
import { camera } from './canvas/camera'
import { go, hideNew, openProject } from './desk'
import { connect } from './live/link'
import { loadHarnesses, watchPlans } from './data/harnesses'
import { begin } from './live/begin'
import { leadThere } from './live/alerts'
import { Tips } from './parts/Tips'
import { WindowKeys } from './parts/WindowKeys'
import { get } from './store'

// Lets the check scripts see what the canvas holds. Not in a normal build.
if (import.meta.env.MODE === 'check') Object.assign(window, { app: { get, camera, go, openProject, board } })

const root = createRoot(document.getElementById('root')!)
try {
  await connect()
  await begin()
  hideNew()
  leadThere()
  void loadHarnesses().then(watchPlans)
  root.render(<><App /><WindowKeys /><Tips /></>)
} catch (why) {
  root.render(<><main className="shut" data-tauri-drag-region="deep"><h1>Harnex</h1><p>{why instanceof Error ? why.message : String(why)}</p></main><WindowKeys /><Tips /></>)
}
