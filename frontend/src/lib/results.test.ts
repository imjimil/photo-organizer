import { expect, test } from 'vitest'
import type { Card } from '../api'
import { resultsShown, splitResults } from './results'

test('strong matches show first, the rest wait', () => {
  expect(splitResults(60, 12, false)).toEqual({ shown: 12, weaker: 48, closest: false })
  expect(splitResults(60, 12, true)).toEqual({ shown: 60, weaker: 0, closest: false })
  expect(splitResults(9, 9, false)).toEqual({ shown: 9, weaker: 0, closest: false })
})

test('with nothing strong, the closest twelve show', () => {
  expect(splitResults(60, 0, false)).toEqual({ shown: 12, weaker: 48, closest: true })
  expect(splitResults(5, 0, false)).toEqual({ shown: 5, weaker: 0, closest: true })
  expect(splitResults(0, 0, false)).toEqual({ shown: 0, weaker: 0, closest: false })
})

test('a strong photo that leaves the results does not let a weaker one in', () => {
  const cards = [{ id: 1 }, { id: 2 }, { id: 3, weak: true }] as Card[]
  expect(resultsShown(cards, false).cards.map((c) => c.id)).toEqual([1, 2])
  expect(resultsShown(cards.slice(1), false).cards.map((c) => c.id)).toEqual([2])
})
