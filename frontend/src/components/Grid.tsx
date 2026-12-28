import { tileLabel } from '../lib/tileLabel'
import { memo, useEffect, useLayoutEffect, useMemo, useRef, useState, type FocusEvent, type KeyboardEvent as KeyEvent, type MouseEvent, type RefObject } from 'react'
import { api, showsOriginal, type Card } from '../api'
import { durationLabel } from '../lib/facts'
import { dateOf } from '../lib/dates'
import { neighbor } from '../lib/gridNav'
import { DAY_LABEL, HEADER, layoutSections, tilesIn, type Layout, type Tile as TileItem } from '../lib/layout'
import { cssMs, easing } from '../lib/motion'
import { pop } from '../lib/pop'
import { anchorDelta, boxesOf, flipFrom, tallestOf, visibleRange, type Box } from '../lib/visible'
import { Icon } from './Icon'

interface Props {
  cards: Card[]
  /** By day: quiet days flow together, busy ones get a header. */
  group: 'none' | 'day'
  /** Cards that start a loaded page (see layoutSections). */
  breaks?: Set<number>
  layout: Layout
  rowHeight: number
  /** Feature blocks: an occasional large tile (favorites first). */
  features: boolean
  /** The size slider is being dragged: tiles keep up with it instead of gliding after it. */
  following?: boolean
  /** While the sidebar slides: how much wider the grid will be. It takes that width at once, so tiles glide there with it. */
  slide?: { by: number } | null
  /** The library goes on above the first card (it was opened at a date). */
  moreAbove?: boolean
  selection: Set<number>
  hiddenId: number | null
  showWhy: boolean
  /** The burst opened in place (its cover's id), and opening or closing one. */
  openBurst?: number | null
  onBurst?: (card: Card) => void
  scroller: RefObject<HTMLDivElement | null>
  onTile: (index: number, e: MouseEvent<HTMLElement>) => void
  onOpen: (index: number, el: HTMLElement) => void
  onToggle: (id: number) => void
  onToggleDay: (ids: number[]) => void
  onFavorite: (card: Card) => void
  /** Drag selection: the full new selection. */
  onSelect: (ids: Set<number>) => void
  onContext: (index: number, e: MouseEvent) => void
  /** Scrolls so this item (or its section header, when it starts one) is at the top, or `down` from it; `seq` repeats a jump. */
  scrollTo?: { index: number; seq: number; down?: number }
  /** First and last item indices on screen (null when none), for "dates in view". */
  onInView?: (range: [number, number] | null) => void
  onEnd?: () => void
  /** Near the top, with more above. */
  onStart?: () => void
}

const OVERSCAN = 1000
const WHY = { words: 'Words', meaning: 'Meaning', look: 'Look', mood: 'Mood' } as const
/** Pointer travel before a press becomes a drag selection, so clicks stay clicks. */
const DRAG_START = 6
/** Distance from the scroller's top/bottom edge where a drag scrolls, and its top speed (px per frame). */
const EDGE = 56
const EDGE_SPEED = 22
/** Tiles this close to the screen glide to their new place; ones from further away fade in. */
const EDGE_IN = 400

type Rect = { x: number; y: number; w: number; h: number }

