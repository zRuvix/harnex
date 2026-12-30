/** Filled icons from reicon.dev, and the logos of the programs. Always drawn bare: never on a tile, a circle or a chip. */
import type { ComponentType } from 'react'
import type { IconProps } from 'reicon-react/createIcon'
import { LOGOS, type Logo } from './logos'
import Align from 'reicon-react/icons/AlignLeft3'
import AlignTop from 'reicon-react/icons/AlignTop'
import Back from 'reicon-react/icons/ChevronLeft'
import Chat from 'reicon-react/icons/ChatRound'
import Check from 'reicon-react/icons/Check'
import Code from 'reicon-react/icons/Code'
import Copy from 'reicon-react/icons/Copy'
import Cpu from 'reicon-react/icons/Cpu'
import Pointer from 'reicon-react/icons/Cursor'
import Down from 'reicon-react/icons/ChevronDown'
import File from 'reicon-react/icons/File'
import Folder from 'reicon-react/icons/Folder'
import Full from 'reicon-react/icons/Fullscreen'
import Fit from 'reicon-react/icons/Maximize'
import Gear from 'reicon-react/icons/Gear'
import Globe from 'reicon-react/icons/Globe'
import Hand from 'reicon-react/icons/Hand'
import Link from 'reicon-react/icons/Link'
import Lock from 'reicon-react/icons/Lock'
import Magnet from 'reicon-react/icons/Magnet'
import MapIcon from 'reicon-react/icons/Map'
import Minus from 'reicon-react/icons/Minus'
import Note from 'reicon-react/icons/Stickynote'
import SidebarLeft from 'reicon-react/icons/SidebarLeft'
import AtIcon from 'reicon-react/icons/At'
import Panel from 'reicon-react/icons/SidebarRight'
import Pause from 'reicon-react/icons/Pause'
import Pen from 'reicon-react/icons/Pen2'
import Play from 'reicon-react/icons/Play'
import Plug from 'reicon-react/icons/Plug'
import Plus from 'reicon-react/icons/Plus'
import Redo from 'reicon-react/icons/Redo'
import Right from 'reicon-react/icons/ChevronRight'
import Route from 'reicon-react/icons/Route'
import Send from 'reicon-react/icons/Send'
import Shrink from 'reicon-react/icons/Minimize'
import Sort from 'reicon-react/icons/Hierarchy'
import Sound from 'reicon-react/icons/VolumeHigh'
import Swap from 'reicon-react/icons/ProgrammingArrows'
import Tasks from 'reicon-react/icons/CheckListNotes'
import Trash from 'reicon-react/icons/Trash7'
import Undo from 'reicon-react/icons/Undo'
import User from 'reicon-react/icons/User'
import Xmark from 'reicon-react/icons/Xmark'
import SearchIcon from 'reicon-react/icons/Search'
import BellIcon from 'reicon-react/icons/Bell'
import HouseIcon from 'reicon-react/icons/House'
import ChartBarIcon from 'reicon-react/icons/Chart'
import UsersIcon from 'reicon-react/icons/Users'
import ClockIcon from 'reicon-react/icons/Clock'
import EyeIcon from 'reicon-react/icons/Eye'
import KeyboardIcon from 'reicon-react/icons/Keyboard'
import KeyIcon from 'reicon-react/icons/Key'
import PaletteIcon from 'reicon-react/icons/Palette'
import ShieldIcon from 'reicon-react/icons/Shield'
import SaveIcon from 'reicon-react/icons/Save'
import ArchiveIcon from 'reicon-react/icons/Archive'
import LayersIcon from 'reicon-react/icons/Layers'
import ListIcon from 'reicon-react/icons/List'
import BookOpenIcon from 'reicon-react/icons/BookOpen'
import FlagIcon from 'reicon-react/icons/Flag'
import MoreIcon from 'reicon-react/icons/MoreH'
import TimeBackIcon from 'reicon-react/icons/TimeBack'
import GridIcon from 'reicon-react/icons/Grid'
import RocketIcon from 'reicon-react/icons/Rocket'
import SparkleIcon from 'reicon-react/icons/Sparkle'
import PictureIcon from 'reicon-react/icons/Image'
import BulbIcon from 'reicon-react/icons/Bulb'
import ClipIcon from 'reicon-react/icons/Paperclip'
import DownloadIcon from 'reicon-react/icons/Download'
import TerminalIcon from 'reicon-react/icons/TerminalSquare'
import MicrochipIcon from 'reicon-react/icons/Microchip'
import TelescopeIcon from 'reicon-react/icons/Telescope'
import BranchIcon from 'reicon-react/icons/BranchDown'
import ReloadIcon from 'reicon-react/icons/ArrowRotate'
import OutIcon from 'reicon-react/icons/ArrowToTopRight'
import SlidersIcon from 'reicon-react/icons/Tuning'
import LoginIcon from 'reicon-react/icons/Login'
import BoltIcon from 'reicon-react/icons/Bolt'
import StopIcon from 'reicon-react/icons/Stop'
import AlertIcon from 'reicon-react/icons/AlertTriangle'
import SpeedIcon from 'reicon-react/icons/Gauge'
import ServerIcon from 'reicon-react/icons/Server'
import LookIcon from 'reicon-react/icons/Eye'
import RaceIcon from 'reicon-react/icons/Flag'
import InfoIcon from 'reicon-react/icons/InfoCircle'

