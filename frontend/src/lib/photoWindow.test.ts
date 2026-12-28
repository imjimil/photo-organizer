import { describe, expect, it } from 'vitest'
import { appended, before, offsetOf, opened, prepended, shifted } from './photoWindow'
import type { Month } from './timeline'

const months: Month[] = [['2026-12', 30], ['2026-11', 500], ['2026-10', 5], ['2025-01', 900], ['2019-03', 2]]
const page = (from: number, n: number) => Array.from({ length: n }, (_, i) => ({ id: from + i }))

describe('a window on the library', () => {
  it('knows where a month starts, or the next older one', () => {
    expect(offsetOf(months, '2026-12')).toBe(0)
    expect(offsetOf(months, '2026-10')).toBe(530)
    expect(offsetOf(months, '2025-06')).toBe(535)
    expect(offsetOf(months, '2010-01')).toBe(1435) // older than everything: the oldest month
  })

  it('reaches up to the start of a month, a page or more', () => {
    expect(before(months, 1435, 400)).toEqual([535, 900])
    expect(before(months, 535, 400)).toEqual([30, 505])
    expect(before(months, 30, 400)).toEqual([0, 30])
    expect(before(months, 0, 400)).toEqual([0, 0])
    expect(before([], 700, 400)).toEqual([0, 700]) // months not read yet: everything above
  })

  it('grows at both ends, keeps rows starting where pages met, and never repeats a photo', () => {
    let w = opened(page(530, 400), 530, 400)
    expect([w.start, w.more, w.breaks.size]).toEqual([530, true, 0])
    w = appended(w, page(930, 100), 400)
    expect([w.cards.length, w.more]).toEqual([500, false])
    w = prepended(w, page(30, 501), 30) // one photo moved down while the page was read
    expect([w.start, w.cards.length, w.cards[0].id, [...w.breaks]]).toEqual([30, 1000, 30, [530]])
    expect(new Set(w.cards.map((c) => c.id)).size).toBe(1000)
  })

  it('reads on past photos it already has, instead of asking for the same page for ever', () => {
    let w = opened(page(1000, 400), 0, 400)
    w = appended(w, page(1000, 400), 400) // 400 new photos came in above: all of this page is known
    expect([w.cards.length, w.end]).toEqual([400, 800])
    w = appended(w, page(1400, 400), 400)
    expect([w.cards.length, w.end]).toEqual([800, 1200])
  })

  it('moves with the photos on screen when others arrive above, not with one that was itself moved', () => {
    const w = opened(page(1000, 400), 100, 400)
    expect(shifted(w, [[1010, 610]])).toBe(600)
    expect(shifted(w, [[1010, 9000], [1012, 115]])).toBe(103)
    expect(shifted(w, [[1010, null], [7, 3]])).toBe(100) // gone, or not from this window: stay
    expect(shifted(w, [[1010, 2]])).toBe(0)
  })

  it('a refresh keeps the breaks', () => {
    const w = prepended(opened(page(400, 10), 400, 10), page(0, 400), 0)
    expect([...opened(page(0, 410), 0, 410, w.breaks).breaks]).toEqual([400])
  })
})
