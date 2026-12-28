import type { Card } from '../api'

/** How many photos stand in for an answer when nothing matches strongly. */
const CLOSEST = 12

/** Of `total` results, best first and the first `strong` of them strong: how many show, and how many wait. */
export function splitResults(total: number, strong: number, expanded: boolean): { shown: number; weaker: number; closest: boolean } {
  const shown = expanded ? total : Math.min(total, strong || CLOSEST)
  return { shown, weaker: total - shown, closest: total > 0 && strong === 0 }
}

/** The results on screen; actions like Select All and Export reach these, never the ones still waiting. */
export function resultsShown(cards: Card[], expanded: boolean) {
  const split = splitResults(cards.length, cards.filter((c) => !c.weak).length, expanded)
  return { cards: cards.slice(0, split.shown), weaker: split.weaker, closest: split.closest }
}
