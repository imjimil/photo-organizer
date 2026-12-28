import { describe, expect, it } from 'vitest'
import { DAY_GAP, DAY_LABEL, gapFor, layoutSections, tilesIn, type Item, type Sized, type Tile } from './layout'

// Deterministic mix of shapes like a real quotes folder: square posts, tall screenshots, wide photos.
const SHAPES = [
  [1080, 1080],
  [1080, 1350],
  [1179, 2556],
  [1600, 900],
  [1200, 800],
  [800, 1000],
  [2400, 1000],
]
const cards = (n: number, fav: (i: number) => boolean = () => false): Sized[] =>
  Array.from({ length: n }, (_, i) => {
    const [width, height] = SHAPES[(i * 5 + (i >> 2)) % SHAPES.length]
    return { id: i + 1, name: `img_${i}.jpg`, width, height, mtime: 1_700_000_000, favorite: fav(i) }
  })

const tiles = (items: ReturnType<typeof layoutSections>['items']) => items.filter((it): it is Tile => it.kind === 'tile')

describe('layoutSections', () => {
  const W = 1200
  const H = 180
  const gap = gapFor(H)

  for (const features of [false, true]) {
    it(`places every card once, in order (features: ${features})`, () => {
      const cs = cards(300, (i) => i % 17 === 0)
      const t = tiles(layoutSections(cs, W, H, 'none', { features }).items)
      expect(t.map((x) => x.index).sort((a, b) => a - b)).toEqual(cs.map((_, i) => i))
    })

    it(`keeps tiles inside the width and never overlapping (features: ${features})`, () => {
      const t = tiles(layoutSections(cards(300, (i) => i % 11 === 0), W, H, 'none', { features }).items)
      for (const a of t) {
        expect(a.left).toBeGreaterThanOrEqual(-0.01)
        expect(a.left + a.width).toBeLessThanOrEqual(W + 0.01)
      }
      for (let i = 0; i < t.length; i++)
        for (let j = i + 1; j < Math.min(t.length, i + 40); j++) {
          const [a, b] = [t[i], t[j]]
          const overlap = a.left < b.left + b.width - 0.5 && b.left < a.left + a.width - 0.5 && a.top < b.top + b.height - 0.5 && b.top < a.top + a.height - 0.5
          expect(overlap, `${a.index} overlaps ${b.index}`).toBe(false)
        }
    })
  }

  it('fills full rows edge to edge', () => {
    const t = tiles(layoutSections(cards(200), W, H, 'none').items)
    const rows = new Map<number, Tile[]>()
    t.forEach((x) => rows.set(Math.round(x.top), [...(rows.get(Math.round(x.top)) ?? []), x]))
    const all = [...rows.values()]
    for (const row of all.slice(0, -1)) {
      const last = row[row.length - 1]
      expect(last.left + last.width).toBeCloseTo(W, 0)
    }
  })

  it('adds feature blocks whose big tile keeps its shape and spans two rows', () => {
    const cs = cards(400)
    const t = tiles(layoutSections(cs, W, H, 'none', { features: true }).items)
    const big = t.filter((x) => x.feature)
    expect(big.length).toBeGreaterThan(3)
    for (const b of big) {
      const c = cs[b.index]
      expect(b.width / b.height).toBeCloseTo(c.width / c.height, 2)
      expect(b.height).toBeGreaterThan(H * 1.6)
    }
  })

  it('prefers favorites for feature blocks', () => {
    const fav = new Set([40, 41, 42, 43, 44, 45, 46, 47])
    const cs = cards(120, (i) => fav.has(i))
    const big = tiles(layoutSections(cs, W, H, 'none', { features: true }).items).filter((x) => x.feature)
    expect(big.some((b) => fav.has(b.index))).toBe(true)
  })

  it('skips feature blocks when the window is too narrow for them', () => {
    const t = tiles(layoutSections(cards(200), 600, H, 'none', { features: true }).items)
    expect(t.some((x) => x.feature)).toBe(false)
  })

  it('handles missing dimensions without NaN', () => {
    const cs = cards(10).map((c, i) => (i === 3 ? { ...c, width: 0, height: 0 } : c))
    const t = tiles(layoutSections(cs, W, H, 'none', { features: true }).items)
    expect(t.every((x) => Number.isFinite(x.width) && Number.isFinite(x.height) && Number.isFinite(x.top))).toBe(true)
  })

  it('uses the gap between rows', () => {
    const t = tiles(layoutSections(cards(60), W, H, 'none').items)
    const tops = [...new Set(t.map((x) => Math.round(x.top * 100) / 100))].sort((a, b) => a - b)
    const firstRow = t.filter((x) => x.top === t[0].top)
    expect(tops[1] - tops[0]).toBeCloseTo(firstRow[0].height + gap, 1)
  })
})

