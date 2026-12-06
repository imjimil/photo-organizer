/** `[x, y, w, h]`: fractions of the (turned) picture. */
export type Rect = [number, number, number, number]
/** What is being dragged: the whole rectangle, an edge or a corner (compass points). */
export type Handle = 'move' | 'n' | 's' | 'e' | 'w' | 'ne' | 'nw' | 'se' | 'sw'

/** The smallest crop, as a fraction of each side. */
const MIN = 0.02
const clamp = (v: number, lo: number, hi: number) => Math.min(hi, Math.max(lo, v))

/**
 * `r` after dragging `handle` by `dx`, `dy` (fractions of the picture), kept on the picture and never smaller
 * than 2% a side. With `aspect` (width ÷ height in pixels) the shape is kept; `picture` is the picture's own
 * width ÷ height, which turns pixel shapes into fraction shapes.
 */
export function drag(r: Rect, handle: Handle, dx: number, dy: number, aspect: number | null, picture: number): Rect {
  const [x, y, w, h] = r
  if (handle === 'move') return [clamp(x + dx, 0, 1 - w), clamp(y + dy, 0, 1 - h), w, h]
  let [left, top, right, bottom] = [x, y, x + w, y + h]
  if (handle.includes('w')) left = clamp(left + dx, 0, right - MIN)
  if (handle.includes('e')) right = clamp(right + dx, left + MIN, 1)
  if (handle.includes('n')) top = clamp(top + dy, 0, bottom - MIN)
  if (handle.includes('s')) bottom = clamp(bottom + dy, top + MIN, 1)
  if (!aspect) return [left, top, right - left, bottom - top]
  // Keep the shape: follow the side that moved more, then shrink both to stay on the picture.
  const ratio = aspect / picture // width ÷ height, in fractions
  const sideways = handle === 'e' || handle === 'w' || (handle.length === 2 && Math.abs(dx) / w >= Math.abs(dy) / h)
  let [nw, nh] = sideways ? [right - left, (right - left) / ratio] : [(bottom - top) * ratio, bottom - top]
  const roomW = handle.includes('w') ? right : 1 - left
  const roomH = handle.includes('n') ? bottom : 1 - top
  const fit = Math.min(1, roomW / nw, roomH / nh)
  ;[nw, nh] = [Math.max(MIN, nw * fit), Math.max(MIN, nh * fit)]
  return [handle.includes('w') ? right - nw : left, handle.includes('n') ? bottom - nh : top, nw, nh]
}

/** The largest rectangle of shape `aspect` (pixels, width ÷ height) inside `r`, centred on it. */
export function withAspect(r: Rect, aspect: number, picture: number): Rect {
  const [x, y, w, h] = r
  const ratio = aspect / picture
  const [nw, nh] = w / h > ratio ? [h * ratio, h] : [w, w / ratio]
  return [x + (w - nw) / 2, y + (h - nh) / 2, nw, nh]
}
