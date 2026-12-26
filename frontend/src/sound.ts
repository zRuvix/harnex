/** Small synthesized sounds. Off until somebody turns them on. */
import { get } from './store'

let context: AudioContext | undefined

function tone(from: number, to: number, seconds: number, volume = 0.12, delay = 0, type: OscillatorType = 'sine') {
  if (!get().sound) return
  context ??= new AudioContext()
  const at = context.currentTime + delay
  const oscillator = context.createOscillator()
  const gain = context.createGain()
  oscillator.type = type
  oscillator.frequency.setValueAtTime(from, at)
  oscillator.frequency.exponentialRampToValueAtTime(to, at + seconds)
  gain.gain.setValueAtTime(0.0001, at)
  gain.gain.exponentialRampToValueAtTime(volume, at + 0.012)
  gain.gain.exponentialRampToValueAtTime(0.0001, at + seconds)
  oscillator.connect(gain).connect(context.destination)
  oscillator.start(at)
  oscillator.stop(at + seconds + 0.02)
}

export const sfx = {
  pop: () => tone(320, 760, 0.09, 0.08),
  key: () => tone(210, 150, 0.05, 0.06, 0, 'triangle'),
  blow: () => tone(180, 420, 0.16, 0.06),
  gulp: () => { tone(420, 130, 0.13, 0.14); tone(120, 330, 0.12, 0.12, 0.14) },
  plug: () => { tone(140, 60, 0.09, 0.2, 0, 'triangle'); tone(260, 520, 0.16, 0.08, 0.12); tone(390, 780, 0.2, 0.08, 0.24) },
  unplug: () => { tone(520, 180, 0.2, 0.1); tone(90, 50, 0.1, 0.14, 0.16, 'triangle') },
  done: () => [523, 659, 784].forEach((note, i) => tone(note, note * 1.01, 0.2, 0.07, i * 0.08)),
}