describe('tilesIn', () => {
  it('returns the tiles a rectangle touches', () => {
    const { items } = layoutSections(cards(30), 1200, 180, 'none')
    const t = tiles(items)
    const first = t[0]
    expect(tilesIn(items, { x: first.left + 2, y: first.top + 2, w: 4, h: 4 })).toEqual([first.index])
    expect(tilesIn(items, { x: 0, y: 0, w: 1200, h: 100000 }).length).toBe(30)
  })
})

describe('layouts', () => {
  const W = 1000
  const at = (y: number, mo: number, d: number) => new Date(y, mo - 1, d, 12).getTime() / 1000
  const dated = (dates: number[]): Sized[] => dates.map((t, i) => ({ id: i + 1, name: `p${i}.jpg`, width: 1600, height: 900, mtime: t, taken: t }))

  it('square: equal square tiles in columns that fill the width, in order', () => {
    const t = tiles(layoutSections(cards(50), W, 150, 'none', { layout: 'square' }).items)
    expect(t.map((x) => x.index)).toEqual(cards(50).map((_, i) => i))
    const size = t[0].width
    expect(t.every((x) => Math.abs(x.width - size) < 0.01 && Math.abs(x.height - size) < 0.01)).toBe(true)
    const cols = t.filter((x) => x.top === t[0].top)
    expect(cols.length).toBeGreaterThanOrEqual(5)
    const last = cols[cols.length - 1]
    expect(last.left + last.width).toBeCloseTo(W, 1)
    expect(t[cols.length].top - t[0].top).toBeCloseTo(size + gapFor(150), 1)
  })

  it('list: one full-width row per item', () => {
    const t = tiles(layoutSections(cards(20), W, 150, 'none', { layout: 'list' }).items)
    expect(t.length).toBe(20)
    expect(t.every((x) => x.left === 0 && x.width === W)).toBe(true)
    for (let i = 1; i < t.length; i++) expect(t[i].top).toBeGreaterThan(t[i - 1].top + t[i - 1].height - 0.01)
  })

  it('list: a header per day', () => {
    const cs = dated([at(2024, 11, 20), at(2024, 11, 3), at(2024, 11, 3), at(2023, 5, 1)])
    const headers = layoutSections(cs, W, 150, 'day', { layout: 'list' }).items.filter((x) => x.kind === 'header')
    expect(headers.map((h) => h.ids)).toEqual([[1], [2, 3], [4]])
    expect(headers.every((h) => !h.quiet)).toBe(true)
  })
})

