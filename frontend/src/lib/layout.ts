import justifiedLayout from 'justified-layout'
import { dateOf, dayKey, dayLabel } from './dates'

export interface Sized {
  id: number
  name: string
  width: number
  height: number
  mtime: number
}

export type Item =
  | { kind: 'header'; key: string; label: string; top: number; ids: number[] }
  | { kind: 'tile'; index: number; top: number; left: number; width: number; height: number }

export const HEADER = 46
export const GAP = 3

/** Justified rows (Google Photos), optionally split into day sections with a header each. */
export function layoutSections(cards: Sized[], width: number, rowHeight: number, grouped: boolean) {
  const items: Item[] = []
  if (width <= 0 || !cards.length) return { height: 0, items }
  const groups: { key: string; label: string; idx: number[] }[] = []
  cards.forEach((c, i) => {
    const d = dateOf(c)
    const key = grouped ? dayKey(d) : 'all'
    const last = groups[groups.length - 1]
    if (last?.key === key) last.idx.push(i)
    else groups.push({ key, label: grouped ? dayLabel(d) : '', idx: [i] })
  })
  let top = grouped ? 0 : 4
  for (const g of groups) {
    if (grouped) {
      items.push({ kind: 'header', key: g.key, label: g.label, top, ids: g.idx.map((i) => cards[i].id) })
      top += HEADER
    }
    const l = justifiedLayout(
      g.idx.map((i) => Math.max(0.42, Math.min(2.4, cards[i].width / cards[i].height))),
      { containerWidth: width, containerPadding: 0, boxSpacing: GAP, targetRowHeight: rowHeight, targetRowHeightTolerance: 0.2, maxNumRows: Infinity },
    )
    l.boxes.forEach((b, j) => items.push({ kind: 'tile', index: g.idx[j], top: top + b.top, left: b.left, width: b.width, height: b.height }))
    top += l.containerHeight + (grouped ? 18 : 0)
  }
  return { height: top, items }
}
