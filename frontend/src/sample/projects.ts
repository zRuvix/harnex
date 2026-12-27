/** Sample projects, for trying the app without any agents. */
import './apps'
import { YOU, foundOf, makeAgent, type Agent, type Id } from '../crew'
import { PROJECTS, agentNode, chain, lay, wide, wire, type Project } from '../data/projects'
import type { Line, Node } from '../store'
import { ATLAS_CHANGES, SHOP_CHANGES } from './changes'
import { ATLAS_FILES } from './files'

const make = (id: Id, app: string, title: string, more: Partial<Agent> = {}): Agent => makeAgent(foundOf(app)!, `${id}-${title.length}`, [], { id, title, most: 400, ...more })
/** Lines with their minutes: `>` is something it said on the way. */
const lines = (all: [number, string][]): Line[] => all.map(([at, text]) => (text.startsWith('>') ? { at, text: text.slice(1), said: true } : { at, text }))

const crew = [
  make('claude', 'claude', 'Dark mode for settings', { most: 900 }),
  make('codex', 'codex', 'Login sends people to the start page', { may: { read: true, write: true, run: true, web: true, give: false } }),
  make('agy', 'antigravity', 'Try the settings page in a browser'),
  make('open', 'opencode', 'Speed up the first load on a phone'),
]
const file = (id: number, x: number, y: number): Node => ({ id: `file-${id}`, kind: 'file', x, y, w: 192, h: 168, more: 0 })

export const ATLAS: Project = {
  id: 'atlas', name: 'atlas-app', path: '~/code/atlas-app', about: 'A map app for hikers', state: 'running', when: 0,
  agents: crew,
  nodes: [...(wide ? [agentNode('claude', 0, 0), agentNode('codex', 456, 0), agentNode('agy', 0, 408), agentNode('open', 456, 408), file(2, 264, 768)] : [...lay(crew), file(2, 48, 1368)])],
  wires: [wire('claude', 'codex'), wire('claude', 'agy'), wire('codex', 'open')],
  tasks: [
    { id: 11, title: 'Move the readme to the new names', owner: 'open', done: 1, end: -42, trail: [{ by: YOU, to: 'open', at: -51 }] },
    { id: 12, title: 'Take out the old map style', owner: 'codex', done: 1, end: -30, trail: [{ by: YOU, to: 'codex', at: -38 }] },
    { id: 13, title: 'Write the release note', owner: null, done: 0, note: 'Short. What changed, and nothing about how.', trail: [] },
  ],
  logs: {
    claude: lines([[-9, 'Read src/theme.ts'], [-8.8, 'Read src/pages/Settings.tsx'], [-8.6, 'Read src/styles/dark.css'], [-8.4, '>The theme is a constant today, so it cannot follow the system. I will make it a hook and keep the choice.'], [-7.6, 'Changed src/theme.ts'], [-7, 'Changed src/ui/ThemeSwitch.tsx'], [-6.4, 'Changed src/pages/Settings.tsx']]),
    codex: lines([[-24, 'Read src/auth/redirect.ts'], [-23.7, 'Ran git log -10 -- src/auth'], [-23, '>The page they wanted is thrown away three weeks ago, in the commit that added single sign-on.'], [-22, 'Changed src/auth/redirect.ts'], [-20, 'Ran npm test'], [-15, 'Ran npm test']]),
    agy: lines([[-6.6, 'Opened http://localhost:3000/settings'], [-6.2, 'Read the page, 14 things to press'], [-5.6, 'Took a picture of localhost']]),
    open: lines([[-12, 'Ran npm run build'], [-11.4, 'Read vite.config.ts'], [-10.8, '>The map library is 610 KB and loads on every page, even on the start page.'], [-9.7, 'Changed src/map/index.ts'], [-9, 'Ran npm run build']]),
  },
  plans: { claude: [{ text: 'Read how the theme works today', done: true }, { text: 'Make it a hook that remembers', done: true }, { text: 'Build the switch', done: true }, { text: 'Check the small text on every page', done: false }, { text: 'Run the tests', done: false }] },
  talk: [
    { id: 51, at: -24.5, kind: 'say', from: YOU, to: 'codex', text: 'Login sends people to the start page. Find out why and fix it.', typing: false },
    { id: 52, at: -19, kind: 'say', from: 'codex', to: YOU, text: 'Fixed. After signing in, people get back to the page they wanted.\n\n- `afterLogin` threw the address away and always went to `/`\n- It now takes `next`, and **only when it starts with a slash**, so nobody can be sent to another site\n- 38 tests pass, and I added two for links from outside', typing: false },
    { id: 53, at: -16, kind: 'say', from: YOU, to: 'codex', text: 'Nice. It also waits a second before it moves on. Is that needed?', typing: false },
    { id: 54, at: -14.2, kind: 'say', from: 'codex', to: YOU, text: 'No. It was there for an animation that is gone. It waits 200 ms now, which is only as long as the check mark takes.', typing: false },
    { id: 55, at: -12.4, kind: 'say', from: YOU, to: 'open', text: 'The first load takes four seconds on a phone. Get it under two.', typing: false },
    { id: 56, at: -9.4, kind: 'say', from: YOU, to: 'claude', text: 'Settings needs a dark mode. It should follow the system unless people choose something else.', typing: false },
    { id: 57, at: -8.2, kind: 'share', from: 'agy', to: 'claude', file: 2, name: 'three-greys.png', mime: 'image/png', text: 'The middle one is the darkest that small text can still be read on.' },
    { id: 58, at: -6.8, kind: 'say', from: YOU, to: 'agy', text: 'Open the settings page and try it the way an impatient person would.', typing: false },
    { id: 59, at: -5.4, kind: 'say', from: 'agy', to: YOU, text: 'I went through it once in the light. Everything can be reached with the keyboard. I look again as soon as the dark one is in.', typing: false },
  ],
  changes: ATLAS_CHANGES,
  files: ATLAS_FILES,
  facts: [{ key: 'How to start it', text: 'npm run dev, then open localhost:3000', by: 'codex', at: -23 }, { key: 'Colors', text: 'Only from src/theme.ts. Never write one into a component.', by: YOU, at: -60 }],
}

