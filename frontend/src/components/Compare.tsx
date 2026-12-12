import { useEffect, useRef, useState } from 'react'
import { api, type Card } from '../api'
import { FIT, linkedZoom, pan, panes, withoutPane, type ZoomState } from '../lib/compare'
import { markFor, type Mark } from '../lib/marks'
import { Marks } from './Grid'
import { Icon } from './Icon'
import '../styles/compare.css'

/** One photo in Compare, as edited, zoomed and panned with the others. */
function Pane({ card, zoom, focused, onFocus, onRemove, onZoom }: { card: Card; zoom: ZoomState; focused: boolean; onFocus: () => void; onRemove: () => void; onZoom: (z: (s: ZoomState) => ZoomState) => void }) {
  const [src, setSrc] = useState<string | null>(null)
  const box = useRef<HTMLDivElement>(null)
  useEffect(() => {
    let live = true
    api.displayImage(card.id).then((p) => live && setSrc(api.src(p)), () => live && setSrc(api.src(card.thumb)))
    return () => {
      live = false
    }
  }, [card.id, card.thumb, card.crop, card.adjust])
  const [ratio, setRatio] = useState(card.fullWidth && card.fullHeight ? card.fullWidth / card.fullHeight : 1.5)

  /** A pointer position in fitted-picture widths and heights from the pane's centre (`box` is the unzoomed fit). */
  const at = (x: number, y: number) => {
    const r = box.current!.getBoundingClientRect()
    return { u: (x - r.left - r.width / 2) / r.width, v: (y - r.top - r.height / 2) / r.height }
  }
  const drag = (e: React.PointerEvent) => {
    if (zoom.scale <= 1) return
    const el = e.currentTarget as HTMLElement
    el.setPointerCapture(e.pointerId)
    let last = { x: e.clientX, y: e.clientY }
    const move = (m: PointerEvent) => {
      const r = box.current!.getBoundingClientRect()
      onZoom((s) => pan(s, (m.clientX - last.x) / r.width, (m.clientY - last.y) / r.height))
      last = { x: m.clientX, y: m.clientY }
    }
    const up = () => {
      el.removeEventListener('pointermove', move)
      el.removeEventListener('pointerup', up)
    }
    el.addEventListener('pointermove', move)
    el.addEventListener('pointerup', up)
  }

  return (
    <div
      className={focused ? 'cmp-pane focused' : 'cmp-pane'}
      tabIndex={0}
      aria-label={card.name}
      onPointerEnter={onFocus}
      onFocus={onFocus}
      onPointerDown={drag}
      onWheel={(e) => {
        const p = at(e.clientX, e.clientY)
        onZoom((s) => linkedZoom(s, p, Math.exp(-e.deltaY / 300)))
      }}
      onDoubleClick={(e) => {
        const p = at(e.clientX, e.clientY)
        onZoom((s) => (s.scale > 1 ? FIT : linkedZoom(s, p, 2)))
      }}
    >
      <div ref={box} className="cmp-fit" style={{ '--ratio': ratio } as React.CSSProperties}>
        <div className="cmp-pic" style={{ transform: `scale(${zoom.scale}) translate(${(0.5 - zoom.cx) * 100}%, ${(0.5 - zoom.cy) * 100}%)` }}>
          {src && <img src={src} alt="" draggable={false} onLoad={(e) => e.currentTarget.naturalWidth && setRatio(e.currentTarget.naturalWidth / e.currentTarget.naturalHeight)} />}
        </div>
      </div>
      <div className="cmp-label">
        <span>{card.name}</span>
        <Marks card={card} />
      </div>
      <button className="cmp-remove" onClick={onRemove} aria-label={`Take ${card.name} out of Compare`} title="Take out of Compare">
        <Icon name="close" />
      </button>
    </div>
  )
}

/**
 * Compare 2 to 4 photos side by side with one zoom: what's under the pointer in one is shown in all. Marks act on
 * the pane under the pointer or with focus. See DESIGN.md, Compare.
 */
export function Compare({ cards, onMark, onClose, onOpen }: { cards: Card[]; onMark: (card: Card, mark: Mark) => void; onClose: () => void; onOpen: (card: Card) => void }) {
  const [ids, setIds] = useState(() => cards.map((c) => c.id))
  const shown = ids.map((id) => cards.find((c) => c.id === id)).filter((c): c is Card => c !== undefined)
  const [zoom, setZoom] = useState<ZoomState>(FIT)
  const [focus, setFocus] = useState(0)
  const grid = panes(shown.length)
  const remove = (id: number) => {
    const next = withoutPane(ids, id)
    if (next.open !== undefined) {
      const c = cards.find((x) => x.id === next.open)
      return c ? onOpen(c) : onClose()
    }
    setIds(next.ids)
    setFocus((f) => Math.min(f, next.ids.length - 1))
  }

  useEffect(() => {
    const key = (e: KeyboardEvent) => {
      const c = shown[focus]
      if (e.key === 'Escape') onClose()
      else if (e.key === '0') setZoom(FIT)
      else if (e.key === 'Tab') setFocus((f) => (f + (e.shiftKey ? shown.length - 1 : 1)) % shown.length)
      else if (c && !e.metaKey && !e.ctrlKey && !e.altKey && markFor(e.key, c.rating ?? 0)) onMark(c, markFor(e.key, c.rating ?? 0)!)
      else return
      e.preventDefault()
      e.stopPropagation()
    }
    window.addEventListener('keydown', key, true)
    return () => window.removeEventListener('keydown', key, true)
  }, [shown, focus, onClose, onMark])

  // Focus follows the focused pane, for the ring and screen readers.
  const root = useRef<HTMLDivElement>(null)
  useEffect(() => {
    root.current?.querySelectorAll<HTMLElement>('.cmp-pane')[focus]?.focus({ preventScroll: true })
  }, [focus])

  return (
    <div className="compare" role="dialog" aria-modal="true" aria-label={`Compare ${shown.length} photos`} ref={root}>
      <header className="compare-bar" data-tauri-drag-region>
        <span>Compare</span>
        <span className="compare-hint">Scroll to zoom all, drag to look around, 1–5 P X to mark</span>
        <button className="tb-btn" onClick={onClose} aria-label="Close Compare" title="Close (Esc)">
          <Icon name="close" />
        </button>
      </header>
      <div className="compare-grid" style={{ gridTemplateColumns: `repeat(${grid.cols}, 1fr)`, gridTemplateRows: `repeat(${grid.rows}, 1fr)` }}>
        {shown.map((c, i) => (
          <Pane key={c.id} card={c} zoom={zoom} focused={i === focus} onFocus={() => setFocus(i)} onRemove={() => remove(c.id)} onZoom={setZoom} />
        ))}
      </div>
    </div>
  )
}
