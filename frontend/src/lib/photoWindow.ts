import type { Month } from './timeline'

/**
 * The part of a view that is loaded: `cards` are its items from `start` on. A jump to a date opens a window
 * there instead of loading everything newer first; it then grows at either end as the user scrolls.
 */
export interface PhotoWindow<C extends { id: number }> {
  cards: C[]
  start: number
  /** There is more after the last card. */
  more: boolean
  /** Cards where a page loaded above met the ones below: a row always starts there, so nothing below moves. */
  breaks: Set<number>
}

export const opened = <C extends { id: number }>(page: C[], start: number, limit: number, breaks = new Set<number>()): PhotoWindow<C> => ({ cards: page, start, more: page.length === limit, breaks })

/** `page` without what `cards` already holds: photos shift between reads while a library is being indexed. */
const fresh = <C extends { id: number }>(page: C[], cards: C[]) => {
  const have = new Set(cards.map((c) => c.id))
  return page.filter((c) => !have.has(c.id))
}

export const appended = <C extends { id: number }>(w: PhotoWindow<C>, page: C[], limit: number): PhotoWindow<C> => ({ ...w, cards: [...w.cards, ...fresh(page, w.cards)], more: page.length === limit })

export const prepended = <C extends { id: number }>(w: PhotoWindow<C>, page: C[], start: number): PhotoWindow<C> => ({
  ...w,
  cards: [...fresh(page, w.cards), ...w.cards],
  start,
  breaks: w.cards.length ? new Set([...w.breaks, w.cards[0].id]) : w.breaks,
})

/** How many items are newer than `month`; for a month with none, than the next older one that has some. */
export function offsetOf(months: Month[], month: string): number {
  let at = 0
  for (const [i, [m, n]] of months.entries()) {
    if (m <= month || i === months.length - 1) break
    at += n
  }
  return at
}

/** What to load above `start`: `[offset, limit]`, from the first photo of a month, at least `page` items if there are that many. */
export function before(months: Month[], start: number, page: number): [number, number] {
  let from = 0
  let at = 0
  for (const [, n] of months) {
    if (at > start - page) break
    from = at
    at += n
  }
  return [from, start - from]
}
