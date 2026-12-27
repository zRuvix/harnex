import { useEffect, useState } from 'react'
import { FOUND, makeAgent, type Agent } from '../crew'
import { projectOf } from '../data/projects'
import { go, newChat, usual } from '../desk'
import { OWN, harnessOf, stateOf } from '../data/harnesses'
import { Icon } from '../icons'
import { warmProgram } from '../live/warm'
import { Field, How } from '../parts/Compose'
import { useStore } from '../store'

/** Something to begin with. It only goes into the field, so it can still be changed. */
const IDEAS = [
  { name: 'Explain this project', words: 'Explain what this project does, how it is built and how to run it.' },
  { name: 'Find a bug', words: 'Look for a bug that matters, explain it, and fix it.' },
  { name: 'Say what to do next', words: 'Look at where this project stands and say what is worth doing next.' },
]

/** A new chat: which program, and what it should do. */
export function Start() {
  const name = useStore((state) => projectOf(state.project)?.name)
  const [app, setApp] = useState(() => usual()?.id)
  useStore((state) => state.listed)
  useStore((state) => state.harnesses)
  const [how, setHow] = useState<Partial<Agent>>({})
  // Another program has other models.
  useEffect(() => setHow(({ may }) => (may ? { may } : {})), [app])
  const here = FOUND.filter(({ missing }) => !missing)
  const found = here.find(({ id }) => id === app) ?? here[0]
  const base = found && makeAgent(found, 'new', [], how)
  const harness = harnessOf(found?.id)
  const waits = harness && harness.program && stateOf(harness).kind === 'wait' && !harness.shares
  const warms = waits ? undefined : found?.id
  useEffect(() => { if (!warms) return; const wait = setTimeout(() => warmProgram(warms), 350); return () => clearTimeout(wait) }, [warms])
  return (
    <div className="page start">
      <div className="start-in">
        <h1>What should we do in {name ?? 'this project'}?</h1>
        <div className="start-apps" role="radiogroup" aria-label="Which agent">
          {here.map((each) => <button key={each.id} type="button" role="radio" aria-checked={each === found} onClick={() => { setApp(each.id); dispatchEvent(new CustomEvent('compose')) }}><Icon name={each.icon} size={26} /><b>{each.app}</b></button>)}
          <button type="button" className="start-more" onClick={() => void go('settings', { part: 'programs', program: null })}><Icon name="plus" size={24} /><b>More</b></button>
        </div>
        {found && base ? <Field draft="new" big focus onBegin={() => warms && warmProgram(warms)} placeholder={`Ask ${found.app} for something`} label={`To ${found.app}`} onSend={(text, clips) => void newChat(found.id, text, how, clips)} keys={<How app={found.id} now={base} onChange={(change) => setHow((now) => ({ ...now, ...change }))} />} />
          : <p className="none">None of the agents Harnex knows is on this computer yet. Press More to see how to get one.</p>}
        {waits && <p className="start-note"><Icon name="login" size={17} />{found.app} {found.id === OWN ? 'needs an endpoint' : 'wants you to sign in'} first. <button type="button" className="text-key" onClick={() => void go('settings', { part: 'programs', program: found.id })}>Show how</button></p>}
        {found && <div className="ideas" role="group" aria-label="Ideas">{IDEAS.map(({ name, words }) => <button key={name} type="button" onClick={() => dispatchEvent(new CustomEvent('compose', { detail: words }))}>{name}</button>)}</div>}
      </div>
    </div>
  )
}
