/** The sounds of Harnex. All of them are made here, note by note, so there are no files to load. */
import { get } from './store'
import type { SoundName, SoundStyle } from './data/sounds'

type Tune = SoundName | 'off'
/** Each note is how many half steps it is over the A in the middle, when it begins, and how loud it is. */
const TUNES: Record<Tune, [step: number, at: number, loud: number][]> = {
  ask: [[7, 0, 0.8], [12, 0.13, 1], [7, 0.42, 0.55], [12, 0.55, 0.7]],
  done: [[3, 0, 0.75], [7, 0.1, 0.8], [15, 0.2, 1]],
  fail: [[3, 0, 1], [-2, 0.17, 1]],
  sent: [[15, 0, 0.5], [19, 0.05, 0.4]],
  team: [[19, 0, 0.35]],
  canvas: [[-2, 0, 0.6], [5, 0.07, 0.6]],
  off: [[5, 0, 0.6], [-2, 0.07, 0.6]],
}

/** One wave that rises at once and fades away. */
function wave(on: BaseAudioContext, to: AudioNode, type: OscillatorType, pitch: number, at: number, seconds: number, loud: number, rise = 0.006) {
  const wave = on.createOscillator()
  const gain = on.createGain()
  wave.type = type
  wave.frequency.value = pitch
  gain.gain.setValueAtTime(0, at)
  gain.gain.linearRampToValueAtTime(loud, at + rise)
  gain.gain.setTargetAtTime(0, at + rise, seconds / 5)
  wave.connect(gain).connect(to)
  wave.start(at)
  wave.stop(at + rise + seconds)
  return wave
}
/** How one note sounds. They are all about as loud as each other. */
const VOICES: Record<SoundStyle, (on: BaseAudioContext, to: AudioNode, pitch: number, at: number, loud: number) => void> = {
  soft: (on, to, pitch, at, loud) => {
    wave(on, to, 'sine', pitch, at, 0.55, loud * 0.5, 0.014)
    wave(on, to, 'sine', pitch * 2, at, 0.3, loud * 0.09, 0.014)
  },
  glass: (on, to, pitch, at, loud) => {
    // A bell: one wave shakes the pitch of another, and calms down faster than it.
    const shake = on.createGain()
    wave(on, to, 'sine', pitch * 2, at, 1.1, loud * 0.34, 0.003)
    const bell = wave(on, to, 'sine', pitch, at, 0.9, loud * 0.2, 0.003)
    shake.connect(bell.frequency)
    wave(on, shake, 'sine', pitch * 3.5, at, 0.5, pitch * 1.6, 0.002)
  },
  wood: (on, to, pitch, at, loud) => {
    wave(on, to, 'sine', pitch, at, 0.26, loud * 0.62, 0.002)
    wave(on, to, 'sine', pitch * 3.93, at, 0.07, loud * 0.26, 0.001)
    wave(on, to, 'triangle', pitch * 0.5, at, 0.12, loud * 0.2, 0.002)
  },
  retro: (on, to, pitch, at, loud) => {
    const low = on.createBiquadFilter()
    low.type = 'lowpass'
    low.frequency.value = 3200
    low.connect(to)
    wave(on, low, 'square', pitch, at, 0.24, loud * 0.42, 0.002)
  },
}

/** Puts a tune down on something that plays or records, and says how long it takes. */
export function put(on: BaseAudioContext, tune: Tune, style: SoundStyle, volume: number, at = on.currentTime) {
  const all = on.createGain()
  // Ears hear loudness by its square.
  all.gain.value = (volume / 100) ** 2 * 0.9
  all.connect(on.destination)
  for (const [step, later, loud] of TUNES[tune]) VOICES[style](on, all, 440 * 2 ** (step / 12), at + later, loud)
  return TUNES[tune].at(-1)![1] + 1.3
}

let context: AudioContext | undefined
let rest = 0
async function play(tune: Tune, style = get().sounds.style, volume = get().sounds.volume) {
  if (!volume) return
  try {
    context ??= new AudioContext()
    clearTimeout(rest)
    // Before the first click on the page a browser plays nothing. Then it is better left out than late.
    if (context.state !== 'running') await Promise.race([context.resume(), new Promise((go) => setTimeout(go, 400))])
    if ((context.state as string) !== 'running') return
    const seconds = put(context, tune, style, volume, context.currentTime + 0.02)
    clearTimeout(rest)
    // A context that goes on keeps the sound card awake.
    rest = window.setTimeout(() => void context?.suspend(), seconds * 1000 + 500)
  } catch { /* There is nothing to hear it with. */ }
}

/** The same thing twice at once is heard once: an answer and the task it ends, or many agents together. */
const TOGETHER = 1500
const last: Partial<Record<Tune, number>> = {}
function heard(name: SoundName, tune: Tune = name, apart = TOGETHER) {
  const { on, each, away } = get().sounds
  if (!on || !each[name]) return
  if (away && (name === 'ask' || name === 'done' || name === 'fail') && document.hasFocus()) return
  const now = performance.now()
  if (now - (last[tune] ?? -Infinity) < apart) return
  last[tune] = now
  void play(tune)
}

export const sfx = {
  ask: () => heard('ask'),
  done: () => heard('done'),
  fail: () => heard('fail'),
  sent: () => heard('sent', 'sent', 100),
  team: () => heard('team', 'team', 250),
  plug: () => heard('canvas', 'canvas', 100),
  unplug: () => heard('canvas', 'off', 100),
}

/** For trying one out. It is heard whatever is switched off. */
export const tryOut = (name: SoundName, style?: SoundStyle, volume?: number) => void play(name, style, volume)
