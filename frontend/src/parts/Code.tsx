/** Lines of a change. With `notes`, a person can write something to any of them. */
import { memo, useMemo, useRef, useState } from 'react'
import type { Part } from '../data/changes'
import { Icon } from '../icons'
import { get, set, useStore, type LineNote } from '../store'
import { Later, cut, pieces, widest } from './Later'
import { Key } from './Ui'

export const notesOf = (change: string) => get().notes[change] ?? []
const setNotes = (change: string, how: (old: LineNote[]) => LineNote[]) => set(({ notes }) => ({ notes: { ...notes, [change]: how(notes[change] ?? []) } }))
export const dropNotes = (change: string) => set(({ notes }) => { const { [change]: _, ...rest } = notes; return { notes: rest } })

/** The numbers beside the lines. A line that goes away has the one it had before it. */
const numbersOf = ({ at, lines }: Part) => { let line = at; return lines.map((text) => (text[0] === '-' ? line : line++)) }
export const placeOf = ({ from, to }: { from: number; to: number }) => (from === to ? `line ${from}` : `lines ${from} to ${to}`)

/** Everything the person wrote, as one message. The lines come along, because numbers move. */
export const wordsOf = (notes: LineNote[]) => `Please look at ${notes.length === 1 ? 'this' : `these ${notes.length} places`} once more:\n${notes.map(({ path, place, lines, text }, i) => `\n${i + 1}. ${path}, ${place}\n\`\`\`diff\n${lines.join('\n')}\n\`\`\`\n${text}`).join('\n')}`

const NONE: LineNote[] = []
const MOST = 300
/** What comes and goes in one piece, when it is a long one. */
const PIECE = 100
export const Code = memo(function Code({ part, path, change }: { part: Part; path?: string; change?: string }) {
  const notes = useStore((state) => (change ? state.notes[change] : undefined) ?? NONE)
  const [range, setRange] = useState<[number, number] | null>(null)
  const [writes, setWrites] = useState<{ from: number; to: number; text: string; id?: number } | null>(null)
  const pulls = useRef(false)
  // A very long one, like a list of packages, starts with its first lines.
  const [all, setAll] = useState(false)
  const lines = useMemo(() => (all || part.lines.length < MOST + 100 ? part.lines : part.lines.slice(0, MOST)), [all, part.lines])
  const numbers = useMemo(() => numbersOf(part), [part.at, part.lines])
  const cuts = useMemo(() => pieces(lines.length, MOST + 100, PIECE), [lines])
  const wide = useMemo(() => (cuts.length > 1 ? { minWidth: `calc(${widest(lines)}ch + 110px)` } : undefined), [cuts, lines])
  const may = !!change && !!path
  const mine = notes.filter((note) => note.part === part.id)
  const sorted = (a: number, b: number): [number, number] => (a < b ? [a, b] : [b, a])
  const lit = writes ? [writes.from, writes.to] : range && sorted(...range)
  const line = (target: EventTarget) => { const at = (target as Element).closest?.<HTMLElement>('[data-line]')?.dataset.line; return at === undefined ? null : Number(at) }
  const save = () => {
    if (!writes || !may) return
    const text = writes.text.trim()
    const { from, to, id } = writes
    if (text) {
      const note: LineNote = { id: id ?? Date.now(), part: part.id, path, from, to, place: placeOf({ from: numbers[from], to: numbers[to] }), lines: part.lines.slice(from, to + 1), text }
      setNotes(change, (old) => (id ? old.map((each) => (each.id === id ? note : each)) : [...old, note]))
    } else if (id) setNotes(change, (old) => old.filter((each) => each.id !== id))
    setWrites(null)
  }
  // Notes stand under the last line they are about.
  const after = (i: number) => <>
    {mine.filter((note) => note.to === i && note.id !== writes?.id).map((note) => (
      <span key={note.id} className="line-note" onClick={(event) => event.stopPropagation()}><b>You</b><em>{note.text}</em>
        <button type="button" className="bare" aria-label="Change this note" title="Change it" onClick={() => setWrites({ from: note.from, to: note.to, text: note.text, id: note.id })}><Icon name="pen" size={15} /></button>
        <button type="button" className="bare" aria-label="Take this note away" title="Take it away" onClick={() => setNotes(change!, (old) => old.filter((each) => each !== note))}><Icon name="close" size={15} /></button></span>
    ))}
    {writes?.to === i && (
      <form className="line-write" onClick={(event) => event.stopPropagation()} onSubmit={(event) => { event.preventDefault(); save() }}>
        <textarea className="field area" autoFocus rows={2} maxLength={2000} value={writes.text} placeholder={`What about ${placeOf({ from: numbers[writes.from], to: numbers[writes.to] })}?`} aria-label="Your note" onChange={(event) => setWrites({ ...writes, text: event.target.value })}
          onKeyDown={(event) => { if (event.key === 'Escape') { event.stopPropagation(); setWrites(null) } else if (event.key === 'Enter' && !event.shiftKey && !event.nativeEvent.isComposing) { event.preventDefault(); save() } }} />
        <Key onClick={() => setWrites(null)}>Not now</Key><Key main type="submit" disabled={!writes.text.trim() && !writes.id}>Add note</Key>
      </form>
    )}
  </>
  return (
    <pre className="code" data-notes={may}><code style={wide}
      onPointerMove={(event) => { if (!pulls.current || !range) return; const at = line(document.elementFromPoint(event.clientX, event.clientY) ?? event.target); if (at !== null && at !== range[1]) setRange([range[0], at]) }}
      onPointerUp={() => { if (!pulls.current || !range) return; pulls.current = false; const [from, to] = sorted(...range); setRange(null); setWrites({ from, to, text: '' }) }}
      onPointerCancel={() => { pulls.current = false; setRange(null) }}>
      {cuts.map(([from, to]) => <Later key={from} first={!from} height={`${to - from}lh`}>{() => lines.slice(from, to).map((text, k) => { const i = from + k; return (
        <div key={i} className="line-row">
          <span data-line={i} data-sign={text[0]} data-lit={!!lit && i >= lit[0] && i <= lit[1]}>
            {may && <button type="button" className="line-add" aria-label={`Write something to line ${numbers[i]}`} title="Write something to this line. Drag for several."
              onPointerDown={(event) => { if (event.button) return; event.preventDefault(); pulls.current = true; setWrites(null); setRange([i, i]) }}
              onClick={(event) => { event.stopPropagation(); if (event.detail === 0) setWrites({ from: i, to: i, text: '' }) }}><Icon name="plus" size={13} /></button>}
            <i>{text[0] === '-' ? '' : numbers[i]}</i><u>{text[0].trim()}</u>{cut(text.slice(1)) || ' '}
          </span>
          {may && after(i)}
        </div>
      ) })}</Later>)}
    </code>{lines.length < part.lines.length && <button type="button" className="code-more" onClick={(event) => { event.stopPropagation(); setAll(true) }}>Show all {part.lines.length} lines</button>}</pre>
  )
})