export function Grid(p: Props) {
  const ref = useRef<HTMLDivElement>(null)
  const [width, setWidth] = useState(0)
  const [view, setView] = useState({ top: 0, height: 1000 })
  const [band, setBand] = useState<Rect | null>(null)
  // The tiles' handlers never change, so scrolling and selecting redraw only the tiles they touch.
  const props = useRef(p)
  const onInViewRef = useRef(p.onInView)
  useLayoutEffect(() => {
    props.current = p
    onInViewRef.current = p.onInView
  })
  const [on] = useState(() => ({
    onTile: (i: number, e: MouseEvent<HTMLElement>) => props.current.onTile(i, e),
    onOpen: (i: number, el: HTMLElement) => props.current.onOpen(i, el),
    onToggle: (id: number) => props.current.onToggle(id),
    onFavorite: (c: Card) => props.current.onFavorite(c),
    onContext: (i: number, e: MouseEvent) => props.current.onContext(i, e),
    onBurst: (c: Card) => props.current.onBurst?.(c),
  }))

  const latestWidth = useRef(0)
  const sliding = useRef(false)
  useLayoutEffect(() => {
    const el = ref.current!
    setWidth((latestWidth.current = Math.floor(el.clientWidth))) // before the first paint, so it is never empty
    const ro = new ResizeObserver(([e]) => {
      latestWidth.current = Math.floor(e.contentRect.width)
      if (!sliding.current) setWidth(latestWidth.current)
    })
    ro.observe(el)
    return () => ro.disconnect()
  }, [])
  useLayoutEffect(() => {
    const slide = p.slide
    sliding.current = !!slide
    // eslint-disable-next-line react-hooks/set-state-in-effect -- the width is measured, not derived
    if (slide) setWidth((w) => w + slide.by)
    else if (latestWidth.current) setWidth(latestWidth.current)
  }, [p.slide])

  /** Where the scroller is now; `view` follows in steps, so most scrolling draws nothing. */
  const top = useRef(0)
  useEffect(() => {
    const sc = p.scroller.current
    if (!sc) return
    const update = () => {
      top.current = sc.scrollTop
      setView((v) => (Math.abs(v.top - sc.scrollTop) < OVERSCAN / 4 && v.height === sc.clientHeight ? v : { top: sc.scrollTop, height: sc.clientHeight }))
    }
    update()
    sc.addEventListener('scroll', update, { passive: true })
    window.addEventListener('resize', update)
    return () => {
      sc.removeEventListener('scroll', update)
      window.removeEventListener('resize', update)
    }
  }, [p.scroller])

  const layout = useMemo(
    () => layoutSections(p.cards, width, p.rowHeight, p.group, { features: p.features, layout: p.layout, breaks: p.breaks }),
    [p.cards, width, p.rowHeight, p.group, p.features, p.layout, p.breaks],
  )

  const tallest = useMemo(() => tallestOf(layout.items), [layout])
  const boxes = useMemo(() => boxesOf(layout.items, p.cards), [layout, p.cards])

  // ---------- moving ----------
  // When the layout changes, the first photo in view stays where it is. An animated change also starts every tile
  // from where it was and glides it over: transforms only, so the browser never lays the page out mid-move.
  const { scroller } = p
  const { following = false, slide, rowHeight, layout: kind, openBurst, moreAbove = false } = p
  const before = useRef<{ boxes: Map<number, Box>; moreAbove: boolean; look: unknown[] } | null>(null)
  const move = useRef<{ from: Map<number, Box>; oldTop: number; newTop: number } | null>(null)
  useLayoutEffect(() => {
    const sc = scroller.current
    const was = before.current
    before.current = { boxes, moreAbove, look: [rowHeight, kind, openBurst, slide] }
    if (!sc || !was || was.boxes === boxes) return
    const oldTop = top.current
    if (oldTop > 4 || was.moreAbove) {
      const delta = anchorDelta(was.boxes, boxes, oldTop)
      if (delta) sc.scrollTo({ top: oldTop + delta })
    }
    top.current = sc.scrollTop
    // Glide when the size, layout, sidebar or a burst changed, or photos left. A new list or a loaded page just appears.
    const changed = [rowHeight, kind, openBurst, slide].some((x, i) => x !== was.look[i])
    const left = boxes.size < was.boxes.size && [...boxes.keys()].every((id) => was.boxes.has(id))
    move.current = !following && (changed || left) ? { from: was.boxes, oldTop, newTop: top.current } : null
    if (top.current !== oldTop) setView({ top: top.current, height: sc.clientHeight })
  }, [boxes, scroller, following, slide, rowHeight, kind, openBurst, moreAbove])
  useLayoutEffect(() => {
    const m = move.current
    if (!m || !ref.current) return
    if (Math.abs(view.top - m.newTop) > OVERSCAN / 4) return // the tiles for the new place are drawn next
    move.current = null
    if (matchMedia('(prefers-reduced-motion: reduce)').matches) return
    const time = { duration: cssMs('--t-smooth', 580), easing: easing('--spring-smooth') }
    for (const el of ref.current.querySelectorAll<HTMLElement>('.tile')) {
      const id = Number(el.dataset.id)
      const [old, now] = [m.from.get(id), boxes.get(id)]
      if (!now) continue
      const near = old && old.top + old.height > m.oldTop - EDGE_IN && old.top < m.oldTop + view.height + EDGE_IN
      if (!near) el.animate([{ opacity: 0 }, { opacity: 1 }], { duration: 200, easing: 'ease-out' })
      // Added to a move still running, so changing your mind halfway bends the path instead of jumping.
      else if (old.left !== now.left || old.width !== now.width || old.top - now.top + m.newTop - m.oldTop) el.animate([{ transform: flipFrom(old, now, m.newTop - m.oldTop) }, { transform: 'translate(0px, 0px) scale(1, 1)' }], { ...time, composite: 'add' })
    }
    for (const el of ref.current.querySelectorAll('.day')) el.animate([{ opacity: 0 }, { opacity: 1 }], { duration: 260, easing: 'ease-out' })
  })

  const { scrollTo } = p
  const went = useRef(0)
  useLayoutEffect(() => {
    const sc = scroller.current
    if (!scrollTo || !sc || went.current === scrollTo.seq) return
    let to: number | null = null
    let header: number | null = null
    for (const it of layout.items) {
      if (it.kind === 'header') header = it.quiet ? it.top - 4 : it.top
      else if (it.index === scrollTo.index) {
        to = scrollTo.down !== undefined ? it.top - scrollTo.down : header !== null && it.top - header <= HEADER + 1 ? header : it.top - 8
        break
      } else if (header !== null && it.top - header > HEADER) header = null
    }
    if (to === null) return
    went.current = scrollTo.seq // once: a page that loads later must not pull the view back
    sc.scrollTo({ top: to })
    top.current = sc.scrollTop
    setView({ top: top.current, height: sc.clientHeight })
  }, [scrollTo, layout.items, scroller])

  const { onEnd, onStart } = p
  useEffect(() => {
    if (onEnd && layout.height > 0 && view.top + view.height > layout.height - 2000) onEnd()
  }, [onEnd, view, layout.height])
  useEffect(() => {
    if (onStart && layout.height > 0 && view.top < 2000) onStart()
  }, [onStart, view.top, layout.height])

  // The dates in view, at most ten times a second.
  const lastRange = useRef('')
  useEffect(() => {
    const sc = scroller.current
    if (!sc) return
    let timer = 0
    const report = () => {
      timer = 0
      if (!onInViewRef.current) return
      // The grid starts below the floating toolbar (the scroller's top padding), and the toolbar covers that
      // same band of the viewport: in grid coordinates the visible part is [scrollTop, scrollTop + height - pad].
      const lo = sc.scrollTop
      const hi = lo + sc.clientHeight - (ref.current?.offsetTop ?? 0)
      let first = Infinity
      let last = -1
      const [a, b] = visibleRange(layout.items, lo, hi, tallest)
      for (let i = a; i < b; i++) {
        const it = layout.items[i]
        if (it.kind !== 'tile' || it.top + it.height < lo) continue
        first = Math.min(first, it.index)
        last = Math.max(last, it.index)
      }
      const key = `${first},${last}`
      if (key === lastRange.current) return
      lastRange.current = key
      onInViewRef.current(last < 0 ? null : [first, last])
    }
    const soon = () => (timer ||= window.setTimeout(report, 100))
    report()
    sc.addEventListener('scroll', soon, { passive: true })
    window.addEventListener('resize', soon)
    return () => {
      window.clearTimeout(timer)
      sc.removeEventListener('scroll', soon)
      window.removeEventListener('resize', soon)
    }
  }, [layout, tallest, scroller])

  // ---------- drag selection ----------
  // Latest values for the native listeners below, which are attached once per scroller.
  const live = useRef({ layout, cards: p.cards, selection: p.selection, onSelect: p.onSelect })
  useEffect(() => {
    live.current = { layout, cards: p.cards, selection: p.selection, onSelect: p.onSelect }
  })

  useEffect(() => {
    const sc = p.scroller.current
    const grid = ref.current
    if (!sc || !grid) return
    let drag: {
      id: number
      x0: number
      y0: number
      cx: number
      cy: number
      active: boolean
      base: Set<number>
      additive: boolean
      raf: number
    } | null = null
    let swallowClick = false

    const point = (cx: number, cy: number) => {
      const r = grid.getBoundingClientRect()
      return { x: cx - r.left, y: cy - r.top }
    }

    const apply = () => {
      if (!drag?.active) return
      const { x, y } = point(drag.cx, drag.cy)
      const rect = { x: Math.min(x, drag.x0), y: Math.min(y, drag.y0), w: Math.abs(x - drag.x0), h: Math.abs(y - drag.y0) }
      setBand(rect)
      const { layout, cards, onSelect } = live.current
      const next = drag.additive ? new Set(drag.base) : new Set<number>()
      for (const i of tilesIn(layout.items, rect)) next.add(cards[i].id)
      onSelect(next)
    }

    // Scrolls while the pointer rests near the top or bottom edge, extending the band.
    const tick = () => {
      if (!drag?.active) return
      const r = sc.getBoundingClientRect()
      const up = r.top + EDGE - drag.cy
      const down = drag.cy - (r.bottom - EDGE)
      const v = up > 0 ? -Math.min(1, up / EDGE) * EDGE_SPEED : down > 0 ? Math.min(1, down / EDGE) * EDGE_SPEED : 0
      if (v) {
        sc.scrollTop += v
        apply()
      }
      drag.raf = requestAnimationFrame(tick)
    }

    const down = (e: PointerEvent) => {
      if (e.button !== 0 || e.pointerType === 'touch') return
      const t = e.target as HTMLElement
      if (t.closest('button, input, a')) return
      // The scrollbar gutter: let the native scrollbar have it.
      if (e.clientX >= sc.getBoundingClientRect().left + sc.clientWidth) return
      const { x, y } = point(e.clientX, e.clientY)
      const sel = live.current.selection
      drag = { id: e.pointerId, x0: x, y0: y, cx: e.clientX, cy: e.clientY, active: false, base: sel, additive: e.shiftKey || e.metaKey || e.ctrlKey || sel.size > 0, raf: 0 }
    }

    const move = (e: PointerEvent) => {
      if (!drag || e.pointerId !== drag.id) return
      drag.cx = e.clientX
      drag.cy = e.clientY
      if (!drag.active) {
        const { x, y } = point(e.clientX, e.clientY)
        if (Math.hypot(x - drag.x0, y - drag.y0) < DRAG_START) return
        drag.active = true
        sc.setPointerCapture(e.pointerId)
        sc.classList.add('banding')
        drag.raf = requestAnimationFrame(tick)
      }
      apply()
    }

    const end = (e: PointerEvent, cancelled = false) => {
      if (!drag || e.pointerId !== drag.id) return
      if (drag.active) {
        cancelAnimationFrame(drag.raf)
        if (cancelled) live.current.onSelect(drag.base)
        swallowClick = true // the click that ends a drag must not open or toggle a tile
        setTimeout(() => (swallowClick = false), 0)
        sc.classList.remove('banding')
        setBand(null)
      }
      drag = null
    }
    const up = (e: PointerEvent) => end(e)
    const cancel = (e: PointerEvent) => end(e, true)

    const click = (e: globalThis.MouseEvent) => {
      if (swallowClick) {
        e.stopPropagation()
        e.preventDefault()
        swallowClick = false
        return
      }
      // A plain click on empty space clears the selection (Finder, Explorer, Photos).
      const t = e.target as HTMLElement
      if (!t.closest('.tile, .day, button') && !e.shiftKey && !e.metaKey && !e.ctrlKey && live.current.selection.size) live.current.onSelect(new Set())
    }
    const key = (e: KeyboardEvent) => {
      if (e.key === 'Escape' && drag?.active) {
        e.stopPropagation()
        cancel(new PointerEvent('pointercancel', { pointerId: drag.id }))
      }
    }

    sc.addEventListener('pointerdown', down)
    sc.addEventListener('pointermove', move)
    sc.addEventListener('pointerup', up)
    sc.addEventListener('pointercancel', cancel)
    sc.addEventListener('click', click, true)
    window.addEventListener('keydown', key, true)
    return () => {
      if (drag) cancelAnimationFrame(drag.raf)
      sc.removeEventListener('pointerdown', down)
      sc.removeEventListener('pointermove', move)
      sc.removeEventListener('pointerup', up)
      sc.removeEventListener('pointercancel', cancel)
      sc.removeEventListener('click', click, true)
      window.removeEventListener('keydown', key, true)
    }
  }, [p.scroller])

  // ---------- keyboard ----------
  // One tab stop for the whole grid (the tile last focused); arrow keys move between tiles by what's on screen.
  const tiles = useMemo(() => layout.items.filter((it): it is TileItem => it.kind === 'tile').sort((a, b) => a.index - b.index), [layout.items])
  const [focused, setFocused] = useState(0)
  const onFocus = (e: FocusEvent<HTMLDivElement>) => {
    const i = Number(e.target.dataset.index)
    if (Number.isFinite(i)) setFocused(i)
  }
  const onKeyDown = (e: KeyEvent<HTMLDivElement>) => {
    const from = Number((e.target as HTMLElement).dataset.index)
    if (!Number.isFinite(from) || e.metaKey || e.ctrlKey || e.altKey) return
    const to = neighbor(tiles, from, e.key)
    if (to === null) return
    e.preventDefault()
    if (e.shiftKey && to !== from) p.onSelect(new Set([...p.selection, p.cards[from].id, p.cards[to].id]))
    const sc = p.scroller.current
    const box = tiles.find((t) => t.index === to)
    if (sc && box) {
      // Keep it clear of the floating toolbar, which covers the band above the grid's own top.
      const pad = ref.current?.offsetTop ?? 0
      if (box.top < sc.scrollTop) sc.scrollTo({ top: box.top - 8 })
      else if (box.top + box.height > sc.scrollTop + sc.clientHeight - pad) sc.scrollTo({ top: box.top + box.height - sc.clientHeight + pad + 8 })
    }
    setFocused(to)
    pendingFocus.current = to
    focusPending()
  }
  // Home and End can land far outside what's drawn: the focus waits for the render after the scroll.
  const pendingFocus = useRef<number | null>(null)
  const focusPending = () => {
    const el = pendingFocus.current === null ? null : ref.current?.querySelector<HTMLElement>(`[data-index="${pendingFocus.current}"]`)
    if (!el) return
    pendingFocus.current = null
    el.focus({ preventScroll: true })
  }
  useEffect(focusPending)

  const lo = view.top - OVERSCAN
  const hi = view.top + view.height + OVERSCAN
  const selecting = p.selection.size > 0
  const drawn = (it: { top: number; height: number }) => it.top + it.height >= lo && it.top <= hi
  const [from, to] = visibleRange(layout.items, lo, hi, tallest)
  const stop = tiles[focused] && drawn(tiles[focused]) ? focused : (layout.items.slice(from, to).find((t): t is TileItem => t.kind === 'tile' && drawn(t))?.index ?? -1)
  return (
    <div ref={ref} className={selecting ? 'grid selecting' : 'grid'} style={{ height: layout.height }} onFocus={onFocus} onKeyDown={onKeyDown}>
      {layout.items.slice(from, to).map((it) => {
        if (it.kind === 'header') {
          if (it.top + HEADER < lo || it.top > hi) return null
          const all = it.ids.every((id) => p.selection.has(id))
          return (
            <div key={`h${it.key}`} className={it.quiet ? 'day quiet' : 'day'} style={it.quiet ? { top: it.top, left: it.left, width: it.width, height: DAY_LABEL } : { top: it.top, height: HEADER }}>
              <span>{it.label}</span>
              <button className={all ? 'check on' : 'check'} onClick={() => p.onToggleDay(it.ids)} aria-label={`Select ${it.label}`} aria-pressed={all}>
                <Icon name="check" />
              </button>
            </div>
          )
        }
        if (it.top + it.height < lo || it.top > hi) return null
        const c = p.cards[it.index]
        if (p.layout === 'list')
          return (
            <ListRow
              key={c.id}
              card={c}
              box={it}
              index={it.index}
              selected={p.selection.has(c.id)}
              tabbable={it.index === stop}
              {...on}
            />
          )
        return (
          <Tile
            key={c.id}
            card={c}
            box={it}
            index={it.index}
            feature={it.feature}
            selected={p.selection.has(c.id)}
            tabbable={it.index === stop}
            hidden={c.id === p.hiddenId}
            showWhy={p.showWhy}
            burstOpen={c.id === p.openBurst}
            {...on}
          />
        )
      })}
      {band && <div className="band" style={{ left: band.x, top: band.y, width: band.w, height: band.h }} />}
    </div>
  )
}

