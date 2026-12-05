/** A month of the library (`"2024-11"`) and how many items it holds; lists are newest first. */
export type Month = [string, number]

const total = (months: Month[]) => months.reduce((n, [, c]) => n + c, 0)

/** The month at `fraction` (0 = newest, 1 = oldest) of the library, by item count. */
export function monthAt(months: Month[], fraction: number): string | null {
  if (!months.length) return null
  const target = Math.max(0, Math.min(1, fraction)) * total(months)
  let seen = 0
  for (const [m, c] of months) {
    seen += c
    if (target < seen) return m
  }
  return months[months.length - 1][0]
}

/** Where `month`'s items start, as a fraction of the library. */
export function monthStart(months: Month[], month: string): number {
  let before = 0
  for (const [m, c] of months) {
    if (m === month) break
    before += c
  }
  return before / (total(months) || 1)
}

/** One label per year at its newest month on a rail `height` tall; a label closer than `minGap` to the last is dropped. */
export function yearTicks(months: Month[], height: number, minGap: number): { year: string; y: number }[] {
  const ticks: { year: string; y: number }[] = []
  for (const [m] of months) {
    const year = m.slice(0, 4)
    if (ticks.some((t) => t.year === year)) continue
    const y = monthStart(months, m) * height
    if (!ticks.length || y - ticks[ticks.length - 1].y >= minGap) ticks.push({ year, y })
  }
  return ticks
}

/** "Feb 2024". */
export const monthLabel = (month: string) => new Date(+month.slice(0, 4), +month.slice(5, 7) - 1, 1).toLocaleDateString(undefined, { month: 'short', year: 'numeric' })
