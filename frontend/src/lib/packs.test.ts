import { describe, expect, it } from 'vitest'
import { indexTime, isHeavy, packFacts } from './packs'

const best = { name: 'Best', findsPct: 100, photosPerMin: 100, peakGb: 4.6 }
const compact = { name: 'Compact', findsPct: 93, photosPerMin: 280, peakGb: 3.8 }

describe('indexTime', () => {
  it('says minutes and hours the way people do', () => {
    expect(indexTime(40, 100)).toBe('under a minute')
    expect(indexTime(305, 100)).toBe('about 3 minutes')
    expect(indexTime(10_000, 100)).toBe('about 1 hour 40 minutes')
    expect(indexTime(30_000, 100)).toBe('about 5 hours')
  })
})

describe('packFacts', () => {
  it('compares to Best, and estimates this library', () => {
    expect(packFacts(compact, 10_000)).toEqual([['Finds', '7% less than Best'], ['Speed', '280 photos a minute'], ['Memory', 'Up to 3.8 GB'], ['Your photos', 'about 36 minutes']])
  })
  it("doesn't compare Best to itself, and leaves the estimate out for an empty library", () => {
    expect(packFacts(best, 0)).toEqual([['Finds', 'The most'], ['Speed', '100 photos a minute'], ['Memory', 'Up to 4.6 GB']])
  })
})

describe('isHeavy', () => {
  it('warns when indexing would crowd out other apps', () => {
    expect(isHeavy(best, 16 * 2 ** 30)).toBe(false)
    expect(isHeavy(best, 8 * 2 ** 30)).toBe(true)
  })
})
