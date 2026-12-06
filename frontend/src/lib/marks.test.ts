import { describe, expect, it } from 'vitest'
import { markFor, starsLabel } from './marks'

describe('markFor', () => {
  it('rates with 1–5, and the same number again clears', () => {
    expect(markFor('4', 0)).toEqual({ rating: 4 })
    expect(markFor('4', 4)).toEqual({ rating: 0 })
    expect(markFor('2', 4)).toEqual({ rating: 2 })
  })
  it('flags with P, X and U, in either case', () => {
    expect(markFor('p', 0)).toEqual({ flag: 'pick' })
    expect(markFor('X', 0)).toEqual({ flag: 'reject' })
    expect(markFor('u', 0)).toEqual({ flag: 'none' })
  })
  it('ignores other keys', () => {
    expect(markFor('0', 3)).toBeNull()
    expect(markFor('6', 0)).toBeNull()
    expect(markFor('a', 0)).toBeNull()
  })
})

describe('starsLabel', () => {
  it('reads well in a toast', () => {
    expect(starsLabel(0)).toBe('Rating cleared')
    expect(starsLabel(1)).toBe('Rated 1 star')
    expect(starsLabel(4)).toBe('Rated 4 stars')
  })
})
