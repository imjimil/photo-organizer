import { useMemo, useRef, useState } from 'react'
import { api, type Card, type Sort, type View } from '../api'
import { appended, before, opened, prepended, type PhotoWindow } from './photoWindow'
import type { Month } from './timeline'

export const PAGE = 400

/** The photos of the view on screen: a window that opens at the top or at a date, and grows as the user scrolls. */
export function usePhotos() {
  const [win, setWin] = useState<PhotoWindow<Card>>(() => ({ cards: [], start: 0, more: true, breaks: new Set() }))
  const now = useRef(win)
  /** Goes up with every open: a page that comes back for an earlier one is dropped. */
  const turn = useRef(0)
  const busy = useRef<'open' | 'grow' | null>(null)

  const actions = useMemo(() => {
    const show = (next: PhotoWindow<Card>) => setWin((now.current = next))
    const read = async (what: 'open' | 'grow', page: () => Promise<Card[]>, take: (page: Card[]) => void) => {
      const mine = what === 'open' ? ++turn.current : turn.current
      busy.current = what
      try {
        const cards = await page()
        if (mine !== turn.current) return false
        take(cards)
        return true
      } finally {
        if (mine === turn.current) busy.current = null
      }
    }
    const open = (view: View, sort: Sort, start = 0, limit = PAGE, breaks?: Set<number>) =>
      read('open', () => api.page(view, start, limit, sort), (page) => show(opened(page, start, limit, breaks)))
    return {
      open,
      /** Reads again what is loaded, in place. Leaves an open that is still on its way alone. */
      refresh: async (view: View, sort: Sort) => {
        if (busy.current === 'open') return
        const { start, cards, breaks } = now.current
        await open(view, sort, start, Math.max(PAGE, cards.length), breaks)
        if (start > 0 && !now.current.cards.length) await open(view, sort)
      },
      below: async (view: View, sort: Sort) => {
        if (busy.current || !now.current.more) return
        const { start, cards } = now.current
        await read('grow', () => api.page(view, start + cards.length, PAGE, sort), (page) => show(appended(now.current, page, PAGE)))
      },
      /** `onAdded` hears how many cards came in above, in the same update: positions in the list move by that many. */
      above: async (view: View, sort: Sort, months: Month[], onAdded: (n: number) => void) => {
        if (busy.current || now.current.start === 0) return
        const [offset, limit] = before(months, now.current.start, PAGE)
        await read('grow', () => api.page(view, offset, limit, sort), (page) => {
          const next = prepended(now.current, page, offset)
          onAdded(next.cards.length - now.current.cards.length)
          show(next)
        })
      },
      edit: (change: (cards: Card[]) => Card[]) => show({ ...now.current, cards: change(now.current.cards) }),
      /** Leaves the photos, for a view that has none of its own. */
      clear: () => {
        turn.current++
        busy.current = null
        show({ cards: [], start: 0, more: false, breaks: new Set() })
      },
    }
  }, [])
  return { ...win, ...actions }
}
