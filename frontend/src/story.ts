/**
 * What agents do, and what the person tells them to do.
 *
 * There are two of these with the same functions: `live/story` sends everything to Harnex, where
 * real agents take it up, and `sample/story` plays out what they might do, so that every part of
 * the app can be tried without one.
 */
import type { Id } from './crew'
import { link } from './live/link'
import { live } from './live/story'
import { sample } from './sample/story'
import type { Todo } from './store'

/** `always` also counts for the next times. Words answer a question that wants more than a yes. */
export type Answer = 'yes' | 'always' | 'no' | { words: string }

export interface Story {
  start(): Promise<void>
  tell(to: Id, text: string, files?: number[]): Promise<void>
  give(to: Id, text: string, files?: number[]): Promise<void>
  /** Ends what it is doing right now. */
  stop(id: Id): void
  /** One gets what another one has changed so far. */
  bring(from: Id, to: Id): Promise<void>
  /** A task that nobody had goes to somebody. */
  assign(id: number, to: Id): void
  /** A task goes from one to another. */
  pass(id: number, to: Id): void
  finish(id: number): void
  reply(ask: number, how: Answer): void
  /** A file goes from one to another. */
  share(from: Id, to: Id, file: number, text?: string): Promise<void>
  isWorking(id: number): boolean
  /** Minutes until it should be done, when anybody can tell. */
  leftOf(id: number): number | null
  stepsFor(title: string): Todo[]
  /** Shows again what it does when nothing else goes on. */
  free(id: Id): void
  /** It is unplugged, so its question needs no answer any more. */
  drop(id: Id): void
  dropAll(): void
  /** Another project was opened: what was going on in it goes on. */
  resume(): void
}

const one = (): Story => (link.on ? live : sample)
const through = <K extends keyof Story>(name: K) => ((...all: never[]) => (one()[name] as (...all: never[]) => unknown)(...all)) as unknown as Story[K]

export const start = through('start')
export const tell = through('tell')
export const give = through('give')
export const stop = through('stop')
export const bring = through('bring')
export const assign = through('assign')
export const pass = through('pass')
export const finish = through('finish')
export const reply = through('reply')
export const share = through('share')
export const isWorking = through('isWorking')
export const leftOf = through('leftOf')
export const stepsFor = through('stepsFor')
export const free = through('free')
export const drop = through('drop')
export const dropAll = through('dropAll')
export const resume = through('resume')
