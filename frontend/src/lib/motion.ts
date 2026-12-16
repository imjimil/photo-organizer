/** A CSS duration in ms: "440ms", or "0.44s" / ".44s" as WebKit gives a custom property back. */
export function toMs(v: string): number | null {
  const m = /^\s*(-?[\d.]+)(ms|s)?\s*$/.exec(v)
  if (!m || Number.isNaN(parseFloat(m[1]))) return null
  return parseFloat(m[1]) * (m[2] === 's' ? 1000 : 1)
}

/**
 * A duration token in ms, read where the platform's motion tokens apply (`body.mac` / `body.win`), so
 * timers that wait for an animation stay in step with it.
 */
export function cssMs(name: string, fallback: number): number {
  return toMs(getComputedStyle(document.body).getPropertyValue(name)) ?? fallback
}
