/** What agents write, as they mean it: paragraphs, lists, code and the odd bold word. Nothing else, and never HTML. */
import { memo, useState, type ReactNode } from 'react'
import { Icon } from '../icons'
import type { Id } from '../crew'
import { Media, openPath, pathFrom, seenAs } from './Look'

/** The words alone, for places with room for one line. */
export const plain = (text: string) => text.replace(/```\w*\n?|\*\*|__|`|^#+ |^[-*] /gm, '').replace(/!?\[([^\]]+)\]\([^)]*\)/g, '$1').replace(/\s+/g, ' ').trim()

const INLINE = /(`[^`\n]+`)|\*\*([^*\n]+)\*\*|!?\[([^\]\n]*)\]\(([^()\n]+(?:\([^()\n]*\)[^()\n]*)*)\)|(https?:\/\/[^\s<>)"']+[^\s<>)"'.,;:!?])/g
/** A name with a way to it: out into the web, or to a file of the project. */
function Way({ name, target, by }: { name: string; target: string; by?: Id }) {
  const to = target.replace(/\s+"[^"]*"$/, '').trim()
  if (/^https?:\/\//.test(to)) return <a href={to} target="_blank" rel="noreferrer">{name || to}</a>
  const path = pathFrom(to)
  return path ? <button type="button" className="to-file" title={`Open ${path}`} onClick={() => openPath(path, by)}>{name || path}</button> : <>{name || to}</>
}
/** Pictures, films and sounds of the project that a text links to, each one once. */
function shownIn(text: string) {
  const all = [...text.replace(/`[^`\n]+`/g, '').matchAll(/\[[^\]\n]*\]\(([^()\n]+(?:\([^()\n]*\)[^()\n]*)*)\)/g)].map(([, target]) => pathFrom(target.replace(/\s+"[^"]*"$/, '')))
  return [...new Set(all.filter((path) => path !== null && seenAs(path)))] as string[]
}
const Rich = ({ text, by }: { text: string; by?: Id }) => <>{inline(text, by)}{shownIn(text).map((path) => <Media key={path} path={path} by={by} />)}</>

function inline(text: string, by?: Id): ReactNode[] {
  const all: ReactNode[] = []
  let from = 0
  for (const found of text.matchAll(INLINE)) {
    const at = found.index
    if (at > from) all.push(text.slice(from, at))
    const [whole, code, bold, name, link, bare] = found
    all.push(code ? <code key={at}>{code.slice(1, -1)}</code> : bold ? <strong key={at}>{inline(bold, by)}</strong> : link ? <Way key={at} name={name} target={link} by={by} /> : <a key={at} href={bare} target="_blank" rel="noreferrer">{bare}</a>)
    from = at + whole.length
  }
  if (from < text.length) all.push(text.slice(from))
  return all
}

type Block = { kind: 'code'; language: string; text: string } | { kind: 'head'; text: string } | { kind: 'text'; text: string } | { kind: 'list'; ordered: boolean; start: number; items: string[] }
function blocksOf(text: string): Block[] {
  const blocks: Block[] = []
  const lines = text.replace(/\r/g, '').split('\n')
  for (let i = 0; i < lines.length;) {
    const line = lines[i]
    const fence = line.match(/^\s*```(\w*)/)
    if (fence) {
      const code: string[] = []
      for (i++; i < lines.length && !/^\s*```/.test(lines[i]); i++) code.push(lines[i])
      i++
      blocks.push({ kind: 'code', language: fence[1], text: code.join('\n') })
      continue
    }
    const item = line.match(/^\s*(?:[-*]|(\d+)[.)])\s+(.*)/)
    if (item) {
      const last = blocks.at(-1)
      const ordered = item[1] !== undefined
      if (last?.kind === 'list' && last.ordered === ordered && lines[i - 1]?.trim()) last.items.push(item[2])
      else blocks.push({ kind: 'list', ordered, start: Number(item[1] ?? 1), items: [item[2]] })
      i++
      continue
    }
    if (!line.trim()) { i++; continue }
    const head = line.match(/^#{1,4}\s+(.*)/)
    if (head) { blocks.push({ kind: 'head', text: head[1] }); i++; continue }
    const last = blocks.at(-1)
    if (last?.kind === 'text' && lines[i - 1]?.trim()) last.text += `\n${line}`
    else if (last?.kind === 'list' && lines[i - 1]?.trim() && /^\s/.test(line)) last.items[last.items.length - 1] += `\n${line.trim()}`
    else blocks.push({ kind: 'text', text: line })
    i++
  }
  return blocks
}

export const Words = memo(function Words({ text, by }: { text: string; /** Whose words they are. Files they name are looked for in the copy of that agent first. */ by?: Id }) {
  return (
    <div className="words">
      {blocksOf(text).map((block, i) => block.kind === 'code' ? <Code key={i} text={block.text} language={block.language} />
        : block.kind === 'head' ? <h3 key={i}>{inline(block.text, by)}</h3>
        : block.kind === 'text' ? <p key={i}><Rich text={block.text} by={by} /></p>
        : block.ordered ? <ol key={i} start={block.start}>{block.items.map((item, j) => <li key={j}><Rich text={item} by={by} /></li>)}</ol> : <ul key={i}>{block.items.map((item, j) => <li key={j}><Rich text={item} by={by} /></li>)}</ul>)}
    </div>
  )
})

function Code({ text, language }: { text: string; language: string }) {
  return <div className="words-code"><header><span>{language || 'Text'}</span><Copy text={text} /></header><pre><code>{text}</code></pre></div>
}

/** Puts something on the clipboard and says so for a moment. */
export function Copy({ text, label = 'Copy' }: { text: string; label?: string }) {
  const [done, setDone] = useState(false)
  return <button type="button" className="copy" onClick={() => void navigator.clipboard.writeText(text).then(() => { setDone(true); setTimeout(() => setDone(false), 1400) }, () => {})}><Icon name={done ? 'check' : 'copy'} size={15} />{done ? 'Copied' : label}</button>
}