/** The thumbnail, or a labelled placeholder for a file Opal could not decode. */
function Thumb({ card, small, loaded, onLoad }: { card: Card; small: boolean; loaded: boolean; onLoad: () => void }) {
  if (card.unreadable)
    return (
      <div className="unreadable" title="Opal can't open this file. The reason is in Settings, under Need attention.">
        <Icon name="warning" />
        {!small && <span>{card.name.split('.').pop()?.toUpperCase()}</span>}
      </div>
    )
  return (
    <img
      src={api.src(card.thumb)}
      alt=""
      draggable={false}
      decoding="async"
      className={loaded ? 'loaded' : undefined}
      onLoad={onLoad}
      onError={(e) => {
        // Thumbnail not written yet (fresh index): fall back to the original file, when it is an image the
        // web view can show (not RAW, not a video).
        const img = e.currentTarget
        if (!img.dataset.fallback && showsOriginal(card)) {
          img.dataset.fallback = '1'
          img.src = api.src(card.path)
        }
      }}
    />
  )
}

type RowProps = Pick<TileProps, 'card' | 'box' | 'index' | 'selected' | 'tabbable' | 'onTile' | 'onOpen' | 'onToggle' | 'onFavorite' | 'onContext'> & { onBurst?: Props['onBurst'] }

