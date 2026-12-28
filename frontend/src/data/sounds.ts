/** Which sounds there are, and how they are set until somebody changes it. */
export type SoundName = 'ask' | 'done' | 'fail' | 'sent' | 'team' | 'canvas'
export type SoundStyle = 'soft' | 'glass' | 'wood' | 'retro'
export interface Sounds {
  on: boolean
  /** From 0 to 100. */
  volume: number
  style: SoundStyle
  /** News is only heard while the person looks at something else. */
  away: boolean
  each: Record<SoundName, boolean>
}
/** What calls the person is on. What only goes with a click is there for those who like it. */
export const SOUNDS: Sounds = { on: true, volume: 60, style: 'soft', away: false, each: { ask: true, done: true, fail: true, sent: false, team: false, canvas: false } }
/** What was saved may be from an older Harnex, with fewer sounds. */
export const soundsFrom = (saved?: Partial<Sounds> | null): Sounds => ({ ...SOUNDS, ...saved, each: { ...SOUNDS.each, ...saved?.each } })
