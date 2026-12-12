import { describe, expect, it } from 'vitest'
import type { Card } from '../api'
import { tileLabel } from './tileLabel'

const now = new Date(2026, 11, 12)
const base = { id: 1, name: 'IMG_0001.jpg', mtime: 0, taken: new Date(2026, 10, 17, 9).getTime() / 1000 } as unknown as Card

describe('tileLabel', () => {
  it('names the photo and when it was taken', () => {
    expect(tileLabel(base, now)).toBe('IMG_0001.jpg, Tue, Nov 17')
  })
  it('says what is special about it, in the order the tile shows it', () => {
    const c = { ...base, video: true, duration: 7061, favorite: true, rating: 4, flag: 'pick', burst: 5 } as Card
    expect(tileLabel(c, now)).toBe('IMG_0001.jpg, Tue, Nov 17, video 0:07, burst of 5, 4 stars, favorite, pick')
    expect(tileLabel({ ...base, live: '/x.mov', raw: '/x.nef', rating: 1, flag: 'reject' } as Card, now)).toBe('IMG_0001.jpg, Tue, Nov 17, Live Photo, RAW and JPEG, 1 star, rejected')
  })
})