/** Details list: thumbnail, name, date, kind and size, folder. */
const ListRow = memo(function ListRow({ card, box, index, selected, tabbable, onTile, onOpen, onToggle, onFavorite, onContext }: RowProps) {
  const [loaded, setLoaded] = useState(false)
  const ext = card.name.includes('.') ? card.name.split('.').pop()!.toUpperCase() : ''
  const kind = card.video ? `Video · ${durationLabel(card.duration)}` : card.unreadable ? `${ext} · can't open` : `${ext} · ${card.fullWidth} × ${card.fullHeight}`
  return (
    <div
      className={['tile', 'row', selected && 'selected'].filter(Boolean).join(' ')}
      style={{ top: box.top, left: box.left, width: box.width, height: box.height }}
      tabIndex={tabbable ? 0 : -1}
      role="button"
      aria-label={tileLabel(card)}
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
      <div className="row-thumb">
        <Thumb card={card} small loaded={loaded} onLoad={() => setLoaded(true)} />
        {card.video && <Icon name="play" filled className="row-play" />}
      </div>
      <span className="row-name">
        {card.name}
        <Marks card={card} />
      </span>
      <span className="row-date">{dateOf(card).toLocaleString(undefined, { dateStyle: 'medium', timeStyle: 'short' })}</span>
      <span className="row-kind">{kind}</span>
      <span className="row-folder">{card.folder}</span>
      <button
        className={card.favorite ? 'fav on' : 'fav'}
        tabIndex={-1}
        aria-label={card.favorite ? 'Remove from Favorites' : 'Add to Favorites'}
        title={card.favorite ? 'Remove from Favorites' : 'Add to Favorites'}
        onClick={(e) => {
          e.stopPropagation()
          onFavorite(card)
        }}
        onDoubleClick={(e) => e.stopPropagation()}
      >
        <Icon name="heart" filled={card.favorite} />
      </button>
    </div>
  )
})

