/**
 * A duration token in ms, read where the platform's motion tokens apply (`body.mac` / `body.win`), so
 * timers that wait for an animation stay in step with it.
 */
export function cssMs(name: string, fallback: number): number {
  return parseFloat(getComputedStyle(document.body).getPropertyValue(name)) || fallback
}
