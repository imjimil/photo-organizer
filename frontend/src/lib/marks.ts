/** Pick or reject, as in Lightroom and Capture One. */
export type Flag = 'none' | 'pick' | 'reject'
export type Mark = { rating: number } | { flag: Flag }

/** The mark a key gives: 1–5 rate (the current rating again clears it), P picks, X rejects, U clears the flag. */
export function markFor(key: string, rating: number): Mark | null {
  const n = Number(key)
  if (Number.isInteger(n) && n >= 1 && n <= 5) return { rating: n === rating ? 0 : n }
  const flag = ({ p: 'pick', x: 'reject', u: 'none' } as const)[key.toLowerCase() as 'p' | 'x' | 'u']
  return flag ? { flag } : null
}

export function starsLabel(n: number): string {
  return n === 0 ? 'Rating cleared' : `Rated ${n} ${n === 1 ? 'star' : 'stars'}`
}
