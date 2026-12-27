/** Files of the project, to look at: in the chat, in what changed and on the page with all files. */
import { useEffect, useState } from 'react'
import type { Id } from '../crew'
import { PROJECTS } from '../data/projects'
import { go } from '../desk'
import { Icon, type IconName } from '../icons'
import { link } from '../live/link'
import { get } from '../store'

const KINDS = { picture: /\.(png|jpe?g|gif|webp|avif|bmp|ico|svg)$/i, video: /\.(mp4|m4v|webm|mov|ogv)$/i, sound: /\.(mp3|wav|ogg|oga|m4a|flac)$/i }
type Seen = keyof typeof KINDS
/** What it is besides text. */
export const seenAs = (path: string) => (Object.keys(KINDS) as Seen[]).find((kind) => KINDS[kind].test(path))
export const iconOf = (path: string): IconName => { const kind = seenAs(path); return kind === 'picture' ? 'picture' : kind ? 'play' : /\.(tsx?|jsx?|mjs|cjs|rs|py|go|java|kt|swift|c|h|cpp|cs|rb|php|html?|css|scss|vue|svelte|json|ya?ml|toml|sh|ps1|sql|glsl)$/i.test(path) ? 'code' : 'file' }
/** With `by` it is the one in the copy of that agent, as long as there is one. */
export const srcOf = (path: string, by?: Id) => `/api/projects/${get().project}/tree/file?path=${encodeURIComponent(path)}${by ? `&by=${encodeURIComponent(by)}` : ''}`

/** The file of the project that a link means, or nothing for one that leads elsewhere. */
export function pathFrom(target: string): string | null {
  let path = target.trim().replace(/^<|>$/g, '').replace(/^file:\/+(?=[a-z]:)/i, '').replace(/^file:\/\//i, '')
  if (!path || path.startsWith('#') || /^[a-z][a-z\d+.-]+:/i.test(path)) return null
  try { path = decodeURIComponent(path) } catch { /* A percent sign that is only that. */ }
  path = path.replace(/\\/g, '/').replace(/#L?\d.*$/, '').replace(/(?<=.):\d+(:\d+)?$/, '').replace(/^\/(?=[a-z]:\/)/i, '')
  const root = PROJECTS.find(({ id }) => id === get().project)?.path.replace(/\\/g, '/').replace(/\/$/, '')
  if (root && path.toLowerCase().startsWith(`${root.toLowerCase()}/`)) path = path.slice(root.length + 1)
  // A whole path into the copy of an agent.
  else if (/^([a-z]:)?\//i.test(path)) path = path.replace(/^.*\/copies\/[^/]+\//, '')
  return path.replace(/^(\.\/)+/, '') || null
}
export const openPath = (path: string, by?: Id) => void go('shared', { place: { path, by }, file: null })

/** A picture, a film or a sound. One that is not there takes no room. */
export function Media({ path, by, name, small, onOpen }: { path: string; by?: Id; name?: string; small?: boolean; onOpen?: () => void }) {
  const [gone, setGone] = useState(false)
  const kind = seenAs(path)
  const src = srcOf(path, by)
  useEffect(() => setGone(false), [src])
  if (!link.on || !kind || gone) return null
  const lost = () => setGone(true)
  const label = name || path.split('/').at(-1)!
  if (small) return kind === 'sound' ? null : <button type="button" className="thumb" title={path} aria-label={`Open ${path}`} onClick={onOpen ?? (() => openPath(path, by))}>{kind === 'picture' ? <img src={src} alt="" loading="lazy" draggable={false} onError={lost} /> : <><video src={src} preload="metadata" muted onError={lost} /><Icon name="play" size={16} /></>}</button>
  if (kind === 'video') return <video className="shot" src={src} controls playsInline preload="metadata" aria-label={label} onError={lost} />
  if (kind === 'sound') return <audio className="shot-sound" src={src} controls preload="metadata" aria-label={label} onError={lost} />
  return <button type="button" className="shot" title="Open it" onClick={onOpen ?? (() => openPath(path, by))}><img src={src} alt={label} loading="lazy" draggable={false} onError={lost} /></button>
}
