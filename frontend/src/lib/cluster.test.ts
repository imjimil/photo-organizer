import { describe, expect, it } from 'vitest'
import { clampPan, cluster, zoomAt, type MapPoint, type View } from './cluster'

// A few cities, as world points (x = lon + 180, y = 90 - lat).
const pts: MapPoint[] = [
  { id: 'paris', x: 182.35, y: 41.14, count: 40 },
  { id: 'versailles', x: 182.13, y: 41.2, count: 5 },
  { id: 'lyon', x: 184.83, y: 44.24, count: 12 },
  { id: 'nyc', x: 106, y: 49.29, count: 30 },
  { id: 'boston', x: 108.94, y: 47.64, count: 8 },
]

describe('cluster', () => {
  it('gives the same clusters for the same points, whatever their order', () => {
    const a = cluster(pts, 2, 22)
    const b = cluster([...pts].reverse(), 2, 22)
    expect(b).toEqual(a)
  })

  it('counts every photo of its places', () => {
    for (const scale of [1, 4, 30, 400]) {
      const cs = cluster(pts, scale, 22)
      expect(cs.reduce((n, c) => n + c.count, 0)).toBe(95)
      for (const c of cs) expect(c.count).toBe(pts.filter((p) => c.members.includes(p.id)).reduce((n, p) => n + p.count, 0))
    }
  })

  it('splits clusters as it zooms in: each new cluster lies inside one of the old', () => {
    let before = cluster(pts, 1, 22)
    for (const scale of [2, 4, 8, 16, 64, 400]) {
      const after = cluster(pts, scale, 22)
      expect(after.length).toBeGreaterThanOrEqual(before.length)
      for (const c of after) expect(before.some((b) => c.members.every((m) => b.members.includes(m)))).toBe(true)
      before = after
    }
    expect(cluster(pts, 400, 22)).toHaveLength(5)
  })

  it('names a cluster after its biggest place, so a marker keeps its identity as it splits', () => {
    expect(cluster(pts, 1, 22).find((c) => c.members.includes('versailles'))?.id).toBe('paris')
  })
})

describe('view', () => {
  const base: View = { x: 90, y: 30, w: 120, h: 48 }

  it('zooms about a point, which stays where it was on screen', () => {
    const v = zoomAt(base, base, 3, 120, 40)
    expect(v.w).toBeCloseTo(40)
    expect((120 - v.x) / v.w).toBeCloseTo((120 - base.x) / base.w)
    expect((40 - v.y) / v.h).toBeCloseTo((40 - base.y) / base.h)
  })

  it('zooms between 1× and 12× of the first view', () => {
    expect(zoomAt(base, base, 100, 150, 50).w).toBeCloseTo(10)
    expect(zoomAt(base, base, 0.1, 150, 50).w).toBeCloseTo(120)
  })

  it('keeps the view on the world', () => {
    expect(clampPan({ x: -50, y: -20, w: 40, h: 16 })).toEqual({ x: 0, y: 6, w: 40, h: 16 })
    expect(clampPan({ x: 340, y: 200, w: 40, h: 16 })).toEqual({ x: 320, y: 134, w: 40, h: 16 })
  })
})
