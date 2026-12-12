import { describe, expect, it } from 'vitest'
import { FIT, linkedZoom, pan, panes, withoutPane, type ZoomState } from './compare'

/** Where in the picture (fractions) a point `u, v` (in fitted-picture widths and heights from the pane's centre) is. */
const under = (s: ZoomState, u: number, v: number) => [s.cx + u / s.scale, s.cy + v / s.scale]

describe('compare', () => {
  it('lays panes out 2 side by side, 3 in a row, 4 in a 2×2', () => {
    expect(panes(2)).toEqual({ cols: 2, rows: 1 })
    expect(panes(3)).toEqual({ cols: 3, rows: 1 })
    expect(panes(4)).toEqual({ cols: 2, rows: 2 })
  })

  it('zooming at a point keeps that point under the pointer, in every pane alike', () => {
    const at = { u: 0.3, v: -0.2 }
    const before = under(FIT, at.u, at.v)
    const z = linkedZoom(FIT, at, 2.5)
    expect(z.scale).toBe(2.5)
    const after = under(z, at.u, at.v)
    expect(after[0]).toBeCloseTo(before[0])
    expect(after[1]).toBeCloseTo(before[1])
    // Zooming out past fit comes back to the whole picture, centred.
    expect(linkedZoom(z, at, 0.1)).toEqual(FIT)
  })

  it('never pans past the picture’s edge', () => {
    const z = linkedZoom(FIT, { u: 0, v: 0 }, 2)
    expect(pan(z, 10, 0).cx).toBeCloseTo(0.25)
    expect(pan(z, -10, 0).cx).toBeCloseTo(0.75)
    expect(pan(FIT, 1, 1)).toEqual(FIT)
  })

  it('taking a photo out narrows the set; with one left, it opens in the viewer', () => {
    expect(withoutPane([1, 2, 3], 2)).toEqual({ ids: [1, 3] })
    expect(withoutPane([1, 2], 1)).toEqual({ ids: [2], open: 2 })
  })
})
