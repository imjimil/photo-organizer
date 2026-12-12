import { describe, expect, it } from 'vitest'
import type { Card } from '../api'
import { expandBurst } from './bursts'

const c = (id: number, burst = 0) => ({ id, burst }) as unknown as Card

describe('expandBurst', () => {
  it('puts the shots where the cover was, with the count only on the cover', () => {
    const out = expandBurst([c(1), c(2, 3), c(9)], { id: 2, members: [c(5, 3), c(2, 3), c(6, 3)] })
    expect(out.map((x) => [x.id, x.burst ?? 0])).toEqual([[1, 0], [5, 0], [2, 3], [6, 0], [9, 0]])
  })
  it('leaves the cards alone when nothing is open or the cover is gone', () => {
    const cards = [c(1), c(2, 3)]
    expect(expandBurst(cards, null)).toBe(cards)
    expect(expandBurst(cards, { id: 7, members: [c(7, 2), c(8, 2)] })).toBe(cards)
  })
})
