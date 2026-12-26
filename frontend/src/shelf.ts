/** What the person does with shared files and with what everybody knows. */
import { YOU, type Id } from './crew'
import { minute } from './clock'
import { link } from './live/link'
import { fileFrom, type RawFile } from './live/shape'
import { act, at } from './live/sync'
import { get, newId, set, type SharedFile } from './store'
import { share } from './story'

const MOST = 32 * 1024 * 1024

/** Puts files from the person's computer on the shelf. Gives back their numbers. */
export async function addFiles(files: Iterable<File>, to?: Id): Promise<number[]> {
  const made: number[] = []
  for (const file of files) {
    if (file.size > MOST) { set({ trouble: `${file.name} is larger than 32 MB, so agents cannot take it.` }); continue }
    if (link.on) {
      const { project } = get()
      const raw = await act<RawFile>('POST', at(`/files?name=${encodeURIComponent(file.name)}`), file)
      if (!raw || project !== get().project) continue
      const here = fileFrom(project, raw)
      set(({ files }) => ({ files: files.some(({ id }) => id === here.id) ? files : [...files, here] }))
      made.push(raw.id)
    } else {
      const mime = file.type || (/\.(md|txt|csv|log|json|ts|js|rs|py)$/i.test(file.name) ? 'text/plain' : 'application/octet-stream')
      const src = await new Promise<string>((give) => { const reader = new FileReader(); reader.onload = () => give(String(reader.result)); reader.readAsDataURL(file) })
      const picture = await new Promise<{ w: number; h: number } | null>((give) => { if (!mime.startsWith('image/')) { give(null); return } const image = new Image(); image.onload = () => give({ w: image.naturalWidth, h: image.naturalHeight }); image.onerror = () => give(null); image.src = src })
      const here: SharedFile = { id: newId(), name: file.name, mime, size: file.size, by: YOU, to: [], at: minute(), note: '', ...picture, src, words: mime.startsWith('text/') ? await file.slice(0, 60_000).text() : undefined }
      set(({ files }) => ({ files: [...files, here] }))
      made.push(here.id)
    }
  }
  if (to) for (const id of made) void share(YOU, to, id)
  return made
}

export function removeFile(id: number) {
  if (link.on) void act('DELETE', at(`/files/${id}`))
  set(({ files, file }) => ({ files: files.filter((each) => each.id !== id), file: file === id ? null : file }))
}

/** Reads what is in a text, once. */
export async function readWords(file: SharedFile) {
  if (file.words !== undefined || file.size > 400_000 || !/^text\/|json|xml|javascript/.test(file.mime)) return
  const words = await fetch(file.src).then((answer) => (answer.ok ? answer.text() : ''), () => '')
  set(({ files }) => ({ files: files.map((each) => (each.id === file.id ? { ...each, words } : each)) }))
}

/** An empty text takes it out. */
export function writeFact(key: string, text: string, old?: string) {
  if (old && old !== key) writeFact(old, '')
  if (!key.trim()) return
  if (link.on) void act('PUT', at('/facts'), { key, text })
  set(({ facts }) => { const rest = facts.filter((fact) => fact.key !== key); return { facts: text.trim() ? [...rest, { key, text, by: YOU, at: minute() }] : rest } })
}
