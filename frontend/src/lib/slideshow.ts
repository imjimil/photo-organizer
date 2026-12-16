/** Seconds a slide stays, and where the choice is remembered (the slideshow's controls and Settings). */
export const SLIDE_SECONDS = [3, 4, 6] as const
export const SLIDE_KEY = 'opal.slideshow.speed'
/** The remembered pace, 4 s to start. */
export function slidePace(): number {
  const v = Number(localStorage.getItem(SLIDE_KEY))
  return (SLIDE_SECONDS as readonly number[]).includes(v) ? v : 4
}

/** The next position in a slideshow of `n` (`step` 1 forward, -1 back), wrapping at either end. */
export function nextIndex(i: number, n: number, step: 1 | -1): number {
  return n ? (i + step + n) % n : 0
}

/** A shuffled order of `0..n`, the same for the same seed (Fisher–Yates over mulberry32). */
export function shuffle(n: number, seed: number): number[] {
  let t = seed >>> 0
  const rand = () => {
    t = (t + 0x6d2b79f5) >>> 0
    let r = Math.imul(t ^ (t >>> 15), 1 | t)
    r = (r + Math.imul(r ^ (r >>> 7), 61 | r)) ^ r
    return ((r ^ (r >>> 14)) >>> 0) / 4294967296
  }
  const order = [...Array(n).keys()]
  for (let i = n - 1; i > 0; i--) {
    const j = Math.floor(rand() * (i + 1))
    ;[order[i], order[j]] = [order[j], order[i]]
  }
  return order
}

/** How long a slide stays: a video plays through; a photo stays `seconds`. */
export function slideMs(card: { video?: boolean; duration?: number | null }, seconds: number): number {
  return card.video && card.duration ? card.duration : seconds * 1000
}
