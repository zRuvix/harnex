import { useState } from 'react'
import { Icon } from '../icons'
import type { Talk } from '../store'
import { reply } from '../story'
import { Key } from './Ui'

export type Ask = Extract<Talk, { kind: 'ask' }>

/** What the person can answer: yes, yes from now on, no, or words when the question wants words. */
export function Answers({ ask, onYes }: { ask: Ask; onYes?: (key: Element) => void }) {
  const [words, setWords] = useState('')
  if (ask.answer) return <span className="answer"><Icon name={ask.answer === 'yes' ? 'check' : 'close'} size={16} />{ask.reply ? `You said: ${ask.reply}` : ask.answer === 'no' ? 'You said not now' : ask.open ? 'You answered' : 'You allowed it'}</span>
  if (ask.open) return (
    <form className="answer-words" data-ui onSubmit={(event) => { event.preventDefault(); if (words.trim()) { onYes?.(event.currentTarget); reply(ask.id, { words: words.trim() }) } }}>
      <input className="field small" value={words} placeholder="Your answer" aria-label="Your answer" autoComplete="off" onChange={(event) => setWords(event.target.value)} onKeyDown={(event) => event.stopPropagation()} />
      <Key type="submit" main={!!words.trim()} icon="send" disabled={!words.trim()}>Answer</Key>
    </form>
  )
  return (
    <span className="keys answer-keys">
      <Key main onClick={(event) => { onYes?.(event.currentTarget); reply(ask.id, 'yes') }}>Allow</Key>
      {ask.always && <Key onClick={(event) => { onYes?.(event.currentTarget); reply(ask.id, 'always') }}>Always</Key>}
      <Key onClick={() => reply(ask.id, 'no')}>Not now</Key>
    </span>
  )
}
