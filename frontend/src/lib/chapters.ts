import type { Card, Chapter } from '../api'

/** How close the library is looked at. */
export type Level = 'years' | 'months' | 'all'
export const LEVELS: readonly Level[] = ['years', 'months', 'all']

export interface Year {
  year: string
  count: number
  cover: Card | undefined
  /** Its newest month. */
  month: string
}

export function yearsOf(chapters: Chapter[]): Year[] {
  const years: (Year & { best: number })[] = []
  for (const c of chapters) {
    const year = c.month.slice(0, 4)
    let y = years[years.length - 1]
    if (y?.year !== year) years.push((y = { year, count: 0, cover: undefined, month: c.month, best: -1 }))
    y.count += c.count
    const cover = c.covers[0]
    if (!cover) continue
    // A favorite, else the highest rated, else the fullest month's first.
    const score = (cover.favorite ? 10 : (cover.rating ?? 0)) + c.count / (c.count + 1)
    if (score > y.best) [y.cover, y.best] = [cover, score]
  }
  return years.map(({ year, count, cover, month }) => ({ year, count, cover, month }))
}

/** How many columns a month with `n` covers takes: the first one large, the rest stacked in pairs beside it. */
export const unitsOf = (n: number) => (n >= 4 ? 2 : 1.4) + Math.ceil(Math.max(0, n - 1) / 2)

export interface MonthRow {
  months: Chapter[]
  units: number
}

/** Puts small months side by side, so rows are filled. A large month beside a small one shows fewer photos to fit. */
export function monthRows(chapters: Chapter[], width: number): MonthRow[] {
  const room = Math.max(3.8, width / 190)
  const rows: MonthRow[] = []
  let row: MonthRow = { months: [], units: 0 }
  const close = () => {
    if (row.months.length) rows.push(row)
    row = { months: [], units: 0 }
  }
  for (const c of chapters) {
    // As many of its photos as fit in what is left of the row; at least three, or all of them.
    const left = room * 1.1 - row.units
    let n = c.covers.length
    while (n > 3 && unitsOf(n) > left) n--
    if (row.months.length && unitsOf(n) > left && row.units >= room * 0.6) close()
    if (!row.months.length) for (n = c.covers.length; n > 3 && unitsOf(n) > room * 1.35; ) n--
    row.months.push(n === c.covers.length ? c : { ...c, covers: c.covers.slice(0, n) })
    row.units += unitsOf(n)
    if (row.units >= room * 0.85) close()
  }
  close()
  return rows
}
