import type { Card, SearchResult } from '../api'

export interface Feeling {
  query: string
  /** Three photos that answer it. */
  cards: Card[]
}

/** Sentences to show what searching by feeling means. Which ones appear depends on the library. */
export const FEELINGS = [
  'blurry sunset after the worst day you had',
  'warm and safe inside while it storms',
  'feeling tiny under a huge sky',
  'laughing so hard it hurts',
  'the quiet after everyone has gone home',
  'a slow morning with nowhere to be',
  'missing someone far away',
  'the first warm day after winter',
  'driving through the city late at night',
  'golden light just before it disappears',
  'coming home after a long time away',
  'the sea when you need to think',
  'so proud I could cry',
  'too much good food with people I love',
]

/** This session's examples: found once, the first time search is opened. */
let kept: { found: Feeling[]; done: boolean } = { found: [], done: false }
export const keptFeelings = () => kept
export const keepFeelings = (found: Feeling[]) => (kept = { found, done: true })
/** When what they show may have changed: a photo was hidden, or indexing finished. */
export const forgetFeelings = () => void (kept = { found: [], done: false })

/** The sentences a library has a good answer to, one at a time: a search each, made only while `wanted`. */
export async function* feelings(search: (q: string) => Promise<SearchResult>, queries: string[], want = 3, wanted = () => true): AsyncGenerator<Feeling> {
  const used = new Set<number>()
  let given = 0
  for (const query of queries) {
    if (given === want || !wanted()) return
    const r = await search(query).catch(() => null)
    if (!r || r.closest) continue
    // No photo stands for two feelings.
    const cards = r.cards.filter((c) => !c.weak && !used.has(c.id)).slice(0, 3)
    if (cards.length < 3) continue
    cards.forEach((c) => used.add(c.id))
    given++
    yield { query, cards }
  }
}
