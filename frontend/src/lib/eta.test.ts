import { describe, expect, it } from 'vitest'
import { timeLeft } from './eta'

describe('timeLeft', () => {
  it('says nothing for the first minute: early rates are noise', () => {
    expect(timeLeft({ t: 0, done: 0 }, { t: 59_000, done: 100 }, 1000)).toBeNull()
  })
  it('says nothing without progress', () => {
    expect(timeLeft({ t: 0, done: 10 }, { t: 120_000, done: 10 }, 1000)).toBeNull()
  })
  it('rounds up to whole minutes', () => {
    // 100 a minute, 850 left: 8.5 minutes
    expect(timeLeft({ t: 0, done: 0 }, { t: 90_000, done: 150 }, 1000)).toBe('about 9 min left')
  })
  it('never says less than a minute while work remains', () => {
    expect(timeLeft({ t: 0, done: 0 }, { t: 60_000, done: 999 }, 1000)).toBe('about 1 min left')
  })
  it('switches to hours past 90 minutes', () => {
    // 10 a minute, 2000 left: 200 minutes
    expect(timeLeft({ t: 0, done: 0 }, { t: 60_000, done: 10 }, 2010)).toBe('about 3 h left')
  })
})
