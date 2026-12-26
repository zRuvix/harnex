/** How much each agent used, in thousand tokens. */
import { useEffect, useState } from 'react'
import type { Id } from '../crew'
import { usageNews } from '../live/hear'
import { ask, link } from '../live/link'
import { at, trouble } from '../live/sync'
import { used } from '../sample/usage'
import { useStore } from '../store'

export type Span = 'day' | 'week' | 'month'
interface Look { name: string; count: number; label: (i: number) => string; mark: (i: number) => string }
const HOUR = 3_600_000
const DAY = 24 * HOUR
const hour = (i: number) => `${String(i % 24).padStart(2, '0')}:00`
const dayName = (back: number, style: 'long' | 'short') => new Date(Date.now() - back * DAY).toLocaleDateString('en', { weekday: style })
const month: Look = { name: '30 days', count: 30, label: (i) => (i === 29 ? 'today' : `${29 - i} days ago`), mark: (i) => (i === 29 ? 'today' : (29 - i) % 7 ? '' : `${29 - i} d ago`) }
const week: Look = { name: '7 days', count: 7, label: (i) => (i === 6 ? 'Today' : dayName(6 - i, 'long')), mark: (i) => dayName(6 - i, 'short') }

/** The sample shows one working day. Real agents also work at night. */
export const SPANS = (): Record<Span, Look> => {
  const now = new Date().getHours()
  const day: Look = link.on ? { name: '24 hours', count: 24, label: (i) => hour(now + 1 + i), mark: (i) => (i % 4 === 3 ? hour(now + 1 + i) : '') } : { name: 'Today', count: 14, label: (i) => hour(i + 7), mark: (i) => (i % 3 === 1 ? hour(i + 7) : '') }
  return { day, week, month }
}

type Used = Record<Id, number[]>
const midnight = () => new Date().setHours(24, 0, 0, 0)

/** What everybody used in this time, and what they used since midnight. */
export function useUsage(span: Span): { of: (id: Id) => number[]; today: (id: Id) => number } {
  const project = useStore((state) => state.project)
  const [all, setAll] = useState<{ span: Span; used: Used; today: Used } | null>(null)
  const count = SPANS()[span].count
  useEffect(() => {
    if (!link.on) return
    let over = false
    const read = async () => {
      const every = span === 'day' ? HOUR : DAY
      const until = span === 'day' ? Math.ceil(Date.now() / HOUR) * HOUR : midnight()
      try {
        const [used, today] = await Promise.all([ask<Used>('GET', at(`/usage?every=${every}&steps=${count}&until=${until}`)), ask<Used>('GET', at(`/usage?every=${DAY}&steps=1&until=${midnight()}`))])
        if (!over) setAll({ span, used, today })
      } catch (why) { trouble(why) }
    }
    void read()
    usageNews.addEventListener('news', read)
    return () => { over = true; usageNews.removeEventListener('news', read) }
  }, [span, project, count])
  if (!link.on) return { of: (id) => used(id, span), today: (id) => used(id, 'day').reduce((sum, each) => sum + each, 0) }
  return { of: (id) => (all?.span === span ? all.used[id]?.map((tokens) => tokens / 1000) : undefined) ?? Array(count).fill(0), today: (id) => (all?.today[id]?.[0] ?? 0) / 1000 }
}
export const thousands = (k: number) => (k >= 1000 ? `${(k / 1000).toFixed(1)}M` : k > 0 && k < 10 && k % 1 ? `${k.toFixed(1)}k` : `${Math.round(k)}k`)
