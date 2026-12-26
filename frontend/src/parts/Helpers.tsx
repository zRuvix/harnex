/** Those an agent started itself for a part of its work. */
import { memo } from 'react'
import { ago } from '../clock'
import { Icon } from '../icons'
import type { Helper } from '../store'
import { Nine } from './Nine'

/** Nine dots that run while it works, and stand still when it is through. */
export const HelperRow = memo(function HelperRow({ helper, long }: { helper: Helper; long?: boolean }) {
  const { state, title, line, steps, kind, end } = helper
  return (
    <li className="helper" data-state={state}>
      {state === 'failed' ? <Icon name="close" size={15} /> : <Nine rests={state === 'done'} />}
      <span><b>{title}</b><small>{state === 'going' ? line || 'Starting' : long && end !== undefined ? `${state === 'done' ? 'Through' : 'Stopped'}, ${steps} ${steps === 1 ? 'step' : 'steps'}, ${ago(end)}` : line}</small></span>
      {long && kind && <em>{kind}</em>}
    </li>
  )
})
