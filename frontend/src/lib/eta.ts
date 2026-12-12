/** A point in an indexing phase: when (ms) and how many were done then. */
export interface Mark {
  t: number
  done: number
}

/** "about 9 min left" from the phase's start and now, or null in the first minute or with no progress. */
export function timeLeft(start: Mark, now: Mark, total: number): string | null {
  const ms = now.t - start.t
  const made = now.done - start.done
  if (ms < 60_000 || made <= 0) return null
  const min = Math.max(1, Math.ceil(((total - now.done) * ms) / made / 60_000))
  return min > 90 ? `about ${Math.round(min / 60)} h left` : `about ${min} min left`
}
