import { dateOf, dayKey, dayLabel, quietLabel } from './dates'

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
  /** A day's title. A quiet day's sits over its first photo (`left`, `width`), sharing the row with its neighbours. */
  | { kind: 'header'; key: string; label: string; top: number; ids: number[]; quiet?: true; left?: number; width?: number }
  | { kind: 'tile'; index: number; top: number; left: number; width: number; height: number; feature: boolean }

export type Tile = Extract<Item, { kind: 'tile' }>

export const HEADER = 46
/** Between two quiet days in a row, and the strip above it that holds their dates. */
export const DAY_GAP = 14
export const DAY_LABEL = 22
/** A day that fills more rows than this on its own gets a header; the others flow together. */
const BUSY_ROWS = 1.5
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

/** Greedy justified row from `start`: the break whose height lands closest to `target`. `gapAt(j)` is the space before tile j. */
function fitRow(ratios: number[], start: number, end: number, width: number, target: number, gapAt: (j: number) => number): Row {
  let sum = 0
  let gaps = 0
  for (let j = start; j < end; j++) {
    sum += ratios[j]
    if (j > start) gaps += gapAt(j)
    const h = (width - gaps) / sum
    if (h <= target) {
      if (j > start) {
        const prev = (width - gaps + gapAt(j)) / (sum - ratios[j])
        if (prev / target < target / h) return { end: j, height: prev, full: true }
      }
      return { end: j + 1, height: h, full: true }
    }
  }
  return { end, height: target, full: false }
}

/** The rows of a run of quiet days. The last two are split again so that no photo ends up alone below a full row. */
function runRows(ratios: number[], start: number, end: number, width: number, target: number, gapAt: (j: number) => number): Row[] {
  const rows: Row[] = []
  for (let i = start; i < end; i = rows[rows.length - 1].end) rows.push(fitRow(ratios, i, end, width, target, gapAt))
  if (rows[rows.length - 1].full) return rows
  const kept = rows.slice(0, -2)
  const from = kept.length ? kept[kept.length - 1].end : start
  const fill = (a: number, b: number): Row => {
    let sum = 0
    let gaps = 0
    for (let j = a; j < b; j++) {
      sum += ratios[j]
      if (j > a) gaps += gapAt(j)
    }
    return { end: b, height: (width - gaps) / sum, full: true }
  }
  let best: Row[] | null = null
  let off = Infinity
  for (let k = from + 1; k <= end; k++) {
    const split = k < end ? [fill(from, k), fill(k, end)] : [fill(from, end)]
    if (split.some((r) => r.height < target * 0.6 || r.height > target * 1.5)) continue
    const far = Math.max(...split.map((r) => Math.abs(Math.log(r.height / target))))
    if (far < off) [best, off] = [split, far]
  }
  return best ? [...kept, ...best] : rows
}

export type Layout = 'justified' | 'square' | 'list'

/** Height of a details-list row. */
export const LIST_ROW = 52

export interface LayoutOptions {
  /** Allow feature blocks (one large tile beside two rows); justified only. */
  features?: boolean
  layout?: Layout
  /** Cards that start a loaded page: a row always starts there, so a page arriving above moves nothing below. */
  breaks?: Set<number>
}

/**
 * Tiles by day, or in one section. Quiet days flow: neighbours share rows, each with its date over its first
 * photo; a busy day keeps a header and rows of its own. `justified` rows keep every shape; every so often, and
 * for favorites, a feature block puts one tile at double height beside two rows. `square` is an even grid of
 * cropped tiles about `rowHeight` wide; `list` is one full-width row per item, with a header per day. Items come
 * out ordered by `top`.
 */
