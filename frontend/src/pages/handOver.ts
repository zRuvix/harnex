import { useRef, type PointerEvent } from 'react'
import { below, loosen, removeTask } from '../actions'
import { crumble } from '../fx'
import type { Item } from '../parts/Menu'
import { menuAt } from '../parts/Ui'
import { taskItems } from '../menus'
import { agentOf, changeTask, get, set, type Task } from '../store'
import { assign, pass } from '../story'

export const giveTo = (task: Task, to: string) => { if (task.owner === to) return; if (task.owner) pass(task.id, to); else assign(task.id, to) }
export const giveItems = (task: Task): Item[] => get().agents.filter(({ id }) => id !== task.owner).map((agent) => { const open = get().tasks.filter(({ owner, done }) => owner === agent.id && done < 1).length; return { label: agent.name, icon: agent.icon, color: agent.color, detail: open ? `Has ${open} open` : 'Free', run: () => giveTo(task, agent.id) } })

export const taskMenu = (task: Task, element?: Element): { title: string; items: Item[] } => {
  const { title, items } = taskItems(task.id)
  const done = task.done >= 1
  return { title, items: [
    { label: 'Open', icon: 'tasks', run: () => set({ task: task.id }) },
    { label: task.owner ? 'Hand to' : 'Give to', icon: 'swap', disabled: done, sub: giveItems(task) },
    items[1],
    { label: 'Goes first', icon: 'flag', checked: !!task.first, disabled: done, run: () => changeTask(task.id, { first: !task.first }) },
    ...(task.owner && !done ? [{ label: 'Take it back', icon: 'undo' as const, run: () => loosen(task.id, below()) }] : []),
    '-',
    { label: 'Delete', icon: 'trash', danger: true, run: () => { crumble(element, agentOf(task.owner ?? '')?.color ?? '#3a3a3a'); removeTask(task.id); if (get().task === task.id) set({ task: null }) } },
  ] }
}

/** Press to open, right click or hold for the menu, and with a mouse drag it onto somebody. A finger scrolls instead. Who it is over is found by `data-lane`. */
export function useHandOver(task: Task) {
  const start = useRef<{ x: number; y: number; moved: boolean } | null>(null)
  const end = () => { start.current = null; set({ carry: null, over: null }) }
  return {
    onPointerDown: (event: PointerEvent<HTMLElement>) => {
      if (event.button || (event.target as Element).closest('[data-act]')) return
      if (event.pointerType !== 'touch') event.stopPropagation()
      start.current = { x: event.clientX, y: event.clientY, moved: false }
      if (event.pointerType !== 'touch') event.currentTarget.setPointerCapture(event.pointerId)
    },
    onPointerMove: (event: PointerEvent<HTMLElement>) => {
      const from = start.current
      if (!from) return
      from.moved ||= Math.hypot(event.clientX - from.x, event.clientY - from.y) > 6
      if (!from.moved || task.done >= 1 || event.pointerType === 'touch') return
      const over = document.elementsFromPoint(event.clientX, event.clientY).map((element) => element.closest<HTMLElement>('[data-lane]')?.dataset.lane).find(Boolean) ?? null
      set({ carry: { id: task.id, title: task.title, x: event.clientX, y: event.clientY, over }, over: over === task.owner ? null : over })
    },
    onPointerUp: () => {
      const from = start.current
      const { over } = get()
      if (from && !from.moved) set({ task: get().task === task.id ? null : task.id })
      else if (from?.moved && over) giveTo(task, over)
      end()
    },
    onPointerCancel: end,
    onContextMenu: (event: React.MouseEvent<HTMLElement>) => { end(); menuAt(event, taskMenu(task, event.currentTarget)) },
  }
}
