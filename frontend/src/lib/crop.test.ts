import { describe, expect, it } from 'vitest'
import { drag, withAspect, type Rect } from './crop'

const close = (r: Rect, want: Rect) => r.forEach((v, i) => expect(v).toBeCloseTo(want[i], 5))

describe('crop', () => {
  it('moves the whole rectangle and keeps it on the picture', () => {
    close(drag([0.2, 0.2, 0.5, 0.5], 'move', 0.1, -0.1, null, 1), [0.3, 0.1, 0.5, 0.5])
    close(drag([0.2, 0.2, 0.5, 0.5], 'move', 0.9, 0.9, null, 1), [0.5, 0.5, 0.5, 0.5])
  })

  it('pulls one edge or corner, never inside out or off the picture', () => {
    close(drag([0.2, 0.2, 0.5, 0.5], 'e', 0.1, 0, null, 1), [0.2, 0.2, 0.6, 0.5])
    close(drag([0.2, 0.2, 0.5, 0.5], 'nw', -0.5, -0.5, null, 1), [0, 0, 0.7, 0.7])
    const tiny = drag([0.2, 0.2, 0.5, 0.5], 'w', 0.9, 0, null, 1)
    expect(tiny[2]).toBeGreaterThan(0.01)
    expect(tiny[0] + tiny[2]).toBeCloseTo(0.7, 5)
  })

  it('keeps a fixed shape while a corner is pulled', () => {
    // A square on a 2:1 picture is half as wide (in fractions) as it is tall.
    const r = drag([0.1, 0.1, 0.25, 0.5], 'se', 0.2, 0, 1, 2)
    expect((r[2] * 2) / r[3]).toBeCloseTo(1, 5)
    expect(r[0]).toBeCloseTo(0.1, 5)
  })

  it('fits a shape inside the current crop, centred', () => {
    close(withAspect([0, 0, 1, 1], 1, 2), [0.25, 0, 0.5, 1])
    close(withAspect([0, 0, 1, 1], 16 / 9, 16 / 9), [0, 0, 1, 1])
  })
})
