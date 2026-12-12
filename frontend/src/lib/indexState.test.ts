import { describe, expect, it } from 'vitest'
import { indexState } from './indexState'

const o = (images: number, read: number, understood: number, seen: number, failed = 0) => ({ images, read, understood, seen, failed })

describe('indexState', () => {
  it('is done when every photo is read, understood and seen', () => {
    expect(indexState(o(10, 10, 10, 10))).toEqual({ pending: false, failed: 0 })
  })
  it('is pending while photos are left', () => {
    expect(indexState(o(10, 10, 10, 6)).pending).toBe(true)
  })
  it("doesn't count photos that failed as left to do, so the sidebar never offers a Resume that does nothing", () => {
    expect(indexState(o(305, 304, 304, 303, 2))).toEqual({ pending: false, failed: 2 })
  })
  it('is still pending when there is more left than what failed', () => {
    expect(indexState(o(305, 304, 304, 200, 2)).pending).toBe(true)
  })
  it('is nothing for an empty library', () => {
    expect(indexState(o(0, 0, 0, 0))).toEqual({ pending: false, failed: 0 })
  })
})
