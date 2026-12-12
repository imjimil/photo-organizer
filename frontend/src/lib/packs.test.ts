import { describe, expect, it } from 'vitest'
import { indexTime, packFacts } from './packs'

const best = { name: 'Best', findsPct: 100, photosPerMin: 100, peakGb: 4.6 }
const compact = { name: 'Compact', findsPct: 90, photosPerMin: 280, peakGb: 3.8 }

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
    expect(packFacts(compact, 10_000)).toEqual(["About 90% of Best's matches", 'Your 10,000 photos in about 36 minutes', 'Up to 3.8 GB of memory'])
  })
  it("doesn't compare Best to itself, and leaves the estimate out for an empty library", () => {
    expect(packFacts(best, 0)).toEqual(['The most matches', 'About 100 photos a minute', 'Up to 4.6 GB of memory'])
  })
})
