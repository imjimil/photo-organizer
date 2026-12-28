import { expect, test } from 'vitest'
import type { Card } from '../api'
import { resultsShown, splitResults } from './results'

test('strong matches show first, the rest wait', () => {
  expect(splitResults(60, 12, false, false)).toEqual({ shown: 12, weaker: 48 })
  expect(splitResults(60, 12, false, true)).toEqual({ shown: 60, weaker: 0 })
  expect(splitResults(9, 9, false, false)).toEqual({ shown: 9, weaker: 0 })
})

test('with nothing strong, the closest twelve show', () => {
  expect(splitResults(60, 0, true, false)).toEqual({ shown: 12, weaker: 48 })
  expect(splitResults(5, 0, true, false)).toEqual({ shown: 5, weaker: 0 })
  expect(splitResults(0, 0, false, false)).toEqual({ shown: 0, weaker: 0 })
})

test('deleting strong results never brings weaker ones in', () => {
  const cards = [{ id: 1 }, { id: 2 }, { id: 3, weak: true }] as Card[]
  const shown = (some: Card[]) => resultsShown({ cards: some, closest: false }, false).cards.map((c) => c.id)
  expect(shown(cards)).toEqual([1, 2])
  expect(shown(cards.slice(1))).toEqual([2])
  expect(shown(cards.slice(2))).toEqual([])
})
