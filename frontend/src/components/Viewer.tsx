import { useCallback, useEffect, useLayoutEffect, useRef, useState, type PointerEvent as ReactPointerEvent } from 'react'
import { api, isMac, mod, revealLabel, type Album, type Card, type Detail } from '../api'
import { dateOf, longDate } from '../lib/dates'
import { reflow } from '../lib/reflow'
import { highlight } from '../lib/text'
import { Icon } from './Icon'
import type { MenuEntry } from './Menu'

interface Props {
  cards: Card[]
  index: number
  origin: DOMRect
  terms: string[]
  backLabel: string
  albums: Album[]
  infoOpen: boolean
  onInfo: (open: boolean) => void
  onIndex: (i: number) => void
  onClosed: () => void
  onFavorite: (card: Card) => void
  onCopyText: (ids: number[]) => void
  onCopyImage: (card: Card) => void
  onMenu: (x: number, y: number, entries: MenuEntry[]) => void
  albumEntries: (ids: number[]) => MenuEntry[]
  /** Leave the viewer and list images like this one. */
  onShowSimilar: (card: Card) => void
  /** Switch to images like `card`, opening `cards[index]`. */
  onOpenSimilar: (card: Card, cards: Card[], index: number) => void
  toast: (msg: string) => void
}

const BAR = 52
const PANEL = 368
const PAD = 20
/** Similar images shown in the panel (two rows of three). */
const SIMILAR = 6
const MAX_ZOOM = 8
/** Quote text taller than this is folded behind "Show more". */
const FOLD = 360

/** Where the photo sits when not zoomed: as large as fits below the bar and beside the panel. */
function fit(card: Card, panel: boolean): DOMRect {
  const w = window.innerWidth - (panel ? PANEL : 0) - PAD * 2
  const h = window.innerHeight - BAR - PAD
  const s = Math.min(w / card.fullWidth, h / card.fullHeight, 2)
  const iw = card.fullWidth * s
  const ih = card.fullHeight * s
  return new DOMRect(PAD + (w - iw) / 2, BAR + (h - ih) / 2, iw, ih)
}

const delta = (from: DOMRect, to: DOMRect) =>
  `translate(${from.x - to.x}px, ${from.y - to.y}px) scale(${from.width / to.width}, ${from.height / to.height})`

const ZOOM_T = 'transform var(--t-zoom) var(--ease-zoom)'

type Zoom = { s: number; x: number; y: number }
const NONE: Zoom = { s: 1, x: 0, y: 0 }

/** Keeps a zoomed photo covering the stage (or centred when smaller than it). */
function clampZoom(z: Zoom, box: DOMRect, panel: boolean): Zoom {
  const s = Math.max(1, Math.min(MAX_ZOOM, z.s))
  if (s === 1) return NONE
  const right = window.innerWidth - (panel ? PANEL : 0)
  const axis = (t: number, start: number, size: number, lo: number, hi: number) => {
    const len = size * s
    if (len <= hi - lo) return (lo + hi) / 2 - start - len / 2
    return Math.min(lo - start, Math.max(hi - start - len, t))
  }
  return { s, x: axis(z.x, box.x, box.width, 0, right), y: axis(z.y, box.y, box.height, BAR, window.innerHeight) }
}

