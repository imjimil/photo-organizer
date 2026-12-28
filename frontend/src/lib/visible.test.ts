import { describe, expect, it } from 'vitest'
import { layoutSections, type Sized } from './layout'
import { anchorDelta, boxesOf, flipFrom, visibleRange } from './visible'
import { rowHeightOf, stepZoom, ZOOM_ROWS } from './zoom'

const cards = (n: number, from = 0): Sized[] =>
  Array.from({ length: n }, (_, k) => {
    const i = k + from
    const taken = 1_700_000_000 - Math.floor(i / 3) * 86_400 - (i % 90 === 0 ? 0 : 60)
    return { id: i, name: `${i}.jpg`, width: [1600, 900, 1000][i % 3], height: [900, 1600, 1000][(i * 7) % 3], mtime: taken, taken, favorite: i % 13 === 0 }
  })

describe('visibleRange', () => {
  it('finds what a full scan finds', () => {
    for (const layout of ['justified', 'square', 'list'] as const) {
      const { items, height } = layoutSections(cards(900), 1100, 150, layout === 'square' ? 'none' : 'day', { layout, features: true })
      const tallest = Math.max(...items.map((x) => (x.kind === 'tile' ? x.height : 46)))
      for (let lo = -200; lo < height; lo += 377) {
        const hi = lo + 900
        const touching = items.flatMap((x, i) => (x.top <= hi && x.top + (x.kind === 'tile' ? x.height : 46) >= lo ? [i] : []))
        const [a, b] = visibleRange(items, lo, hi, tallest)
        for (const i of touching) expect(i >= a && i < b).toBe(true)
        expect(b - a).toBeLessThan(touching.length + 60)
      }
    }
  })
})

describe('flipFrom', () => {
  it('puts the new box exactly where the old one was on screen', () => {
    const old = { left: 40, top: 900, width: 300, height: 200 }
    const now = { left: 200, top: 1500, width: 150, height: 100 }
    const [, dx, dy, sx, sy] = /translate\((.+)px, (.+)px\) scale\((.+), (.+)\)/.exec(flipFrom(old, now, 500))!.map(Number)
    expect(now.left + dx).toBeCloseTo(old.left)
    expect(now.top - 500 + dy).toBeCloseTo(old.top) // the view scrolled 500 further
    expect([now.width * sx, now.height * sy]).toEqual([300, 200])
  })
})

describe('anchorDelta', () => {
  const at = (cs: Sized[], h = 150) => boxesOf(layoutSections(cs, 1100, h, 'day').items, cs)
  const onScreen = (b: ReturnType<typeof at>, top: number) => [...b].find(([, x]) => x.top + x.height > top)![0]

  it('keeps the first photo in view where it is, whatever arrives, leaves or grows', () => {
    const was = at(cards(300, 100))
    const top = 2000
    const id = onScreen(was, top)
    for (const now of [at(cards(400)), at(cards(250, 150)), at(cards(300, 100), 260)]) {
      if (!now.has(id)) continue
      expect(now.get(id)!.top - anchorDelta(was, now, top)).toBeCloseTo(was.get(id)!.top)
    }
  })
  it('falls to the next photo when that one is gone, and does nothing for another list', () => {
    const was = at(cards(300))
    const id = onScreen(was, 1000)
    const now = at(cards(300).filter((c) => c.id !== id))
    const next = [...was.keys()][[...was.keys()].indexOf(id) + 1]
    expect(anchorDelta(was, now, 1000)).toBeCloseTo(now.get(next)!.top - was.get(next)!.top)
    expect(anchorDelta(was, at(cards(20, 5000)), 1000)).toBe(0)
  })
})

describe('zoom', () => {
  it('slides between the sizes, and steps to the next one', () => {
    expect(rowHeightOf(1)).toBe(ZOOM_ROWS[1])
    expect(rowHeightOf(1.5)).toBe((ZOOM_ROWS[1] + ZOOM_ROWS[2]) / 2)
    expect([stepZoom(1.4, 1), stepZoom(1.4, -1), stepZoom(2, 1), stepZoom(0, -1), stepZoom(4, 1)]).toEqual([2, 1, 3, 0, 4])
  })
})
