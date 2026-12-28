import { describe, expect, it } from 'vitest'
import { quietLabel, whenLabel } from './dates'

describe('whenLabel', () => {
  const now = new Date(2026, 11, 11, 15, 0) // Fri Dec 11 2026, 3 pm
  const at = (m: number, d: number, h: number, min = 0, y = 2026) => new Date(y, m, d, h, min).getTime() / 1000
  it('says today and yesterday with the time', () => {
    expect(whenLabel(at(11, 11, 9, 14), now)).toMatch(/^Today, 9:14/)
    expect(whenLabel(at(11, 10, 18, 2), now)).toMatch(/^Yesterday, (6:02|18:02)/)
  })
  it('names the weekday within a week, else the date', () => {
    expect(whenLabel(at(11, 7, 9), now)).toBe('Monday')
    expect(whenLabel(at(10, 20, 9), now)).toBe('Nov 20')
    expect(whenLabel(at(10, 20, 9, 0, 2025), now)).toBe('Nov 20, 2025')
  })
})

describe('quietLabel', () => {
  const now = new Date(2026, 11, 27)
  it('says less when there is less room', () => {
    expect(quietLabel(new Date(2026, 11, 21), 200, now)).toBe('Mon, Dec 21')
    expect(quietLabel(new Date(2026, 11, 21), 60, now)).toBe('Dec 21')
    expect(quietLabel(new Date(2024, 10, 18), 200, now)).toBe('Nov 18, 2024')
    expect(quietLabel(new Date(2024, 10, 18), 60, now)).toBe('Nov 18')
    expect(quietLabel(new Date(2026, 11, 27), 60, now)).toBe('Today')
  })
})
