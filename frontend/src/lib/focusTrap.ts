import { useEffect, type RefObject } from 'react'

const FOCUSABLE = 'a[href], button:not([disabled]), input:not([disabled]), select:not([disabled]), textarea:not([disabled]), [tabindex]:not([tabindex="-1"])'

/**
 * Where Tab goes inside a dialog of `count` focusable items, from item `at` (-1 when focus is outside):
 * the index to focus, -1 to hold focus where it is, or null to let the browser move normally.
 */
export function trapStep(count: number, at: number, back: boolean): number | null {
  if (count === 0) return -1
  if (at < 0) return back ? count - 1 : 0
  if (!back && at === count - 1) return 0
  if (back && at === 0) return count - 1
  return null
}

/** Keeps Tab inside `root` while it's open, focuses into it, and gives focus back to where it was on close. */
export function useFocusTrap(root: RefObject<HTMLElement | null>) {
  useEffect(() => {
    const el = root.current
    if (!el) return
    const before = document.activeElement as HTMLElement | null
    const items = () => [...el.querySelectorAll<HTMLElement>(FOCUSABLE)].filter((x) => x.offsetParent !== null || x === document.activeElement)
    // Something inside that asked for focus (autoFocus) keeps it; otherwise the dialog itself (tabIndex -1)
    // takes it, so a screen reader reads its name and the first Tab lands on its first control.
    if (!el.contains(document.activeElement)) el.focus({ preventScroll: true })
    const key = (e: KeyboardEvent) => {
      if (e.key !== 'Tab') return
      const list = items()
      const to = trapStep(list.length, list.indexOf(document.activeElement as HTMLElement), e.shiftKey)
      if (to === null) return
      e.preventDefault()
      if (to >= 0) list[to].focus()
    }
    el.addEventListener('keydown', key)
    return () => {
      el.removeEventListener('keydown', key)
      if (before?.isConnected) before.focus({ preventScroll: true })
    }
  }, [root])
}
