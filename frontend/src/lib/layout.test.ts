import { describe, expect, it } from 'vitest'
import { gapFor, layoutSections, tilesIn, type Sized, type Tile } from './layout'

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
      const t = tiles(layoutSections(cs, W, H, false, { features }).items)
      expect(t.map((x) => x.index).sort((a, b) => a - b)).toEqual(cs.map((_, i) => i))
    })

    it(`keeps tiles inside the width and never overlapping (features: ${features})`, () => {
      const t = tiles(layoutSections(cards(300, (i) => i % 11 === 0), W, H, false, { features }).items)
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
    const t = tiles(layoutSections(cards(200), W, H, false).items)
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
    const t = tiles(layoutSections(cs, W, H, false, { features: true }).items)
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
    const big = tiles(layoutSections(cs, W, H, false, { features: true }).items).filter((x) => x.feature)
    expect(big.some((b) => fav.has(b.index))).toBe(true)
  })

  it('skips feature blocks when the window is too narrow for them', () => {
    const t = tiles(layoutSections(cards(200), 600, H, false, { features: true }).items)
    expect(t.some((x) => x.feature)).toBe(false)
  })

  it('handles missing dimensions without NaN', () => {
    const cs = cards(10).map((c, i) => (i === 3 ? { ...c, width: 0, height: 0 } : c))
    const t = tiles(layoutSections(cs, W, H, false, { features: true }).items)
    expect(t.every((x) => Number.isFinite(x.width) && Number.isFinite(x.height) && Number.isFinite(x.top))).toBe(true)
  })

  it('uses the gap between rows', () => {
    const t = tiles(layoutSections(cards(60), W, H, false).items)
    const tops = [...new Set(t.map((x) => Math.round(x.top * 100) / 100))].sort((a, b) => a - b)
    const firstRow = t.filter((x) => x.top === t[0].top)
    expect(tops[1] - tops[0]).toBeCloseTo(firstRow[0].height + gap, 1)
  })
})

describe('tilesIn', () => {
  it('returns the tiles a rectangle touches', () => {
    const { items } = layoutSections(cards(30), 1200, 180, false)
    const t = tiles(items)
    const first = t[0]
    expect(tilesIn(items, { x: first.left + 2, y: first.top + 2, w: 4, h: 4 })).toEqual([first.index])
    expect(tilesIn(items, { x: 0, y: 0, w: 1200, h: 100000 }).length).toBe(30)
  })
})
