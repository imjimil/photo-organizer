import { describe, expect, it } from 'vitest'
import type { Card, SearchResult } from '../api'
import { feelings } from './feelings'

const found = (ids: number[], weak = false, closest = false) => ({ cards: ids.map((id) => ({ id, weak }) as Card), exact: [], elapsedMs: 1, closest }) as SearchResult

describe('feelings', () => {
  it('offers only sentences this library answers well, at most three, each with photos of its own', async () => {
    const asked: string[] = []
    const answers: Record<string, SearchResult> = {
      none: found([]),
      closest: found([1, 2, 3], true, true),
      few: found([1, 2]),
      a: found([1, 2, 3, 4]),
      same: found([1, 2, 3]),
      b: found([2, 5, 6, 7]),
      c: found([8, 9, 10]),
      d: found([11, 12, 13]),
    }
    const out = []
    for await (const f of feelings(async (q) => (asked.push(q), answers[q]), Object.keys(answers))) out.push([f.query, f.cards.map((c) => c.id)])
    expect(out).toEqual([['a', [1, 2, 3]], ['b', [5, 6, 7]], ['c', [8, 9, 10]]])
    expect(asked).not.toContain('d')
  })
  it('asks nothing more once nobody is listening, and goes on after a search that fails', async () => {
    const asked: string[] = []
    for await (const f of feelings(async (q) => {
      asked.push(q)
      if (q === 'x') throw new Error('models')
      return found([1, 2, 3])
    }, ['x', 'y', 'z'])) {
      expect(f.query).toBe('y')
      break
    }
    expect(asked).toEqual(['x', 'y'])
  })
  it('stops at once when it is no longer wanted, even while nothing answers', async () => {
    const asked: string[] = []
    for await (const f of feelings(async (q) => (asked.push(q), found([])), ['x', 'y', 'z'], 3, () => asked.length < 1)) expect(f).toBeUndefined()
    expect(asked).toEqual(['x'])
  })
})
