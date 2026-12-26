/** What the sample agents changed. */
import type { Change } from '../data/changes'

export const ATLAS_CHANGES: Change[] = [
  {
    id: 'c-switch', by: 'claude', title: 'Theme switch in settings', why: 'You asked for a dark mode. This adds the switch and remembers the choice.', at: -6, state: 'open',
    checks: [{ name: '41 tests pass', ok: true }, { name: 'Builds', ok: true }],
    files: [
      { path: 'src/ui/ThemeSwitch.tsx', size: 34, parts: [
        { id: 's1', at: 1, about: 'A new switch with three choices', lines: ["+import { useTheme } from '../theme'", '+', "+const CHOICES = ['Light', 'Dark', 'System']", '+', '+export function ThemeSwitch() {', '+  const [theme, setTheme] = useTheme()', '+  return (', '+    <fieldset className="choices">', '+      {CHOICES.map((name) => (', '+        <label key={name}>', '+          <input type="radio" name="theme"', '+            checked={theme === name}', '+            onChange={() => setTheme(name)} />', '+          {name}', '+        </label>', '+      ))}', '+    </fieldset>', '+  )', '+}'] },
      ] },
      { path: 'src/theme.ts', size: 58, parts: [
        { id: 's2', at: 12, about: 'Keeps the choice after a restart', lines: [' export function useTheme() {', "-  const [theme, set] = useState('Light')", "+  const [theme, set] = useState(() => localStorage.getItem('theme') ?? 'System')", ' ', '+  useEffect(() => {', "+    localStorage.setItem('theme', theme)", '+    document.documentElement.dataset.theme = theme', '+  }, [theme])', '+', '   return [theme, set] as const', ' }'] },
        { id: 's3', at: 41, about: 'Takes out a color nobody used', lines: [' export const colors = {', "   card: '#1a1a1a',", "-  cardOld: '#222831',", "   text: '#ffffff',", ' }'] },
      ] },
      { path: 'src/pages/Settings.tsx', size: 96, parts: [
        { id: 's4', at: 27, about: 'Puts the switch under Look', lines: ['   <Section title="Look">', '     <TextSize />', '+    <ThemeSwitch />', '   </Section>'] },
      ] },
    ],
  },
  {
    id: 'c-login', by: 'codex', title: 'Login goes back to the right page', why: 'After signing in, people landed on the start page and not where they were going.', at: -14, state: 'open',
    checks: [{ name: '38 tests pass', ok: true }, { name: 'One test is slow', ok: false }],
    files: [
      { path: 'src/auth/redirect.ts', size: 40, parts: [
        { id: 'l1', at: 8, about: 'Remembers where they were going', lines: [' export function afterLogin(url: URL) {', "-  return '/'", "+  const next = url.searchParams.get('next')", "+  return next?.startsWith('/') ? next : '/'", ' }'] },
        { id: 'l2', at: 22, about: 'Waits a little less before it moves on', lines: [' const moveOn = async (to: string) => {', '-  await wait(1200)', '+  await wait(200)', '   router.push(to)', ' }'] },
      ] },
    ],
  },
  {
    id: 'c-load', by: 'open', title: 'The map only loads when it is needed', why: 'It was 610 KB on every page. The start page now loads in 1.4 seconds on a slow phone.', at: -8.5, state: 'open',
    checks: [{ name: 'Builds', ok: true }],
    files: [
      { path: 'src/map/index.ts', size: 30, parts: [
        { id: 'm1', at: 1, about: 'Loads the map with the first page that shows one', lines: ["-import { MapView } from './MapView'", "+import { lazy } from 'react'", '+', "+const MapView = lazy(() => import('./MapView'))", ' ', ' export { MapView }'] },
      ] },
      { path: 'src/theme.ts', size: 58, parts: [
        { id: 'm2', at: 2, about: 'Reads the colors without the map', lines: ["-import { mapColors } from './map'", "+import { mapColors } from './map/colors'"] },
      ] },
    ],
  },
]

export const SHOP_CHANGES: Change[] = [
  {
    id: 'c-stock', by: 'shop-claude', title: 'Stock can no longer go below zero', why: 'Two orders at the same moment could sell the last item twice.', at: -95, state: 'open',
    checks: [{ name: '112 tests pass', ok: true }],
    files: [
      { path: 'orders/place.go', size: 120, parts: [
        { id: 'o1', at: 54, about: 'Checks and takes in one step', lines: [' func Place(ctx context.Context, o Order) error {', '-  if stock(o.Item) < o.Count {', '-    return ErrSoldOut', '-  }', '-  return take(o.Item, o.Count)', '+  ok, err := db.TakeIfThere(ctx, o.Item, o.Count)', '+  if err != nil {', '+    return err', '+  }', '+  if !ok {', '+    return ErrSoldOut', '+  }', '+  return nil', ' }'] },
      ] },
    ],
  },
]
