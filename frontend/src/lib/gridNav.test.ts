import { describe, expect, it } from 'vitest'
import { neighbor } from './gridNav'
import type { Tile } from './layout'

const t = (index: number, top: number, left: number, width = 100, height = 100): Tile => ({ kind: 'tile', index, top, left, width, height, feature: false })

// Two rows of three, then a lone tile under a day header.
//   0 1 2
//   3 4 5
//   ---
//   6
const tiles = [t(0, 0, 0), t(1, 0, 104), t(2, 0, 208), t(3, 104, 0), t(4, 104, 104), t(5, 104, 208), t(6, 250, 0)]

describe('neighbor', () => {
  it('moves left and right in reading order, across rows', () => {
    expect(neighbor(tiles, 1, 'ArrowRight')).toBe(2)
    expect(neighbor(tiles, 2, 'ArrowRight')).toBe(3)
    expect(neighbor(tiles, 3, 'ArrowLeft')).toBe(2)
  })

  it('stays put at either end', () => {
    expect(neighbor(tiles, 0, 'ArrowLeft')).toBe(0)
    expect(neighbor(tiles, 6, 'ArrowRight')).toBe(6)
    expect(neighbor(tiles, 0, 'ArrowUp')).toBe(0)
    expect(neighbor(tiles, 6, 'ArrowDown')).toBe(6)
  })

  it('moves up and down to the tile in the next row under the same spot', () => {
    expect(neighbor(tiles, 1, 'ArrowDown')).toBe(4)
    expect(neighbor(tiles, 5, 'ArrowUp')).toBe(2)
  })

  it('down from a row that has nothing beneath takes the nearest tile in the next row', () => {
    expect(neighbor(tiles, 5, 'ArrowDown')).toBe(6)
    expect(neighbor(tiles, 6, 'ArrowUp')).toBe(3)
  })

  it('a tall feature tile beside two short rows: down skips past its bottom', () => {
    // 0 is two rows tall; 1 and 2 sit beside it; 3 is below everything.
    const f = [t(0, 0, 0, 200, 204), t(1, 0, 204), t(2, 104, 204), t(3, 208, 0)]
    expect(neighbor(f, 0, 'ArrowDown')).toBe(3)
    expect(neighbor(f, 1, 'ArrowDown')).toBe(2)
    expect(neighbor(f, 3, 'ArrowUp')).toBe(0)
  })

  it('Home and End go to the first and last item', () => {
    expect(neighbor(tiles, 4, 'Home')).toBe(0)
    expect(neighbor(tiles, 1, 'End')).toBe(6)
  })

  it('other keys and unknown indices return null', () => {
    expect(neighbor(tiles, 1, 'a')).toBeNull()
    expect(neighbor(tiles, 99, 'ArrowDown')).toBeNull()
    expect(neighbor([], 0, 'Home')).toBeNull()
  })
})
