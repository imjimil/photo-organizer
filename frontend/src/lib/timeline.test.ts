import { describe, expect, it } from 'vitest'
import { monthAt, monthLabel, monthStart, yearTicks, type Month } from './timeline'

// Newest first, as the engine returns them: 2024 holds 60 items, 2023 30, 2021 10.
const months: Month[] = [
  ['2024-11', 40],
  ['2024-02', 20],
  ['2023-07', 30],
  ['2021-01', 10],
]

describe('timeline', () => {
  it('maps a position on the rail to the month there', () => {
    expect(monthAt(months, 0)).toBe('2024-11')
    expect(monthAt(months, 0.39)).toBe('2024-11')
    expect(monthAt(months, 0.4)).toBe('2024-02')
    expect(monthAt(months, 0.95)).toBe('2021-01')
    expect(monthAt(months, 1)).toBe('2021-01')
    expect(monthAt([], 0.5)).toBeNull()
  })

  it('places each month where its items start', () => {
    expect(monthStart(months, '2024-11')).toBe(0)
    expect(monthStart(months, '2023-07')).toBeCloseTo(0.6)
  })

  it('labels each year once, at its newest month, dropping labels that would collide', () => {
    expect(yearTicks(months, 500, 16)).toEqual([
      { year: '2024', y: 0 },
      { year: '2023', y: 300 },
      { year: '2021', y: 450 },
    ])
    expect(yearTicks(months, 100, 16).map((t) => t.year)).toEqual(['2024', '2023', '2021'])
    expect(yearTicks(months, 40, 16).map((t) => t.year)).toEqual(['2024', '2023'])
  })

  it('names months like a calendar', () => {
    expect(monthLabel('2024-02')).toMatch(/Feb.*2024/)
  })
})
