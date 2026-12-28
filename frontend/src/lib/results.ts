import type { SearchResult } from '../api'

/** How many photos stand in for an answer when nothing matches strongly. */
const CLOSEST = 12

/** Of `total` results, best first and the first `strong` of them strong: how many show, and how many wait. */
export function splitResults(total: number, strong: number, closest: boolean, expanded: boolean): { shown: number; weaker: number } {
  const shown = expanded ? total : closest ? Math.min(total, CLOSEST) : strong
  return { shown, weaker: total - shown }
}

/** The results on screen; actions like Select All and Export reach these, never the ones still waiting. `closest`
 *  is as the search answered: deleting every strong result must not bring weaker ones in under the pointer. */
export function resultsShown({ cards, closest }: Pick<SearchResult, 'cards' | 'closest'>, expanded: boolean) {
  const { shown, weaker } = splitResults(cards.length, cards.filter((c) => !c.weak).length, !!closest, expanded)
  return { cards: cards.slice(0, shown), weaker, closest: !!closest }
}
