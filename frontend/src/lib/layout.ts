import { dateOf, groupKey, groupLabel, type GroupBy } from './dates'

export interface Sized {
  id: number
  name: string
  width: number
  height: number
  mtime: number
  taken?: number | null
  favorite?: boolean
}

export type Item =
  | { kind: 'header'; key: string; label: string; top: number; ids: number[] }
  | { kind: 'tile'; index: number; top: number; left: number; width: number; height: number; feature: boolean }

export type Tile = Extract<Item, { kind: 'tile' }>

export const HEADER = 46
/** Space between tiles; a little more air at larger sizes so white quote cards stay distinct. */
export const gapFor = (rowHeight: number) => (rowHeight >= 180 ? 6 : 4)

/** Extreme panoramas and long screenshots are cropped to this range so a row stays readable. */
const ratioOf = (c: Sized) => {
  const r = c.width / c.height
  return Number.isFinite(r) && r > 0 ? Math.max(0.5, Math.min(2.6, r)) : 1
}

/** A feature block's big tile only takes shapes that still read well at double height. */
const FEATURE_MIN = 0.62
const FEATURE_MAX = 1.6
/** Normal rows between features: favorites may come sooner than the steady rhythm. */
const RHYTHM_ROWS = 6
const FAVORITE_ROWS = 3

interface Row {
  end: number
  height: number
  /** False for a section's last, unfilled row (kept at the target height, left-aligned). */
  full: boolean
}

/** Greedy justified row from `start`: the break whose height lands closest to `target`. */
function fitRow(ratios: number[], start: number, end: number, width: number, target: number, gap: number): Row {
  let sum = 0
  for (let j = start; j < end; j++) {
    sum += ratios[j]
    const h = (width - gap * (j - start)) / sum
    if (h <= target) {
      if (j > start) {
        const prev = (width - gap * (j - 1 - start)) / (sum - ratios[j])
        if (prev / target < target / h) return { end: j, height: prev, full: true }
      }
      return { end: j + 1, height: h, full: true }
    }
  }
  return { end, height: target, full: false }
}

export type Layout = 'justified' | 'square' | 'list'

/** Height of a details-list row. */
export const LIST_ROW = 52

export interface LayoutOptions {
  /** Allow feature blocks (one large tile beside two rows); justified only. */
  features?: boolean
  layout?: Layout
}

/**
 * Tiles in sections (by day, month or year) with a header each, or one section. `justified` rows keep every
 * shape; every so often, and for favorites, a feature block puts one tile at double height beside two rows.
 * `square` is an even grid of cropped tiles about `rowHeight` wide; `list` is one full-width row per item.
 */
export function layoutSections(cards: Sized[], width: number, rowHeight: number, group: GroupBy, opts: LayoutOptions = {}) {
  const items: Item[] = []
  if (width <= 0 || !cards.length) return { height: 0, items }
  const layout = opts.layout ?? 'justified'
  const grouped = group !== 'none'
  const gap = layout === 'list' ? 0 : gapFor(rowHeight)
  const ratios = cards.map(ratioOf)
  const features = layout === 'justified' && opts.features && width >= rowHeight * 4.5
  const cols = Math.max(1, Math.round((width + gap) / (rowHeight + gap)))
  const square = (width - gap * (cols - 1)) / cols

  const groups: { key: string; label: string; start: number; end: number }[] = []
  cards.forEach((c, i) => {
    const key = groupKey(dateOf(c), group)
    const last = groups[groups.length - 1]
    if (last?.key === key) last.end = i + 1
    else groups.push({ key, label: groupLabel(dateOf(c), group), start: i, end: i + 1 })
  })

  let top = grouped ? 0 : 4
  let sinceFeature = RHYTHM_ROWS - 2 // the first feature appears after a couple of rows, not at the very top
  let side = 1 // alternates the feature tile left / right
  for (const g of groups) {
    if (grouped) {
      const ids: number[] = []
      for (let i = g.start; i < g.end; i++) ids.push(cards[i].id)
      items.push({ kind: 'header', key: g.key, label: g.label, top, ids })
      top += HEADER
    }
    if (layout !== 'justified') {
      const [w, h, per] = layout === 'list' ? [width, LIST_ROW, 1] : [square, square, cols]
      for (let i = g.start; i < g.end; i++) {
        const k = i - g.start
        items.push({ kind: 'tile', index: i, top: top + Math.floor(k / per) * (h + gap), left: (k % per) * (w + gap), width: w, height: h, feature: false })
      }
      top += Math.ceil((g.end - g.start) / per) * (h + gap)
      top += grouped ? 18 - gap : 0
      continue
    }
    let i = g.start
    while (i < g.end) {
      const block = features ? featureBlock(cards, ratios, i, g.end, width, rowHeight, gap, sinceFeature, side) : null
      if (block) {
        items.push(...block.tiles.map((t) => ({ ...t, top: top + t.top })))
        top += block.height + gap
        i = block.end
        sinceFeature = 0
        side = -side
        continue
      }
      const row = fitRow(ratios, i, g.end, width, rowHeight, gap)
      let left = 0
      for (let j = i; j < row.end; j++) {
        const w = ratios[j] * row.height
        items.push({ kind: 'tile', index: j, top, left, width: w, height: row.height, feature: false })
        left += w + gap
      }
      top += row.height + gap
      i = row.end
      sinceFeature++
    }
    top += grouped ? 18 - gap : 0
  }
  return { height: Math.max(0, top - (grouped ? 18 - gap : 0) - gap), items }
}

