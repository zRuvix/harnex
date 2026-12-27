/** What agents changed and the person has not looked at yet. */
import type { Id } from '../crew'

/** A part of a file. Lines start with a space, a plus or a minus. */
export interface Part { id: string; at: number; about: string; lines: string[]; choice?: 'keep' | 'undo' }
export interface Changed { path: string; size: number; parts: Part[]; /** A picture or something else that has no lines. */ binary?: boolean; how?: 'new' | 'gone' | 'changed' }
export interface Change { id: string; by: Id; title: string; why: string; at: number; checks: { name: string; ok: boolean }[]; files: Changed[]; state: 'open' | 'kept' | 'back' | 'undone'; /** The files that keeping it wrote. With them it can be undone. */ wrote?: { path: string }[] }
