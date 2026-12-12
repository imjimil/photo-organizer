/**
 * Compare's shared zoom: every pane shows the same part of its own picture. `cx, cy` is the point of the picture
 * (fractions) at the pane's centre; `scale` 1 is the whole picture fitted.
 */
export interface ZoomState {
  scale: number
  cx: number
  cy: number
}

export const FIT: ZoomState = { scale: 1, cx: 0.5, cy: 0.5 }
export const MAX_SCALE = 8

/** Keeps the picture covering the pane: the centre can't come nearer an edge than half the visible part. */
function clamp(s: ZoomState): ZoomState {
  if (s.scale <= 1) return FIT
  const half = 0.5 / s.scale
  const c = (v: number) => Math.min(1 - half, Math.max(half, v))
  return { scale: s.scale, cx: c(s.cx), cy: c(s.cy) }
}

/**
 * Zooms by `factor` at `at`: a point `u, v` fitted-picture widths and heights from a pane's centre (the same in
 * every pane), so what's under the pointer stays there.
 */
export function linkedZoom(s: ZoomState, at: { u: number; v: number }, factor: number): ZoomState {
  const scale = Math.min(MAX_SCALE, s.scale * factor)
  if (scale <= 1) return FIT
  const fx = s.cx + at.u / s.scale
  const fy = s.cy + at.v / s.scale
  return clamp({ scale, cx: fx - at.u / scale, cy: fy - at.v / scale })
}

/** Moves the view by `du, dv` fitted-picture widths and heights (a drag), within the picture. */
export function pan(s: ZoomState, du: number, dv: number): ZoomState {
  return clamp({ scale: s.scale, cx: s.cx - du / s.scale, cy: s.cy - dv / s.scale })
}

/** Columns and rows for `n` panes: 2 side by side, 3 in a row, 4 in a 2×2. */
export function panes(n: number): { cols: number; rows: number } {
  return n === 4 ? { cols: 2, rows: 2 } : { cols: Math.max(1, n), rows: 1 }
}

/** The set without `id`; with one photo left, that photo is to open in the viewer. */
export function withoutPane(ids: number[], id: number): { ids: number[]; open?: number } {
  const left = ids.filter((x) => x !== id)
  return left.length === 1 ? { ids: left, open: left[0] } : { ids: left }
}