/** Stars and the pick/reject flag, when set. */
export function Marks({ card }: { card: Card }) {
  const stars = card.rating ?? 0
  if (!stars && (card.flag ?? 'none') === 'none') return null
  const flag = card.flag === 'pick' ? 'Pick' : card.flag === 'reject' ? 'Rejected' : null
  return (
    <span className="marks" aria-label={[stars && `${stars} of 5 stars`, flag].filter(Boolean).join(', ')}>
      {card.flag === 'pick' && <Icon name="flag" filled />}
      {card.flag === 'reject' && <Icon name="reject" />}
      {stars > 0 && <span className="stars">{'★'.repeat(stars)}</span>}
    </span>
  )
}

interface TileProps {
  card: Card
  box: { top: number; left: number; width: number; height: number }
  index: number
  feature: boolean
  selected: boolean
  /** The grid's one tab stop. */
  tabbable: boolean
  hidden: boolean
  showWhy: boolean
  burstOpen: boolean
  onBurst?: Props['onBurst']
  onTile: Props['onTile']
  onOpen: Props['onOpen']
  onToggle: Props['onToggle']
  onFavorite: Props['onFavorite']
  onContext: Props['onContext']
}

const Tile = memo(function Tile({ card, box, index, feature, selected, tabbable, hidden, showWhy, burstOpen, onBurst, onTile, onOpen, onToggle, onFavorite, onContext }: TileProps) {
  const [loaded, setLoaded] = useState(false)
  // Large tiles ask for the original once the thumbnail is up: a 2× tile from a small thumbnail looks soft.
  const [sharp, setSharp] = useState(false)
  const small = box.width < 120 || box.height < 90
  return (
    <div
      className={['tile', selected && 'selected', hidden && 'hidden', feature && 'feature', small && 'small', card.flag === 'reject' && 'rejected', card.burst && !burstOpen && 'stacked'].filter(Boolean).join(' ')}
      style={{ top: box.top, left: box.left, width: box.width, height: box.height }}
      tabIndex={tabbable ? 0 : -1}
      role="button"
      aria-label={tileLabel(card)}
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
      <Thumb card={card} small={small} loaded={loaded} onLoad={() => setLoaded(true)} />
      {feature && loaded && showsOriginal(card) && <img className={sharp ? 'sharp loaded' : 'sharp'} src={api.src(card.path)} alt="" draggable={false} decoding="async" onLoad={() => setSharp(true)} />}
      <button
        className={selected ? 'check on' : 'check'}
        tabIndex={-1}
        aria-label={selected ? 'Deselect' : 'Select'}
        onClick={(e) => {
          e.stopPropagation()
          pop(e.currentTarget)
          onToggle(card.id)
        }}
        onDoubleClick={(e) => e.stopPropagation()}
      >
        <Icon name="check" />
      </button>
      {!small && (
        <button
          className={card.favorite ? 'fav on' : 'fav'}
          tabIndex={-1}
          aria-label={card.favorite ? 'Remove from Favorites' : 'Add to Favorites'}
          title={card.favorite ? 'Remove from Favorites' : 'Add to Favorites'}
          onClick={(e) => {
            e.stopPropagation()
            if (!card.favorite) pop(e.currentTarget)
            onFavorite(card)
          }}
          onDoubleClick={(e) => e.stopPropagation()}
        >
          <Icon name="heart" filled={card.favorite} />
        </button>
      )}
      {small && card.favorite && <Icon name="heart" filled className="fav-mark" />}
      {!small && <Marks card={card} />}
      {!!card.burst && onBurst && (
        <button
          className={burstOpen ? 'burst-count open' : 'burst-count'}
          tabIndex={-1}
          aria-label={burstOpen ? 'Stack the burst again' : `Show all ${card.burst} shots of this burst`}
          title={burstOpen ? 'Stack Again' : `Burst: ${card.burst} shots`}
          onClick={(e) => {
            e.stopPropagation()
            onBurst(card)
          }}
          onDoubleClick={(e) => e.stopPropagation()}
        >
          <Icon name="album" />
          {burstOpen ? (small ? '' : 'Stack') : card.burst}
        </button>
      )}
      {card.raw && !card.live && !small && (
        <span className="duration" aria-label="RAW and JPEG">
          RAW
        </span>
      )}
      {card.live && (
        <span className="duration" aria-label="Live Photo">
          <Icon name="live" />
          {!small && 'LIVE'}
        </span>
      )}
      {card.video && (
        <span className="duration" aria-label={`Video, ${durationLabel(card.duration)}`}>
          <Icon name="play" filled />
          {!small && durationLabel(card.duration)}
        </span>
      )}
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