const ICONS = {
  info: InfoIcon, server: ServerIcon, race: RaceIcon, eye: LookIcon, droid: MicrochipIcon, auggie: TelescopeIcon, terminal: TerminalIcon,
  speed: SpeedIcon, branch: BranchIcon, reload: ReloadIcon, out: OutIcon, sliders: SlidersIcon, login: LoginIcon, alert: AlertIcon, bolt: BoltIcon, stop: StopIcon, side: SidebarLeft, at: AtIcon,
  align: Align, alignTop: AlignTop, back: Back, chat: Chat, check: Check, code: Code, copy: Copy, cpu: Cpu, pointer: Pointer,
  down: Down, file: File, folder: Folder, full: Full, fit: Fit, gear: Gear, globe: Globe, hand: Hand, link: Link, lock: Lock,
  magnet: Magnet, map: MapIcon, minus: Minus, note: Note, panel: Panel, pause: Pause, pen: Pen, play: Play, plug: Plug, plus: Plus, redo: Redo,
  right: Right, route: Route, send: Send, shrink: Shrink, sort: Sort, sound: Sound, swap: Swap, tasks: Tasks, trash: Trash, undo: Undo, user: User, close: Xmark,
  search: SearchIcon, bell: BellIcon, home: HouseIcon, chart: ChartBarIcon, review: EyeIcon, team: UsersIcon, clock: ClockIcon, keyboard: KeyboardIcon, key: KeyIcon, palette: PaletteIcon, shield: ShieldIcon, save: SaveIcon, archive: ArchiveIcon, layers: LayersIcon, list: ListIcon, book: BookOpenIcon, flag: FlagIcon, more: MoreIcon, reset: TimeBackIcon, table: GridIcon, rocket: RocketIcon, sparkle: SparkleIcon, picture: PictureIcon, bulb: BulbIcon, clip: ClipIcon, download: DownloadIcon,
} satisfies Record<string, ComponentType<IconProps>>

export type IconName = keyof typeof ICONS | Logo
export const known = (name: string): name is IconName => name in ICONS || name in LOGOS

const pictures = new Map<Logo, string>()
function pictureOf(name: Logo) {
  const old = pictures.get(name)
  if (old) return old
  const { box, body } = LOGOS[name]
  const picture = `data:image/svg+xml,${encodeURIComponent(`<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" viewBox="${box}">${body}</svg>`)}`
  pictures.set(name, picture)
  return picture
}

/** The logo of a program keeps its own colors. Everything else is drawn in the color of the words around it. */
/** Icons get smaller with everything else, see `compact.ts`. */
const PART = typeof innerWidth === 'undefined' || innerWidth > 900 ? 0.86 : 1

export function Icon({ name, size: full = 20 }: { name: IconName; size?: number }) {
  const size = Math.round(full * PART)
  if (name in LOGOS) {
    const { box, body } = LOGOS[name as Logo]
    // Those with names inside would mix them up when there are two on a page, so they are pictures. That is also faster.
    if (body.includes('url(#')) return <img className="icon logo" src={pictureOf(name as Logo)} width={size} height={size} alt="" draggable={false} />
    return <svg className="icon logo" viewBox={box} width={size} height={size} aria-hidden="true" dangerouslySetInnerHTML={{ __html: body }} />
  }
  const Drawing = ICONS[name as keyof typeof ICONS]
  return <Drawing weight="Filled" size={size} className="icon" aria-hidden="true" />
}
