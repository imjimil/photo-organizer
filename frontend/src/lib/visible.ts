import { HEADER, type Item } from './layout'

export interface Box {
  left: number
  top: number
  width: number
  height: number
}

/** Indices `[from, to)` holding every item that touches `lo..hi`; items are in order of `top`, none taller than `tallest`. */
export function visibleRange(items: Item[], lo: number, hi: number, tallest: number): [number, number] {
  /** The first item whose top is at least `y`. */
  const at = (y: number) => {
    let a = 0
    let b = items.length
    while (a < b) {
      const m = (a + b) >> 1
      if (items[m].top < y) a = m + 1
      else b = m
    }
    return a
  }
  return [at(lo - tallest), at(hi + 0.01)]
}

export const tallestOf = (items: Item[]) => items.reduce((h, x) => Math.max(h, x.kind === 'tile' ? x.height : HEADER), 0)

/** Where each photo is, by its id, in reading order. */
export function boxesOf(items: Item[], cards: { id: number }[]): Map<number, Box> {
  const out = new Map<number, Box>()
  for (const x of items) if (x.kind === 'tile') out.set(cards[x.index].id, x)
  return out
}

/** How far to scroll along when the layout changes, so the first photo in view (or the next one still there) stays put. */
export function anchorDelta(was: Map<number, Box>, now: Map<number, Box>, scrollTop: number): number {
  for (const [id, b] of was) {
    if (b.top + b.height <= scrollTop) continue
    const to = now.get(id)
    if (to) return to.top - b.top
  }
  return 0
}

/** The transform that shows `now` where `old` was on screen, the view having scrolled `scrolled` px in between. */
export const flipFrom = (old: Box, now: Box, scrolled: number) =>
  `translate(${old.left - now.left}px, ${old.top - now.top + scrolled}px) scale(${old.width / now.width}, ${old.height / now.height})`
