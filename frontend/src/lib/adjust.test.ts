import { describe, expect, it } from 'vitest'
import { curve, filterValues, LOOKS, NONE, sameAdjust, saturation } from './adjust'

describe('adjust', () => {
  it('changes nothing at rest', () => {
    for (let v = 0; v <= 255; v++) expect(Math.abs(curve(v / 255, 1, [0, 0, 0, 0]) * 255 - v)).toBeLessThan(0.01)
    expect(saturation(0).slice(0, 3)).toEqual([1, 0, 0])
  })

  // The same numbers as crates/opal-core/tests/adjust.rs: the preview is what gets saved.
  it('matches the saved picture', () => {
    const a: [number, number, number, number] = [0.5, 0.3, 0, 0.4]
    const got = (
      [
        [0.5, 0],
        [0.5, 1],
        [0.5, 2],
        [0.1, 0],
        [0.9, 2],
      ] as const
    ).map(([v, c]) => Math.round(curve(v, c, a) * 10_000) / 10_000)
    expect(got).toEqual([0.6784, 0.6584, 0.6377, 0.0778, 1])
  })

  it('gives the filter a table per channel and a 4×5 color matrix', () => {
    const f = filterValues([0, 0, -1, 0])
    expect(f.tables[0].split(' ')).toHaveLength(256)
    const m = f.matrix.split(' ').map(Number)
    expect(m).toHaveLength(20)
    expect(m.slice(0, 3).map((x) => Math.round(x * 10_000) / 10_000)).toEqual([0.2126, 0.7152, 0.0722])
    expect(m.slice(15)).toEqual([0, 0, 0, 1, 0])
  })
})

describe('looks', () => {
  it('start with the photo as taken, and are all different and in range', () => {
    expect(LOOKS[0][1]).toEqual(NONE)
    expect(new Set(LOOKS.map(([, a]) => a.join())).size).toBe(LOOKS.length)
    for (const [, a] of LOOKS) for (const v of a) expect(Math.abs(v)).toBeLessThanOrEqual(1)
    expect(sameAdjust([0.1, 0, 0, 0], [0.102, 0, 0, 0])).toBe(true)
    expect(sameAdjust([0.1, 0, 0, 0], [0.12, 0, 0, 0])).toBe(false)
  })
})
