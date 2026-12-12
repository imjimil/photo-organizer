/** A place on the world map: x = longitude + 180, y = 90 − latitude (degrees). */
export interface MapPoint {
  id: string
  x: number
  y: number
  count: number
}

/** Places drawn as one marker: at their photo-weighted centre, named after the biggest. */
export interface Cluster {
  id: string
  x: number
  y: number
  count: number
  members: string[]
}

/** The part of the world showing, as an SVG viewBox in map degrees. */
export interface View {
  x: number
  y: number
  w: number
  h: number
}

/** The world's drawable part: no poles (84°N to 60°S), as the static map had. */
export const WORLD = { x: 0, y: 6, w: 360, h: 144 }
export const MAX_ZOOM = 12

/** Level n is drawn at 2^(n − 4) px a degree: 1⁄16 (the whole world in a few pixels) to 1024. */
const LEVELS = 15
const levelScale = (n: number) => 2 ** (n - 4)
const byWeight = (a: { count: number; id: string }, b: { count: number; id: string }) => b.count - a.count || (a.id < b.id ? -1 : 1)

/**
 * Clusters places for a map at `scale` pixels per degree, so markers `radiusPx` in radius never overlap. Built from
 * the finest level up: each level merges the clusters of the level below that sit closer than a marker's width,
 * so a cluster is always a union of the next level's clusters and zooming in only ever splits.
 */
export function cluster(points: MapPoint[], scale: number, radiusPx: number): Cluster[] {
  const target = Math.min(LEVELS - 1, Math.max(0, Math.floor(Math.log2(scale)) + 4))
  let level: Cluster[] = [...points].sort(byWeight).map((p) => ({ id: p.id, x: p.x, y: p.y, count: p.count, members: [p.id] }))
  for (let n = LEVELS - 1; n >= target; n--) {
    const near = (2 * radiusPx) / levelScale(n)
    const used = new Set<number>()
    const next: Cluster[] = []
    // Biggest first: a cluster takes in the smaller ones around it and keeps its name.
    for (let i = 0; i < level.length; i++) {
      if (used.has(i)) continue
      const c = level[i]
      const group = [c]
      for (let j = i + 1; j < level.length; j++) {
        if (!used.has(j) && Math.hypot(level[j].x - c.x, level[j].y - c.y) < near) {
          used.add(j)
          group.push(level[j])
        }
      }
      const count = group.reduce((t, g) => t + g.count, 0)
      next.push({
        id: c.id,
        x: group.reduce((t, g) => t + g.x * g.count, 0) / count,
        y: group.reduce((t, g) => t + g.y * g.count, 0) / count,
        count,
        members: group.flatMap((g) => g.members),
      })
    }
    level = next.sort(byWeight)
  }
  return level
}

/** The view moved back onto the world if it hangs off an edge. */
export function clampPan(v: View): View {
  return {
    x: Math.min(Math.max(v.x, WORLD.x), WORLD.x + WORLD.w - v.w),
    y: Math.min(Math.max(v.y, WORLD.y), WORLD.y + WORLD.h - v.h),
    w: v.w,
    h: v.h,
  }
}

/** Zooms by `factor` about the map point `px, py`, which stays put on screen; between 1× and 12× of `base`. */
export function zoomAt(v: View, base: View, factor: number, px: number, py: number): View {
  const w = Math.min(base.w, Math.max(base.w / MAX_ZOOM, v.w / factor))
  const k = w / v.w
  return clampPan({ x: px - (px - v.x) * k, y: py - (py - v.y) * k, w, h: v.h * k })
}
