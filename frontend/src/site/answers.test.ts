import { expect, test } from 'vitest'
import { answer, type Answer, type SitePhoto } from './answers'

const at = (s: string) => Date.parse(`${s}T12:00:00`) / 1000
const photos: SitePhoto[] = [
  { id: 1, taken: at('2025-06-02'), city: 'Paris, FR', text: 'And miles to go\nbefore I sleep', width: 4, height: 3 },
  { id: 2, taken: at('2025-07-02'), city: null, text: '', width: 4, height: 3 },
  { id: 3, taken: at('2024-06-02'), city: 'Paris, FR', text: '', width: 4, height: 3 },
]
const a = (...hits: Answer['hits']): Answer => ({ hits, exact: [], understood: [] })
const known = { 'missing someone': a([2, true, ['mood']], [1, false, []]), dog: a([3, true, ['look']], [2, false, []]), beach: a([2, true, ['look']], [3, false, []]) }
const ids = (q: string) => answer(q, photos, known, [3]).hits.map((h) => h[0])

test('a prepared sentence, however it is typed, and on the way to it', () => {
  expect(ids('Missing someone…')).toEqual([2, 1])
  expect(ids('missing so')).toEqual([2, 1])
})
test('words in quotes are read in the photos', () => expect(ids('"go before I sleep"')).toEqual([1]))
test('filters narrow any search, and work alone', () => {
  expect(ids('missing someone from 2025')).toEqual([2, 1])
  expect(ids('missing someone place:"Paris, FR"')).toEqual([1])
  expect(ids('June 2025')).toEqual([1])
  expect(ids('place:"Paris, FR" pets')).toEqual([3])
  expect(ids('videos')).toEqual([])
})
test('another sentence takes the photos of its words; unknown words find nothing', () => {
  expect(new Set(ids('a dog on the beach'))).toEqual(new Set([2, 3]))
  expect(ids('zzz')).toEqual([])
})
