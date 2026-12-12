import type { Card } from '../api'
import { dateOf, dayLabel } from './dates'
import { durationLabel } from './facts'

/** What a screen reader says for a tile: its name, its day, and what the tile's marks show. */
export function tileLabel(c: Card, now = new Date()): string {
  const stars = c.rating ?? 0
  return [
    c.name,
    dayLabel(dateOf(c), now),
    c.video && `video ${durationLabel(c.duration)}`,
    c.live && 'Live Photo',
    c.raw && 'RAW and JPEG',
    !!c.burst && `burst of ${c.burst}`,
    stars > 0 && `${stars} star${stars === 1 ? '' : 's'}`,
    c.favorite && 'favorite',
    c.flag === 'pick' && 'pick',
    c.flag === 'reject' && 'rejected',
  ]
    .filter(Boolean)
    .join(', ')
}