/**
 * One tile at about double height plus two justified rows beside it. Widths are solved exactly so the big tile
 * keeps its shape and both rows fill the remaining width; returns null when the result would look forced.
 */
function featureBlock(cards: Sized[], ratios: number[], i: number, end: number, width: number, target: number, gap: number, sinceFeature: number, side: number) {
  const ar = ratios[i]
  const due = sinceFeature >= RHYTHM_ROWS || (cards[i].favorite === true && sinceFeature >= FAVORITE_ROWS)
  if (!due || ar < FEATURE_MIN || ar > FEATURE_MAX) return null

  const guess = width - ar * (2 * target + gap) - gap
  if (guess < target * 1.6) return null
  const r1 = fitRow(ratios, i + 1, end, guess, target, gap)
  if (!r1.full) return null
  const r2 = fitRow(ratios, r1.end, end, guess, target, gap)
  if (!r2.full) return null

  // Rows of n items fill W: h = (W - gap(n-1)) / S. The big tile is ar·(h1 + h2 + gap) wide and W = width - gap - its width.
  const n1 = r1.end - i - 1
  const n2 = r2.end - r1.end
  let s1 = 0
  let s2 = 0
  for (let j = i + 1; j < r1.end; j++) s1 += ratios[j]
  for (let j = r1.end; j < r2.end; j++) s2 += ratios[j]
  const c1 = gap * (n1 - 1)
  const c2 = gap * (n2 - 1)
  const w = (width - gap - ar * (gap - c1 / s1 - c2 / s2)) / (1 + ar / s1 + ar / s2)
  const h1 = (w - c1) / s1
  const h2 = (w - c2) / s2
  if ([h1, h2].some((h) => h < target * 0.7 || h > target * 1.45)) return null

  const height = h1 + h2 + gap
  const bigW = ar * height
  const rowsLeft = side > 0 ? 0 : bigW + gap
  const tiles: Tile[] = [{ kind: 'tile', index: i, top: 0, left: side > 0 ? w + gap : 0, width: bigW, height, feature: true }]
  let left = rowsLeft
  for (let j = i + 1; j < r1.end; j++) {
    tiles.push({ kind: 'tile', index: j, top: 0, left, width: ratios[j] * h1, height: h1, feature: false })
    left += ratios[j] * h1 + gap
  }
  left = rowsLeft
  for (let j = r1.end; j < r2.end; j++) {
    tiles.push({ kind: 'tile', index: j, top: h1 + gap, left, width: ratios[j] * h2, height: h2, feature: false })
    left += ratios[j] * h2 + gap
  }
  return { tiles, height, end: r2.end }
}

/** Tiles intersecting a rectangle in grid coordinates (drag selection). */
export function tilesIn(items: Item[], r: { x: number; y: number; w: number; h: number }): number[] {
  const out: number[] = []
  for (const it of items) {
    if (it.kind !== 'tile') continue
    if (it.top > r.y + r.h || it.top + it.height < r.y || it.left > r.x + r.w || it.left + it.width < r.x) continue
    out.push(it.index)
  }
  return out
}

/** Where a tile's picture is on screen: a list row's thumbnail, else the tile itself (viewer zoom origin). */
export function pictureRect(tile: Element | null): DOMRect | undefined {
  return (tile?.querySelector('.row-thumb') ?? tile)?.getBoundingClientRect()
}
