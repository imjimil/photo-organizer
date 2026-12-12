/** When the photo was taken (read by the engine from EXIF or the file name); else a date in the file name
 * (cards from older engines), else the file time. */
export function dateOf(c: { name: string; mtime: number; taken?: number | null }): Date {
  if (c.taken != null) return new Date(c.taken * 1000)
  const m = c.name.match(/(20\d{2}|19\d{2})[-_.]?(\d{2})[-_.]?(\d{2})/)
  if (m) {
    const [y, mo, d] = [+m[1], +m[2], +m[3]]
    const date = new Date(y, mo - 1, d)
    if (mo >= 1 && mo <= 12 && date.getDate() === d) return date
  }
  return new Date(c.mtime * 1000)
}

export const dayKey = (d: Date) =>
  `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, '0')}-${String(d.getDate()).padStart(2, '0')}`

/** "Today", "Yesterday", "Tue, Nov 18", or "Nov 18, 2024" outside the current year. */
export function dayLabel(d: Date, now = new Date()): string {
  const days = Math.round((new Date(now.getFullYear(), now.getMonth(), now.getDate()).getTime() - new Date(d.getFullYear(), d.getMonth(), d.getDate()).getTime()) / 86_400_000)
  if (days === 0) return 'Today'
  if (days === 1) return 'Yesterday'
  return d.toLocaleDateString(undefined, d.getFullYear() === now.getFullYear() ? { weekday: 'short', month: 'short', day: 'numeric' } : { month: 'short', day: 'numeric', year: 'numeric' })
}

export type GroupBy = 'none' | 'day' | 'month' | 'year'

/** Section key for `d` at the given granularity. */
export const groupKey = (d: Date, g: GroupBy) => (g === 'year' ? `${d.getFullYear()}` : g === 'month' ? dayKey(d).slice(0, 7) : g === 'day' ? dayKey(d) : 'all')

/** Section title: a day label, "November" (this year) or "November 2024", or "2024". */
export function groupLabel(d: Date, g: GroupBy, now = new Date()): string {
  if (g === 'year') return `${d.getFullYear()}`
  if (g === 'month') return d.toLocaleDateString(undefined, d.getFullYear() === now.getFullYear() ? { month: 'long' } : { month: 'long', year: 'numeric' })
  return g === 'day' ? dayLabel(d, now) : ''
}

export const longDate = (d: Date) => d.toLocaleDateString(undefined, { weekday: 'long', month: 'long', day: 'numeric', year: 'numeric' })

/** Newest first by the date shown in day headers (stable for equal days). */
export function byDateDesc<T extends { name: string; mtime: number; taken?: number | null }>(items: T[]): T[] {
  return items
    .map((c, i) => ({ c, i, t: dateOf(c).getTime() }))
    .sort((a, b) => b.t - a.t || a.i - b.i)
    .map((x) => x.c)
}

/** When something happened, as people say it: "Today, 9:14", "Yesterday, 6:02 PM", "Monday", "Nov 20", "Nov 20, 2025". */
export function whenLabel(unixSeconds: number, now = new Date()): string {
  const d = new Date(unixSeconds * 1000)
  const days = Math.round((new Date(now.getFullYear(), now.getMonth(), now.getDate()).getTime() - new Date(d.getFullYear(), d.getMonth(), d.getDate()).getTime()) / 86_400_000)
  const time = d.toLocaleTimeString(undefined, { hour: 'numeric', minute: '2-digit' })
  if (days === 0) return `Today, ${time}`
  if (days === 1) return `Yesterday, ${time}`
  if (days > 1 && days < 7) return d.toLocaleDateString(undefined, { weekday: 'long' })
  return d.toLocaleDateString(undefined, d.getFullYear() === now.getFullYear() ? { month: 'short', day: 'numeric' } : { month: 'short', day: 'numeric', year: 'numeric' })
}
