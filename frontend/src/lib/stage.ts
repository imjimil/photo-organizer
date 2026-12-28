import { cssMs, easing } from './motion'

export interface Point {
  x: number
  y: number
}

let pressed: { at: Point; when: number } | null = null
if (typeof window !== 'undefined') window.addEventListener('pointerdown', (e) => (pressed = { at: { x: e.clientX, y: e.clientY }, when: e.timeStamp }), { capture: true, passive: true })
/** Where the pointer went down to start what is happening now; null when it came from the keyboard. */
export const pressedAt = (): Point | null => (pressed && performance.now() - pressed.when < 1500 ? pressed.at : null)

/** Ends a zoom still running, so what is in the scroller can be measured. */
export const stopZoom = (scroller: HTMLElement) => scroller.getAnimations().forEach((a) => a.cancel())

/**
 * Changes what the scroller shows as one zoom: going in, the old view grows past you out of `at` (the point clicked,
 * else the middle) and the new one comes up behind it; going out, the reverse. The old view is a copy, laid over the
 * real one, which is live from the first frame: clicks and scrolls land on it, and a next change can start at any time.
 */
export function stage(scroller: HTMLElement, dir: 'in' | 'out', at: Point | null, update: () => void) {
  const still = matchMedia('(prefers-reduced-motion: reduce)').matches
  stopZoom(scroller)
  const r = scroller.getBoundingClientRect()
  const origin = `${(at?.x ?? r.left + r.width / 2) - r.left}px ${(at?.y ?? r.top + r.height / 2) - r.top}px`

  const ghost = document.createElement('div')
  ghost.className = 'stage-ghost'
  ghost.setAttribute('aria-hidden', 'true')
  ghost.inert = true
  const style = getComputedStyle(scroller)
  for (const child of scroller.children) ghost.append(child.cloneNode(true))
  Object.assign(ghost.style, { left: `${scroller.offsetLeft}px`, top: `${scroller.offsetTop}px`, width: `${r.width}px`, height: `${r.height}px`, padding: style.padding, transformOrigin: origin })
  scroller.after(ghost)
  ghost.scrollTop = scroller.scrollTop

  update()

  const leave = ghost.animate(
    [
      { opacity: 1, transform: 'scale(1)' },
      { opacity: 0, transform: still ? 'scale(1)' : dir === 'in' ? 'scale(1.5)' : 'scale(0.8)' },
    ],
    { duration: still ? 140 : 300, easing: still ? 'linear' : 'cubic-bezier(0.3, 0, 0.3, 1)', fill: 'forwards' },
  )
  const drop = () => ghost.remove()
  leave.finished.then(drop, drop)
  if (still) return
  scroller.style.transformOrigin = origin
  scroller.animate([{ transform: dir === 'in' ? 'scale(0.8)' : 'scale(1.35)' }, { transform: 'scale(1)' }], { duration: cssMs('--t-smooth', 580), easing: easing('--spring-smooth') })
  scroller.animate([{ opacity: 0 }, { opacity: 1 }], { duration: 220, easing: 'ease-out' })
}

/** The month at the top of a scroller showing Years or Months. */
export function chapterAt(scroller: HTMLElement, pad: number): string | null {
  const top = scroller.getBoundingClientRect().top + pad
  for (const el of scroller.querySelectorAll<HTMLElement>('[data-month]')) if (el.getBoundingClientRect().bottom > top + 40) return el.dataset.month!
  return null
}

/** Scrolls to a month, or the year it is in. */
export function showChapter(scroller: HTMLElement, pad: number, month: string) {
  const all = [...scroller.querySelectorAll<HTMLElement>('[data-month]')]
  const el = all.find((e) => e.dataset.month === month) ?? all.find((e) => e.dataset.month!.slice(0, 4) === month.slice(0, 4))
  if (el) scroller.scrollTop += el.getBoundingClientRect().top - scroller.getBoundingClientRect().top - pad - 6
}
