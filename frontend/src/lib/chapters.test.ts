import { describe, expect, it } from 'vitest'
import type { Card, Chapter } from '../api'
import { monthRows, unitsOf, yearsOf } from './chapters'

const cover = (id: number, more: Partial<Card> = {}) => ({ id, ...more }) as Card
const month = (month: string, count: number, covers: Card[] = Array.from({ length: Math.min(7, count) }, (_, i) => cover(i))): Chapter => ({ month, count, covers, place: null })

describe('yearsOf', () => {
  it('adds up the months and shows the best photo: a favorite, then a rated one, then the fullest month', () => {
    const years = yearsOf([
      month('2026-12', 3, [cover(1)]),
      month('2026-05', 90, [cover(2), cover(3)]),
      month('2025-08', 50, [cover(4)]),
      month('2025-02', 4, [cover(5, { rating: 3 }), cover(6)]),
      month('2024-08', 50, [cover(7, { rating: 5 })]),
      month('2024-01', 1, [cover(8, { favorite: true })]),
      month('2020-01', 2, []),
    ])
    expect(years.map((y) => [y.year, y.count, y.month, y.cover?.id])).toEqual([
      ['2026', 93, '2026-12', 2],
      ['2025', 54, '2025-08', 5],
      ['2024', 51, '2024-08', 8],
      ['2020', 2, '2020-01', undefined],
    ])
  })
})

describe('monthRows', () => {
  const all = [month('2026-12', 400), month('2026-11', 1), month('2026-10', 2), month('2026-09', 9), month('2026-08', 3), month('2026-07', 500), month('2026-06', 1), month('2026-05', 300), month('2026-04', 1)]

  it('keeps every month, in order', () => {
    for (const width of [500, 700, 1000, 1600, 2400]) expect(monthRows(all, width).flatMap((r) => r.months.map((m) => m.month))).toEqual(all.map((m) => m.month))
  })
  it('fills each row but the last, without squeezing photos', () => {
    for (const width of [700, 1000, 1600]) {
      const rows = monthRows(all, width)
      for (const r of rows.slice(0, -1)) {
        const unit = width / r.units
        expect(unit, `${width}: ${r.months.map((m) => m.month)}`).toBeGreaterThan(115)
        expect(unit, `${width}: ${r.months.map((m) => m.month)}`).toBeLessThan(340)
      }
    }
  })
  it('a row is as wide as its months, and a month as its photos', () => {
    for (const r of monthRows(all, 1000)) expect(r.units).toBeCloseTo(r.months.reduce((n, m) => n + unitsOf(m.covers.length), 0))
    expect([0, 1, 2, 3, 4, 5, 6, 7].map(unitsOf)).toEqual([1.4, 1.4, 2.4, 2.4, 4, 4, 5, 5])
  })
})
