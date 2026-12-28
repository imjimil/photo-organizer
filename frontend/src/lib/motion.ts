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

const known = new Map<string, string>()
/** A curve token for `element.animate`, or a plain ease-out where the browser can't read it (`linear()` came with macOS 14). */
export function easing(name: string): string {
  const v = getComputedStyle(document.body).getPropertyValue(name).trim()
  if (!known.has(v)) known.set(v, v && CSS.supports('transition-timing-function', v) ? v : 'cubic-bezier(0.2, 0.8, 0.2, 1)')
  return known.get(v)!
}
