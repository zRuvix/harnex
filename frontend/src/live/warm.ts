/** Starts programs a moment before they are needed, because that is what takes longest. */
import type { Id } from '../crew'
import { ask, link } from './link'
import { at } from './sync'

/** When it does not work, the person hears about it with the first message, and not before. */
const quietly = (path: string) => { if (link.on) void ask('POST', path, {}).catch(() => {}) }

export const warmAgent = (id: Id) => quietly(at(`/agents/${id}/warm`))
export const warmProgram = (app: string) => quietly(`/harnesses/${app}/warm`)
