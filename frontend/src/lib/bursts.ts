import type { Card } from '../api'

/** A burst opened in the grid: its cover's id and every shot, in the order they were taken. */
export type OpenBurst = { id: number; members: Card[] }

/** `cards` with an open burst's shots in place of its cover; only the cover keeps the count (to close it). */
export function expandBurst(cards: Card[], open: OpenBurst | null): Card[] {
  const at = open ? cards.findIndex((c) => c.id === open.id) : -1
  if (!open || at < 0) return cards
  const shots = open.members.map((m) => (m.id === open.id ? m : { ...m, burst: 0 }))
  return [...cards.slice(0, at), ...shots, ...cards.slice(at + 1)]
}