/** Photo viewer: the tile grows into place and returns to it on close; details live in a panel beside it. */
export function Viewer(p: Props) {
  const card = p.cards[p.index]
  const img = useRef<HTMLImageElement>(null)
  const [open, setOpen] = useState(false)
  /** React styles the photo's transform only while 'open'; opening and closing animate it directly. */
  const [phase, setPhase] = useState<'opening' | 'open' | 'closing'>('opening')
  const [loaded, setDetail] = useState<Detail | null>(null)
  const [fullId, setFullId] = useState<number | null>(null)
  const [similar, setSimilar] = useState<{ id: number; cards: Card[] } | null>(null)
  const [zoom, setZoom] = useState<Zoom>(NONE)
  const [smooth, setSmooth] = useState(true)
  const [unfolded, setUnfolded] = useState<number | null>(null)
  const [overflow, setOverflow] = useState(false)
  const words = useRef<HTMLDivElement>(null)
  const [, setSize] = useState(0)
  const pan = useRef<{ id: number; x: number; y: number; z: Zoom; moved: boolean } | null>(null)
  const detail = loaded?.card.id === card.id ? loaded : null
  const target = fit(card, p.infoOpen)
  const zoomed = zoom.s > 1

  useLayoutEffect(() => {
    const el = img.current!
    el.style.transition = 'none'
    el.style.transform = delta(p.origin, fit(p.cards[p.index], p.infoOpen))
    void el.getBoundingClientRect()
    const raf = requestAnimationFrame(() => {
      el.style.transition = ZOOM_T
      el.style.transform = 'none'
      setOpen(true)
    })
    const ms = parseFloat(getComputedStyle(document.documentElement).getPropertyValue('--t-zoom')) || 380
    const done = window.setTimeout(() => setPhase('open'), ms + 20)
    return () => {
      cancelAnimationFrame(raf)
      clearTimeout(done)
    }
    // Opening runs once; index changes swap in place.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [])

  useEffect(() => {
    const r = () => {
      setSize((n) => n + 1)
      setZoom(NONE)
    }
    window.addEventListener('resize', r)
    return () => window.removeEventListener('resize', r)
  }, [])

  // A new photo, or the panel opening, starts unzoomed.
  useEffect(() => {
    // eslint-disable-next-line react-hooks/set-state-in-effect
    setZoom(NONE)
  }, [card.id, p.infoOpen])

  useEffect(() => {
    let live = true
    api.imageDetail(card.id).then((d) => live && setDetail(d), () => {})
    return () => {
      live = false
    }
  }, [card.id])

  useEffect(() => {
    if (!p.infoOpen) return
    let live = true
    // Fetch a full page so "Show All" and opening one need no second round-trip.
    api.similar(card.id, 120).then((cards) => live && setSimilar({ id: card.id, cards }), () => {})
    return () => {
      live = false
    }
  }, [card.id, p.infoOpen])
  const similarCards = similar?.id === card.id ? similar.cards : null

  const { onClosed } = p
  const close = useCallback(() => {
    if (phase === 'closing') return
    setOpen(false)
    setPhase('closing')
    const ms = parseFloat(getComputedStyle(document.documentElement).getPropertyValue('--t-zoom')) || 380
    setTimeout(onClosed, ms)
  }, [phase, onClosed])

  // Runs after React has dropped its own transform, so the hand-set animation back to the tile sticks.
  useLayoutEffect(() => {
    if (phase !== 'closing') return
    const el = img.current!
    const tile = document.querySelector<HTMLElement>(`.tile[data-id="${card.id}"]`)
    if (tile) {
      el.style.transition = ZOOM_T
      el.style.transform = delta(tile.getBoundingClientRect(), fit(card, p.infoOpen))
    } else {
      el.style.transition = 'opacity var(--t) linear'
      el.style.opacity = '0'
    }
  }, [phase, card, p.infoOpen])

  // Long text folds behind "Show more" so the facts below stay in reach.
  useLayoutEffect(() => {
    const el = words.current
    setOverflow(!!el && el.scrollHeight > FOLD + 40)
  }, [loaded, card.id])

  /** Zooms to `s`, keeping the photo point under (px, py) still. */
  const zoomAt = useCallback(
    (s: number, px: number, py: number, animate: boolean) => {
      setSmooth(animate)
      setZoom((z) => {
        const box = fit(card, p.infoOpen)
        const qx = (px - box.x - z.x) / z.s
        const qy = (py - box.y - z.y) / z.s
        return clampZoom({ s, x: px - box.x - s * qx, y: py - box.y - s * qy }, box, p.infoOpen)
      })
    },
    [card, p.infoOpen],
  )
  const center = () => {
    const box = fit(card, p.infoOpen)
    return [box.x + box.width / 2, box.y + box.height / 2] as const
  }
  /** 1:1 pixels when the original is much larger than the screen, else a comfortable 2.5×. */
  const detailZoom = () => {
    const actual = card.fullWidth / target.width
    return actual >= 1.6 ? Math.min(actual, MAX_ZOOM) : 2.5
  }

  const { onIndex, onInfo, onFavorite, onCopyText, infoOpen, cards, index } = p
  useEffect(() => {
    const key = (e: KeyboardEvent) => {
      if ((e.target as HTMLElement).closest('input') && e.key !== 'Escape') return
      const cmd = e.metaKey || e.ctrlKey
      const [cx, cy] = center()
      if (e.key === 'Escape') {
        if (zoomed) zoomAt(1, cx, cy, true)
        else close()
      } else if (e.key === ' ' && !(e.target as HTMLElement).closest('.details')) close()
      else if (e.key === 'ArrowRight' && index < cards.length - 1) onIndex(index + 1)
      else if (e.key === 'ArrowLeft' && index > 0) onIndex(index - 1)
      else if (e.key === 'i' && cmd) onInfo(!infoOpen)
      else if (e.key === 'c' && cmd && !window.getSelection()?.toString()) onCopyText([cards[index].id])
      else if ((e.key === '.' || e.key === 'f') && !cmd) onFavorite(cards[index])
      else if ((e.key === '=' || e.key === '+') && !cmd) zoomAt(zoom.s * 1.6, cx, cy, true)
      else if (e.key === '-' && !cmd) zoomAt(zoom.s / 1.6, cx, cy, true)
      else if (e.key === '0' && !cmd) zoomAt(1, cx, cy, true)
      else return
      e.preventDefault()
    }
    window.addEventListener('keydown', key)
    return () => window.removeEventListener('keydown', key)
  })

  // Pinch / ⌘-scroll zooms everywhere; a plain mouse wheel zooms on Windows (Photos), and pans a zoomed photo on a Mac.
  const stage = useRef<HTMLDivElement>(null)
  useEffect(() => {
    const el = stage.current
    if (!el) return
    const wheel = (e: WheelEvent) => {
      e.preventDefault()
      const pinch = e.ctrlKey || e.metaKey
      if (pinch || !isMac) {
        const k = Math.exp(-e.deltaY * (pinch ? 0.01 : 0.0025))
        setZoom((z) => {
          const s = z.s * k
          const box = fit(card, infoOpen)
          const qx = (e.clientX - box.x - z.x) / z.s
          const qy = (e.clientY - box.y - z.y) / z.s
          return clampZoom({ s, x: e.clientX - box.x - s * qx, y: e.clientY - box.y - s * qy }, box, infoOpen)
        })
        setSmooth(false)
      } else {
        setZoom((z) => (z.s > 1 ? clampZoom({ ...z, x: z.x - e.deltaX, y: z.y - e.deltaY }, fit(card, infoOpen), infoOpen) : z))
        setSmooth(false)
      }
    }
    el.addEventListener('wheel', wheel, { passive: false })
    return () => el.removeEventListener('wheel', wheel)
  }, [card, infoOpen])

  const panStart = (e: ReactPointerEvent<HTMLImageElement>) => {
    if (e.button !== 0 || !zoomed) return
    e.currentTarget.setPointerCapture(e.pointerId)
    pan.current = { id: e.pointerId, x: e.clientX, y: e.clientY, z: zoom, moved: false }
  }
  const panMove = (e: ReactPointerEvent<HTMLImageElement>) => {
    const g = pan.current
    if (!g || g.id !== e.pointerId) return
    const dx = e.clientX - g.x
    const dy = e.clientY - g.y
    if (Math.abs(dx) + Math.abs(dy) > 3) g.moved = true
    setSmooth(false)
    setZoom(clampZoom({ ...g.z, x: g.z.x + dx, y: g.z.y + dy }, fit(card, p.infoOpen), p.infoOpen))
  }
  const panEnd = () => (pan.current = null)

  const date = dateOf(card)
  const albumNames = (detail?.albums ?? []).map((id) => p.albums.find((a) => a.id === id)?.name).filter(Boolean)
  const paras = detail ? reflow(detail.text) : []
  const folded = overflow && unfolded !== card.id
  const more = (e: React.MouseEvent) => {
    const r = e.currentTarget.getBoundingClientRect()
    p.onMenu(r.right - 220, r.bottom + 6, [
      { label: 'Copy Image', icon: 'image', run: () => p.onCopyImage(card) },
      { label: 'Show Similar', icon: 'photos', run: () => p.onShowSimilar(card) },
      { label: 'Add to Album', icon: 'album', submenu: p.albumEntries([card.id]) },
      'separator',
      { label: revealLabel, icon: 'reveal', run: () => api.reveal(card.path).catch((err) => p.toast(String(err))) },
    ])
  }
  const reveal = () => api.reveal(card.path).catch((err) => p.toast(String(err)))
  const size = detail ? (detail.size >= 1_048_576 ? `${(detail.size / 1_048_576).toFixed(1)} MB` : `${Math.max(1, Math.round(detail.size / 1024))} KB`) : null

  return (
    <div className={['viewer', open && 'open', p.infoOpen && 'with-details'].filter(Boolean).join(' ')} role="dialog" aria-modal="true" aria-label={card.name}>
      <div className="viewer-bg" />
      <header className="viewer-bar" data-tauri-drag-region>
        <button className="tb-btn back" onClick={close} title="Back (Esc)">
          <Icon name="left" />
          <span>{p.backLabel}</span>
        </button>
        <div className="viewer-title" data-tauri-drag-region>
          <b>{date.toLocaleDateString(undefined, { month: 'long', day: 'numeric', year: 'numeric' })}</b>
          <span>
            {(p.index + 1).toLocaleString()} of {p.cards.length.toLocaleString()}
          </span>
        </div>
        <div className="viewer-actions">
          <button className="tb-btn" onClick={() => p.onFavorite(card)} aria-pressed={card.favorite} title={card.favorite ? 'Remove from Favorites (F)' : 'Add to Favorites (F)'} aria-label="Favorite">
            <Icon name="heart" filled={card.favorite} className={card.favorite ? 'heart on' : 'heart'} />
          </button>
          <button className="tb-btn" onClick={() => p.onCopyText([card.id])} disabled={detail ? !detail.text.trim() : false} title={`Copy text (${mod}C)`} aria-label="Copy text">
            <Icon name="copy" />
          </button>
          <button className="tb-btn" onClick={() => p.onInfo(!p.infoOpen)} aria-pressed={p.infoOpen} title={`Details (${mod}I)`} aria-label="Details">
            <Icon name="info" />
          </button>
          <button className="tb-btn" onClick={more} aria-label="More" title="More">
            <Icon name="more" />
          </button>
        </div>
      </header>

      <div className={zoomed ? 'viewer-stage zoomed' : 'viewer-stage'} ref={stage}>
        <img
          ref={img}
          className="viewer-img"
          src={api.src(fullId === card.id ? card.path : card.thumb)}
          alt=""
          draggable={false}
          onDoubleClick={(e) => (zoomed ? zoomAt(1, e.clientX, e.clientY, true) : zoomAt(detailZoom(), e.clientX, e.clientY, true))}
          onPointerDown={panStart}
          onPointerMove={panMove}
          onPointerUp={panEnd}
          onPointerCancel={panEnd}
          style={{
            left: target.x,
            top: target.y,
            width: target.width,
            height: target.height,
            ...(phase === 'open' && {
              transform: zoomed ? `translate(${zoom.x}px, ${zoom.y}px) scale(${zoom.s})` : 'none',
              transition:
                [smooth && ZOOM_T, !zoomed && 'left var(--t-zoom) var(--ease-zoom), top var(--t-zoom) var(--ease-zoom), width var(--t-zoom) var(--ease-zoom), height var(--t-zoom) var(--ease-zoom)']
                  .filter(Boolean)
                  .join(', ') || 'none',
            }),
          }}
        />
        {fullId !== card.id && <img hidden src={api.src(card.path)} alt="" onLoad={() => setFullId(card.id)} />}
        {p.index > 0 && !zoomed && (
          <button className="viewer-nav prev" onClick={() => p.onIndex(p.index - 1)} aria-label="Previous" title="Previous (←)">
            <Icon name="left" />
          </button>
        )}
        {p.index < p.cards.length - 1 && !zoomed && (
          <button className="viewer-nav next" onClick={() => p.onIndex(p.index + 1)} aria-label="Next" title="Next (→)">
            <Icon name="right" />
          </button>
        )}
        {zoomed && (
          <button className="viewer-zoom-badge" onClick={() => zoomAt(1, ...center(), true)} title="Fit to window (0)">
            {Math.round(zoom.s * 100)}%
          </button>
        )}
      </div>

      <aside className="details" aria-label="Details" aria-hidden={!p.infoOpen} inert={!p.infoOpen}>
        <div className="details-scroll">
          <section className={['words', detail && !paras.length && 'none', folded && 'folded'].filter(Boolean).join(' ')} aria-label="Text in this image">
            {!detail ? null : paras.length ? (
              <>
                <div className="words-body" style={folded ? { maxHeight: FOLD } : undefined} ref={words}>
                  {paras.map((para, i) =>
                    para.by ? (
                      <p key={i} className="by">
                        {highlight(para.text, p.terms)}
                      </p>
                    ) : (
                      <p key={i}>{highlight(para.text, p.terms)}</p>
                    ),
                  )}
                </div>
                <div className="words-foot">
                  {folded && (
                    <button className="link" onClick={() => setUnfolded(card.id)}>
                      Show more
                    </button>
                  )}
                  <button className="pill" onClick={() => p.onCopyText([card.id])}>
                    <Icon name="copy" />
                    Copy text
                  </button>
                </div>
              </>
            ) : (
              <p className="words-empty">No words in this image.</p>
            )}
          </section>

          <ul className="facts">
            <li>
              <Icon name="calendar" />
              <div>
                <span>{longDate(date)}</span>
              </div>
            </li>
            <li title={card.path}>
              <Icon name="image" />
              <div>
                <span className="clip">{card.name}</span>
                <small>
                  <span>
                    {card.fullWidth.toLocaleString()} × {card.fullHeight.toLocaleString()}
                  </span>
                  {size && <span>{size}</span>}
                </small>
              </div>
            </li>
            <li>
              <Icon name="folder" />
              <button className="fact-link" onClick={reveal} title={`${revealLabel}: ${card.path}`}>
                <span className="clip">{[detail?.source, card.folder].filter(Boolean).join(' / ') || 'Folder'}</span>
                <small>{revealLabel}</small>
              </button>
            </li>
            {albumNames.length > 0 && (
              <li>
                <Icon name="album" />
                <div className="chips">
                  {albumNames.map((a) => (
                    <span key={a}>{a}</span>
                  ))}
                </div>
              </li>
            )}
            {detail && detail.copies.length > 0 && (
              <li title={detail.copies.join('\n')}>
                <Icon name="copy" />
                <div>
                  <span>
                    {detail.copies.length === 1 ? '1 other copy' : `${detail.copies.length} other copies`} in your folders
                  </span>
                </div>
              </li>
            )}
          </ul>

          {similarCards && similarCards.length > 0 && (
            <section className="similar" aria-label="Similar quotes">
              <header>
                <h3>Similar</h3>
                {similarCards.length > SIMILAR && (
                  <button className="link" onClick={() => p.onShowSimilar(card)}>
                    Show all
                  </button>
                )}
              </header>
              <div className="similar-grid">
                {similarCards.slice(0, SIMILAR).map((c, i) => (
                  <button key={c.id} onClick={() => p.onOpenSimilar(card, similarCards, i)} aria-label={c.name} title={c.name}>
                    <img src={api.src(c.thumb)} alt="" draggable={false} loading="lazy" />
                  </button>
                ))}
              </div>
            </section>
          )}
        </div>
      </aside>
    </div>
  )
}
