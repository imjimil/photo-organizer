import type { Memory } from '../api'

const days = new Intl.DateTimeFormat(undefined, { month: 'short', day: 'numeric', year: 'numeric' })

/** "Apr 1 – 7, 2025": when a memory's photos were taken. */
export function memoryDates(m: Pick<Memory, 'start' | 'end'>): string {
  return days.formatRange(m.start * 1000, Math.max(m.start, m.end) * 1000)
}