describe('days that flow', () => {
  const W = 1000
  const H = 150
  /** `days[i]` photos on the i-th day back from Nov 20, 2024. */
  const days = (...counts: number[]): Sized[] => {
    let id = 0
    return counts.flatMap((n, d) =>
      Array.from({ length: n }, () => {
        const [width, height] = SHAPES[(id * 5 + (id >> 2)) % SHAPES.length]
        const taken = new Date(2024, 10, 20 - d, 12).getTime() / 1000
        return { id: ++id, name: `p${id}.jpg`, width, height, mtime: taken, taken }
      }),
    )
  }
  const headers = (items: Item[]) => items.filter((x) => x.kind === 'header')
  const rowsOf = (items: Item[]) => {
    const rows = new Map<number, Tile[]>()
    for (const t of tiles(items)) rows.set(t.top, [...(rows.get(t.top) ?? []), t])
    return [...rows.values()]
  }

  it('puts quiet days in the same rows, with more space where the day changes', () => {
    const { items } = layoutSections(days(1, 2, 1, 1), W, H, 'day')
    const row = rowsOf(items)[0]
    expect(row.length).toBeGreaterThan(2)
    expect(row[1].left - (row[0].left + row[0].width)).toBeCloseTo(DAY_GAP, 5)
    expect(row[2].left - (row[1].left + row[1].width)).toBeCloseTo(gapFor(H), 5)
  })

  it('labels each quiet day once, over its first photo', () => {
    const { items } = layoutSections(days(1, 2, 1, 1, 2, 1, 1), W, H, 'day')
    const t = tiles(items)
    const labels = headers(items)
    expect(labels.map((l) => l.ids)).toEqual([[1], [2, 3], [4], [5], [6, 7], [8], [9]])
    for (const l of labels) {
      const first = t.find((x) => x.index === l.ids[0] - 1)!
      expect(l.quiet).toBe(true)
      expect(l.left).toBeCloseTo(first.left, 5)
      expect(first.top - l.top).toBeCloseTo(DAY_LABEL, 5)
    }
  })

  it('gives a busy day its own header and rows', () => {
    const { items } = layoutSections(days(1, 1, 24, 1, 1), W, H, 'day')
    const busy = headers(items).filter((h) => !h.quiet)
    expect(busy.map((h) => h.ids.length)).toEqual([24])
    for (const row of rowsOf(items)) expect(new Set(row.map((t) => (t.index < 2 ? 0 : t.index < 26 ? 1 : 2))).size).toBe(1)
  })

  it('keeps the order, stays inside the width, and never overlaps', () => {
    for (const layout of ['justified', 'square'] as const) {
      const cs = days(1, 2, 1, 1, 24, 3, 1, 1, 1, 2, 1, 40, 1, 1, 2, 1, 1, 1, 3, 1)
      const { items } = layoutSections(cs, W, H, 'day', { layout, features: true })
      expect(tiles(items).map((t) => t.index).sort((a, b) => a - b)).toEqual(cs.map((_, i) => i))
      expect(items.every((x, i) => i === 0 || x.top >= items[i - 1].top)).toBe(true)
      for (const row of rowsOf(items))
        for (const [i, t] of row.sort((a, b) => a.left - b.left).entries()) {
          expect(t.left + t.width).toBeLessThanOrEqual(W + 0.01)
          if (i) expect(t.left).toBeGreaterThanOrEqual(row[i - 1].left + row[i - 1].width - 0.01)
        }
    }
  })

  it('fills every row, and no photo is left alone at the end of a run', () => {
    for (let n = 8; n < 40; n++) {
      const rows = rowsOf(layoutSections(days(...Array<number>(n).fill(1)), W, H, 'day').items)
      for (const row of rows) {
        const last = row[row.length - 1]
        expect(last.left + last.width, `${n} days`).toBeCloseTo(W, 0)
        expect(last.height).toBeGreaterThan(H * 0.59)
        expect(last.height).toBeLessThan(H * 1.51)
      }
    }
  })

  it('fills the last row of a busy day too', () => {
    for (let n = 14; n < 40; n++)
      for (const row of rowsOf(layoutSections(days(n), W, H, 'day').items)) {
        const last = row[row.length - 1]
        expect(last.left + last.width, `${n} photos`).toBeCloseTo(W, 0)
      }
  })

  it('a few photos keep their size instead of being blown up', () => {
    const t = tiles(layoutSections(days(1), W, H, 'day').items)
    expect(t[0].height).toBe(H)
  })

  it('a page that arrives above changes nothing below it', () => {
    const cs = days(1, 2, 1, 1, 3, 1, 1, 1, 2, 1, 24, 1, 1, 2, 1, 1, 1, 3, 1)
    const from = 9
    const below = layoutSections(cs.slice(from), W, H, 'day', { features: true }).items
    const all = layoutSections(cs, W, H, 'day', { features: true, breaks: new Set([cs[from].id]) }).items
    const shift = tiles(all).find((t) => t.index === from)!.top - tiles(below)[0].top
    expect(tiles(all).filter((t) => t.index >= from).map((t) => [t.index - from, t.top - shift, t.left, t.width])).toEqual(tiles(below).map((t) => [t.index, t.top, t.left, t.width]))
  })

  it('a page that starts in the middle of a day splits that day once, under keys of its own', () => {
    const cs = days(9)
    const headers = layoutSections(cs, W, H, 'day', { breaks: new Set([cs[3].id, cs[6].id]) }).items.filter((i) => i.kind === 'header')
    expect(headers.map((h) => h.ids.length)).toEqual([3, 3, 3])
    expect(new Set(headers.map((h) => h.key)).size).toBe(3)
  })
})
