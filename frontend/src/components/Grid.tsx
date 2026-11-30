import justifiedLayout from 'justified-layout'
import { memo, useEffect, useLayoutEffect, useMemo, useRef, useState, type RefObject } from 'react'
import { api, type Card } from '../api'

interface Props {
  cards: Card[]
  scroller: RefObject<HTMLDivElement | null>
  hiddenId: number | null
  onOpen: (index: number, el: HTMLElement) => void
  onEnd?: () => void
}

const OVERSCAN = 900

/** Justified rows; only tiles near the viewport are mounted, so 10k images scroll like 100. */
export function Grid({ cards, scroller, hiddenId, onOpen, onEnd }: Props) {
  const ref = useRef<HTMLDivElement>(null)
  const [width, setWidth] = useState(0)
  const [view, setView] = useState({ top: 0, height: 1000 })

  useLayoutEffect(() => {
    const el = ref.current
    if (!el) return
    const ro = new ResizeObserver(([e]) => setWidth(Math.floor(e.contentRect.width)))
    ro.observe(el)
    return () => ro.disconnect()
  }, [])

  useEffect(() => {
    const sc = scroller.current
    if (!sc) return
    const update = () => setView({ top: sc.scrollTop, height: sc.clientHeight })
    update()
    sc.addEventListener('scroll', update, { passive: true })
    window.addEventListener('resize', update)
    return () => {
      sc.removeEventListener('scroll', update)
      window.removeEventListener('resize', update)
    }
  }, [scroller])

  const layout = useMemo(
    () =>
      width > 0
        ? justifiedLayout(
            cards.map((c) => c.width / c.height),
            {
              containerWidth: width,
              containerPadding: 0,
              boxSpacing: 6,
              targetRowHeight: width < 700 ? 150 : 196,
              targetRowHeightTolerance: 0.3,
            },
          )
        : { containerHeight: 0, boxes: [] },
    [cards, width],
  )

  useEffect(() => {
    if (onEnd && layout.containerHeight > 0 && view.top + view.height > layout.containerHeight - 1600) onEnd()
  }, [onEnd, view, layout.containerHeight])

  const lo = view.top - OVERSCAN
  const hi = view.top + view.height + OVERSCAN
  return (
    <div ref={ref} className="grid" style={{ height: layout.containerHeight }} role="list">
      {layout.boxes.map((b, i) =>
        b.top + b.height < lo || b.top > hi ? null : (
          <Tile key={cards[i].id} card={cards[i]} box={b} hidden={cards[i].id === hiddenId} onOpen={(el) => onOpen(i, el)} />
        ),
      )}
    </div>
  )
}

interface TileProps {
  card: Card
  box: { top: number; left: number; width: number; height: number }
  hidden: boolean
  onOpen: (el: HTMLElement) => void
}

const Tile = memo(function Tile({ card, box, hidden, onOpen }: TileProps) {
  const [loaded, setLoaded] = useState(false)
  return (
    <button
      className={hidden ? 'tile hidden' : 'tile'}
      style={{ top: box.top, left: box.left, width: box.width, height: box.height }}
      onClick={(e) => onOpen(e.currentTarget)}
      aria-label={card.name}
      role="listitem"
      data-id={card.id}
    >
      <img
        src={api.src(card.thumb)}
        alt=""
        draggable={false}
        decoding="async"
        className={loaded ? 'loaded' : undefined}
        onLoad={() => setLoaded(true)}
        onError={(e) => {
          // Thumbnail not written yet (fresh index): fall back to the original file.
          const img = e.currentTarget
          if (!img.dataset.fallback) {
            img.dataset.fallback = '1'
            img.src = api.src(card.path)
          }
        }}
      />
    </button>
  )
})
