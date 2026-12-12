import { describe, expect, it } from 'vitest'
import { nextIndex, shuffle, slideMs } from './slideshow'

describe('slideshow', () => {
  it('shuffles into a permutation that is the same for the same seed', () => {
    const a = shuffle(50, 7)
    expect([...a].sort((x, y) => x - y)).toEqual([...Array(50).keys()])
    expect(shuffle(50, 7)).toEqual(a)
    expect(shuffle(50, 8)).not.toEqual(a)
    expect(shuffle(0, 1)).toEqual([])
  })

  it('wraps at either end', () => {
    expect(nextIndex(4, 5, 1)).toBe(0)
    expect(nextIndex(0, 5, -1)).toBe(4)
    expect(nextIndex(2, 5, 1)).toBe(3)
    expect(nextIndex(0, 0, 1)).toBe(0)
  })

  it('shows a video for its length, a photo for the interval', () => {
    expect(slideMs({ video: true, duration: 12_500 }, 4)).toBe(12_500)
    expect(slideMs({ video: true, duration: null }, 4)).toBe(4000)
    expect(slideMs({}, 6)).toBe(6000)
  })
})
