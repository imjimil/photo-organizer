import { memo, useEffect, useLayoutEffect, useMemo, useRef, useState, type MouseEvent, type RefObject } from 'react'
import { api, type Card } from '../api'
import { layoutSections } from '../lib/layout'
import { Icon } from './Icon'

interface Props {
  cards: Card[]
  grouped: boolean
  rowHeight: number
  animate: boolean
  selection: Set<number>
  hiddenId: number | null
  showWhy: boolean
  scroller: RefObject<HTMLDivElement | null>
  onTile: (index: number, e: MouseEvent<HTMLElement>) => void
  onOpen: (index: number, el: HTMLElement) => void
  onToggle: (id: number) => void
  onToggleDay: (ids: number[]) => void
  onContext: (index: number, e: MouseEvent) => void
  onEnd?: () => void
}

const OVERSCAN = 1000
const WHY = { words: 'Words', meaning: 'Meaning', look: 'Look' } as const

export function Grid(p: Props) {
  const ref = useRef<HTMLDivElement>(null)
  const [width, setWidth] = useState(0)
  const [view, setView] = useState({ top: 0, height: 1000 })

  useLayoutEffect(() => {
    const el = ref.current!
    const ro = new ResizeObserver(([e]) => setWidth(Math.floor(e.contentRect.width)))
    ro.observe(el)
    return () => ro.disconnect()
  }, [])

  useEffect(() => {
    const sc = p.scroller.current
    if (!sc) return
    const update = () => setView({ top: sc.scrollTop, height: sc.clientHeight })
    update()
    sc.addEventListener('scroll', update, { passive: true })
    window.addEventListener('resize', update)
    return () => {
      sc.removeEventListener('scroll', update)
      window.removeEventListener('resize', update)
    }
  }, [p.scroller])

  const layout = useMemo(() => layoutSections(p.cards, width, p.rowHeight, p.grouped), [p.cards, width, p.rowHeight, p.grouped])

  const { onEnd } = p
  useEffect(() => {
    if (onEnd && layout.height > 0 && view.top + view.height > layout.height - 2000) onEnd()
  }, [onEnd, view, layout.height])

  const lo = view.top - OVERSCAN
  const hi = view.top + view.height + OVERSCAN
  const selecting = p.selection.size > 0
  return (
    <div ref={ref} className={['grid', selecting && 'selecting', !p.animate && 'no-anim'].filter(Boolean).join(' ')} style={{ height: layout.height }}>
      {layout.items.map((it) => {
        if (it.kind === 'header') {
          if (it.top + 46 < lo || it.top > hi) return null
          const all = it.ids.every((id) => p.selection.has(id))
          return (
            <div key={`h${it.key}`} className="day" style={{ top: it.top, height: 46 }}>
              <span>{it.label}</span>
              <button className={all ? 'check on' : 'check'} onClick={() => p.onToggleDay(it.ids)} aria-label={`Select ${it.label}`} aria-pressed={all}>
                <Icon name="check" />
              </button>
            </div>
          )
        }
        if (it.top + it.height < lo || it.top > hi) return null
        const c = p.cards[it.index]
        return (
          <Tile
            key={c.id}
            card={c}
            box={it}
            index={it.index}
            selected={p.selection.has(c.id)}
            hidden={c.id === p.hiddenId}
            showWhy={p.showWhy}
            onTile={p.onTile}
            onOpen={p.onOpen}
            onToggle={p.onToggle}
            onContext={p.onContext}
          />
        )
      })}
    </div>
  )
}

interface TileProps {
  card: Card
  box: { top: number; left: number; width: number; height: number }
  index: number
  selected: boolean
  hidden: boolean
  showWhy: boolean
  onTile: Props['onTile']
  onOpen: Props['onOpen']
  onToggle: Props['onToggle']
  onContext: Props['onContext']
}

const Tile = memo(function Tile({ card, box, index, selected, hidden, showWhy, onTile, onOpen, onToggle, onContext }: TileProps) {
  const [loaded, setLoaded] = useState(false)
  return (
    <div
      className={['tile', selected && 'selected', hidden && 'hidden'].filter(Boolean).join(' ')}
      style={{ top: box.top, left: box.left, width: box.width, height: box.height }}
      tabIndex={0}
      role="button"
      aria-label={card.name}
      aria-pressed={selected}
      data-id={card.id}
      data-index={index}
      onClick={(e) => onTile(index, e)}
      onDoubleClick={(e) => onOpen(index, e.currentTarget)}
      onContextMenu={(e) => {
        e.preventDefault()
        onContext(index, e)
      }}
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
      <button
        className={selected ? 'check on' : 'check'}
        tabIndex={-1}
        aria-label={selected ? 'Deselect' : 'Select'}
        onClick={(e) => {
          e.stopPropagation()
          onToggle(card.id)
        }}
        onDoubleClick={(e) => e.stopPropagation()}
      >
        <Icon name="check" />
      </button>
      {card.favorite && <Icon name="heart" filled className="fav" />}
      {showWhy && card.matched.length > 0 && (
        <div className="why">
          {card.matched.map((m) => (
            <span key={m}>{WHY[m]}</span>
          ))}
        </div>
      )}
    </div>
  )
})
