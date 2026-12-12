import type { Tile } from './layout'

/**
 * The item an arrow key moves to from `index`, by what's on screen: left and right go in reading order, up and
 * down go to the nearest row above or below and the tile in it closest to the same spot. Null for other keys.
 */
export function neighbor(tiles: Tile[], index: number, key: string): number | null {
  if (!tiles.length) return null
  const at = tiles.findIndex((t) => t.index === index)
  if (key === 'Home') return tiles[0].index
  if (key === 'End') return tiles[tiles.length - 1].index
  if (at < 0) return null
  const cur = tiles[at]
  if (key === 'ArrowLeft') return tiles[Math.max(0, at - 1)].index
  if (key === 'ArrowRight') return tiles[Math.min(tiles.length - 1, at + 1)].index
  if (key !== 'ArrowUp' && key !== 'ArrowDown') return null
  const down = key === 'ArrowDown'
  const beyond = tiles.filter((t) => (down ? t.top >= cur.top + cur.height - 1 : t.top + t.height <= cur.top + 1))
  if (!beyond.length) return index
  // The nearest row: the lowest top below, or the highest bottom above.
  const edge = down ? Math.min(...beyond.map((t) => t.top)) : Math.max(...beyond.map((t) => t.top + t.height))
  const row = beyond.filter((t) => Math.abs((down ? t.top : t.top + t.height) - edge) <= 1)
  const x = cur.left + cur.width / 2
  const gap = (t: Tile) => Math.abs(t.left + t.width / 2 - x)
  return row.reduce((a, b) => (gap(b) < gap(a) ? b : a)).index
}