const shop = [make('shop-claude', 'claude', 'Stop stock going below zero'), make('shop-codex', 'codex', 'Limit how often you can sign in'), make('shop-gem', 'gemini', 'Read the payment docs')]
const docs = [make('docs-gem', 'gemini', 'A page on offline maps'), make('docs-claude', 'claude', 'Make the help pages shorter')]
const game = [make('game-claude', 'claude', 'Levels where the water rises'), make('game-cursor', 'cursor', 'A map editor in the pause menu'), make('game-codex', 'codex', 'Tiles for wet stone'), make('game-pi', 'pi', 'Balance the second key')]
const chained = (agents: Agent[]) => chain(agents.map(({ id }) => id))
const said = (id: number, at: number, from: Id, to: Id, text: string) => ({ id, at, kind: 'say' as const, from, to, text, typing: false })

PROJECTS.push(
  ATLAS,
  {
    id: 'shop', name: 'shop-api', path: '~/code/shop-api', about: 'Orders and stock for a small shop', state: 'paused', when: -95, agents: shop, wires: chained(shop), nodes: lay(shop), tasks: [],
    logs: { 'shop-claude': lines([[-117, 'Read orders/place.go'], [-112, 'Changed orders/place.go'], [-104, 'Ran go test ./...']]), 'shop-codex': lines([[-108, 'Read auth/session.go'], [-101, 'Changed auth/limit.go']]) },
    talk: [said(61, -118, YOU, 'shop-claude', 'Two people can buy the last item. Make that impossible.'), said(62, -103, 'shop-claude', YOU, 'Done. It checks and takes in one step now, inside the database. 112 tests pass.'), said(63, -109, YOU, 'shop-codex', 'Limit how often somebody can try to sign in.'), said(64, -97, 'shop-codex', YOU, 'Five tries, and then a minute of waiting. It counts by address and by name.')],
    changes: SHOP_CHANGES,
  },
  {
    id: 'docs', name: 'atlas-docs', path: '~/code/atlas-docs', about: 'Help pages for the map app', state: 'finished', when: -1500, agents: docs, wires: chained(docs), nodes: lay(docs), tasks: [],
    logs: { 'docs-gem': lines([[-1541, 'Read 14 files'], [-1512, 'Added offline-maps.md']]) },
    talk: [said(71, -1560, YOU, 'docs-gem', 'Write a page on offline maps.'), said(72, -1501, 'docs-gem', YOU, 'The page is done. It takes two minutes to read.')], changes: [],
  },
  {
    id: 'game', name: 'tiny-dungeon', path: '~/games/tiny-dungeon', about: 'A dungeon that builds itself', state: 'paused', when: -4400, agents: game, wires: chained(game), nodes: lay(game), tasks: [],
    logs: { 'game-claude': lines([[-4430, 'Added levels/water-06.json']]) },
    talk: [said(81, -4460, YOU, 'game-claude', 'What if the water rises while you think?'), said(82, -4402, 'game-claude', YOU, 'Six levels do that now. The water rises every ten turns. I drowned eleven times, and I like it.')], changes: [],
  },
)