export function layoutSections(cards: Sized[], width: number, rowHeight: number, group: 'none' | 'day', opts: LayoutOptions = {}) {
  const items: Item[] = []
  if (width <= 0 || !cards.length) return { height: 0, items }
  const layout = opts.layout ?? 'justified'
  const grouped = group !== 'none'
  const gap = layout === 'list' ? 0 : gapFor(rowHeight)
  const evenGap = () => gap
  const ratios = cards.map(ratioOf)
  const features = layout === 'justified' && opts.features && width >= rowHeight * 4.5
  const cols = Math.max(1, Math.round((width + gap) / (rowHeight + gap)))
  const square = (width - gap * (cols - 1)) / cols

  const groups: { key: string; day: string; date: Date; start: number; end: number; cut: boolean }[] = []
  cards.forEach((c, i) => {
    const date = dateOf(c)
    const day = grouped ? dayKey(date) : ''
    const cut = opts.breaks?.has(c.id) ?? false
    const last = groups[groups.length - 1]
    if (last?.day === day && !cut) last.end = i + 1
    else groups.push({ key: last?.day === day ? `${last.key}+` : day, day, date, start: i, end: i + 1, cut })
  })
  const idsOf = (g: { start: number; end: number }) => cards.slice(g.start, g.end).map((c) => c.id)

  const quiet = (g: { start: number; end: number }) => {
    if (!grouped || layout === 'list') return false
    if (layout === 'square') return g.end - g.start <= cols * BUSY_ROWS
    let w = 0
    for (let i = g.start; i < g.end; i++) w += ratios[i] * rowHeight + gap
    return w <= width * BUSY_ROWS
  }

  /** Quiet days in shared rows. Returns the group after the run. */
  const flow = (from: number): number => {
    let to = from + 1
    while (to < groups.length && !groups[to].cut && quiet(groups[to])) to++
    const starts = new Map(groups.slice(from, to).map((g) => [g.start, g]))
    const [start, end] = [groups[from].start, groups[to - 1].end]
    const gapAt = layout === 'square' ? evenGap : (j: number) => (starts.has(j) ? DAY_GAP : gap)
    const rows: Row[] = []
    if (layout === 'square') for (let i = start; i < end; i += cols) rows.push({ end: Math.min(end, i + cols), height: square, full: true })
    else rows.push(...runRows(ratios, start, end, width, rowHeight, gapAt))
    let i = start
    for (const row of rows) {
      const labels: { g: (typeof groups)[number]; left: number; width: number }[] = []
      const tiles: Tile[] = []
      let left = 0
      for (let j = i; j < row.end; j++) {
        if (j > i) left += gapAt(j)
        const g = starts.get(j)
        if (g) {
          const before = labels[labels.length - 1]
          if (before) before.width = left - DAY_GAP / 2 - before.left
          labels.push({ g, left, width: width - left })
        }
        const w = layout === 'square' ? square : ratios[j] * row.height
        tiles.push({ kind: 'tile', index: j, top: 0, left, width: w, height: row.height, feature: false })
        left += w
      }
      if (i > start) top += labels.length ? DAY_GAP : gap
      for (const { g, ...at } of labels) items.push({ kind: 'header', key: g.key, label: quietLabel(g.date, at.width), top, ids: idsOf(g), quiet: true, ...at })
      if (labels.length) top += DAY_LABEL
      for (const t of tiles) items.push({ ...t, top })
      top += row.height
      i = row.end
    }
    top += DAY_GAP
    return to
  }

  let top = 4
  let sinceFeature = RHYTHM_ROWS - 2 // the first feature appears after a couple of rows, not at the very top
  let side = 1 // alternates the feature tile left / right
  for (let n = 0; n < groups.length; n++) {
    const g = groups[n]
    // A loaded page is laid out as if it were first, whatever is above it.
    if (g.cut) [sinceFeature, side] = [RHYTHM_ROWS - 2, 1]
    if (quiet(g)) {
      n = flow(n) - 1
      continue
    }
    if (grouped) {
      items.push({ kind: 'header', key: g.key, label: dayLabel(g.date), top, ids: idsOf(g) })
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
      // The last rows are fitted together, so the section ends flush.
      let row = fitRow(ratios, i, g.end, width, rowHeight, evenGap)
      const next = row.end < g.end ? fitRow(ratios, row.end, g.end, width, rowHeight, evenGap) : row
      if (next.end === g.end && !next.full) row = runRows(ratios, i, g.end, width, rowHeight, evenGap)[0]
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
  const evenGap = () => gap
  const r1 = fitRow(ratios, i + 1, end, guess, target, evenGap)
  if (!r1.full) return null
  const r2 = fitRow(ratios, r1.end, end, guess, target, evenGap)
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
