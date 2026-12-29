import { useCallback, useEffect, useLayoutEffect, useRef, useState, type PointerEvent as ReactPointerEvent } from 'react'
import { markFor, type Mark } from '../lib/marks'
import { Note } from './Note'
import { shareTip as tip } from '../lib/exporting'
import type { UndoEntry } from '../lib/undo'
import { Tags } from './Tags'
import { Editor, type EditTab } from './Editor'
import { api, fullPath, isMac, mod, revealLabel, type Album, type Card, type Detail, type TextLine } from '../api'
import { dateOf, longDate } from '../lib/dates'
import { cameraLine, exposureLine, placeLine } from '../lib/facts'
import { reflow } from '../lib/reflow'
import { highlight } from '../lib/text'
import { pop } from '../lib/pop'
import { pictureRect } from '../lib/layout'
import { Icon } from './Icon'
import { IMPORT_ICON, importWhen } from '../lib/importCopy'
import type { MenuEntry } from './Menu'
import { cssMs } from '../lib/motion'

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
  /** Stars or a pick/reject flag for this photo. */
  onMark: (card: Card, mark: Mark) => void
  /** Turn the photo a quarter (positive is clockwise). */
  onRotate: (card: Card, quarters: number) => void
  /** Adjust Date and Time, Adjust Location: open their sheets for this photo. */
  onAdjustDate: (card: Card) => void
  onAdjustPlace: (card: Card) => void
  /** Hide the photo, or in the Hidden album (`hiddenView`) unhide it. */
  onHide: (card: Card) => void
  hiddenView: boolean
  /** Keep an edit: the crop (`null`: show it whole) and the light and color. */
  onEdit: (card: Card, crop: [number, number, number, number] | null, adjust: [number, number, number, number]) => void
  /** Every tag in the library, for suggestions. */
  knownTags: string[]
  /** A tag was added or removed (the library's tag list may have changed). */
  onTagsChanged: () => void
  /** Show every photo with this tag. */
  onOpenTag: (tag: string) => void
  /** Show someone's photos. */
  onOpenPerson: (person: { id: number; name: string | null }) => void
  onCopyText: (ids: number[]) => void
  onCopyImage: (card: Card) => void
  onMenu: (x: number, y: number, entries: MenuEntry[]) => void
  albumEntries: (ids: number[]) => MenuEntry[]
  /** Leave the viewer and list images like this one. */
  onShowSimilar: (card: Card) => void
  /** Switch to images like `card`, opening `cards[index]`. */
  onOpenSimilar: (card: Card, cards: Card[], index: number) => void
  toast: (msg: string) => void
  /** Something the user did here that Edit ▸ Undo can take back. */
  record: (e: UndoEntry) => void
  /** Goes up after an undo or redo: what's shown is read again. */
  rev: number
  onExport: (card: Card) => void
  /** Share this photo from `button`; `originals` when ⌥ (Shift on Windows) was held. */
  onShare: (card: Card, button: HTMLElement, originals: boolean) => void
  /** A slideshow of these photos from this one. */
  onSlideshow: (card: Card) => void
  onPrint: (card: Card) => void
}

const BAR = 56
/** Width the floating details card takes from the stage (card plus its margins). */
const PANEL = 368 + 20
const PAD = 20
/** Similar images shown in the panel (two rows of three). */
const SIMILAR = 6
const MAX_ZOOM = 8
/** Pinching a fitted photo below this scale and letting go closes it (Photos). */
const PINCH_CLOSE = 0.86
/** Horizontal two-finger travel that turns the page. */
const SWIPE = 70
/** Quote text taller than this is folded behind "Show more". */
const FOLD = 240

/** Where the photo sits when not zoomed: as large as fits below the bar and beside the panel. */
function fit(card: Card, panel: boolean): DOMRect {
  const w = window.innerWidth - (panel ? PANEL : 0) - PAD * 2
  const h = window.innerHeight - BAR - PAD
  const s = Math.min(w / card.fullWidth, h / card.fullHeight, 2)
  const iw = card.fullWidth * s
  const ih = card.fullHeight * s
  return new DOMRect(PAD + (w - iw) / 2, BAR + (h - ih) / 2, iw, ih)
}

/** "12 MP" for photos of a megapixel or more. */
const megapixels = (c: Card) => {
  const mp = (c.fullWidth * c.fullHeight) / 1e6
  return mp >= 1 ? `${mp >= 10 ? Math.round(mp) : mp.toFixed(1)} MP` : null
}

const delta = (from: DOMRect, to: DOMRect) =>
  `translate(${from.x - to.x}px, ${from.y - to.y}px) scale(${from.width / to.width}, ${from.height / to.height})`

const ZOOM_T = 'transform var(--t-zoom) var(--ease-zoom)'

type Zoom = { s: number; x: number; y: number }
const NONE: Zoom = { s: 1, x: 0, y: 0 }

/** Keeps a zoomed photo covering the stage (or centred when smaller than it). `shrink` allows the pinch-to-close range. */
function clampZoom(z: Zoom, box: DOMRect, panel: boolean, shrink = false): Zoom {
  const s = Math.max(shrink ? 0.6 : 1, Math.min(MAX_ZOOM, z.s))
  if (s < 1) return { s, x: (box.width * (1 - s)) / 2, y: (box.height * (1 - s)) / 2 }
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
  const video = useRef<HTMLVideoElement>(null)
  const [open, setOpen] = useState(false)
  /** React styles the photo's transform only while 'open'; opening and closing animate it directly. */
  const [phase, setPhase] = useState<'opening' | 'open' | 'closing'>('opening')
  const [loaded, setDetail] = useState<Detail | null>(null)
  const [textLines, setTextLines] = useState<{ id: number; lines: TextLine[] } | null>(null)
  const [fullId, setFullId] = useState<number | null>(null)
  /** The photo whose RAW is showing instead of its JPEG, and that RAW's viewable copy once made. */
  const [rawFor, setRawFor] = useState<number | null>(null)
  const [rawCopy, setRawCopy] = useState<{ id: number; path: string } | null>(null)
  // The full-size file to load behind the thumbnail: the original, or a JPEG copy for RAW and friends.
  const [full, setFull] = useState<{ id: number; path: string } | null>(null)
  const [videoFailed, setVideoFailed] = useState<number | null>(null)
  /** The Live Photo whose motion is playing. */
  const [liveFor, setLiveFor] = useState<number | null>(null)
  /** The photo being edited, and the tool it opened on. */
  const [editing, setEditing] = useState<{ id: number; tab: EditTab } | null>(null)
  const edit = (c: Card, tab: EditTab) => !c.video && !c.unreadable && setEditing({ id: c.id, tab })
  useEffect(() => {
    if (card.video || card.unreadable) return // videos play from the original; unreadable files have no pixels
    let live = true
    fullPath(card)
      .then((path) => live && setFull({ id: card.id, path }))
      .catch(() => {}) // an undecodable file keeps showing its thumbnail
    return () => {
      live = false
    }
  }, [card])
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
  // Direction of the last page turn, for the slide-in.
  const [lastIndex, setLastIndex] = useState(p.index)
  const [turn, setTurn] = useState<'next' | 'prev' | null>(null)
  if (lastIndex !== p.index) {
    setTurn(p.index > lastIndex ? 'next' : 'prev')
    setLastIndex(p.index)
  }

  useLayoutEffect(() => {
    // A photo or a video flies in from its tile.
    const el = img.current ?? video.current
    if (!el) return
    el.style.transition = 'none'
    el.style.transform = delta(p.origin, fit(p.cards[p.index], p.infoOpen))
    void el.getBoundingClientRect()
    const raf = requestAnimationFrame(() => {
      el.style.transition = ZOOM_T
      el.style.transform = 'none'
      setOpen(true)
    })
    const ms = cssMs('--t-zoom', 580)
    // Only an opening becomes open: Esc in the first moments must not be undone by this timer.
    const done = window.setTimeout(() => setPhase((ph) => (ph === 'opening' ? 'open' : ph)), ms + 20)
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

  // Where the words sit, so they can be selected on the photo itself (read on first view for older photos).
  useEffect(() => {
    if (card.video || card.unreadable) return
    let live = true
    api.textLines(card.id).then((lines) => live && setTextLines({ id: card.id, lines }), () => {})
    return () => {
      live = false
    }
  }, [card.id, card.video, card.unreadable])

  useEffect(() => {
    let live = true
    api.imageDetail(card.id).then((d) => live && setDetail(d), () => {})
    return () => {
      live = false
    }
  }, [card.id, p.rev])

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
  // R shows the RAW behind a JPEG, as it came out of the camera; R again (or the next photo) goes back.
  const toggleRaw = useCallback(
    (c: Card) => {
      if (rawFor === c.id) return setRawFor(null)
      setRawFor(c.id)
      if (rawCopy?.id === c.id) return
      api.displayImage(c.id, false, true).then(
        (path) => setRawCopy({ id: c.id, path }),
        (err) => {
          setRawFor(null)
          p.toast(`Can't show the RAW: ${String(err)}`)
        },
      )
    },
    [rawFor, rawCopy, p],
  )

  const close = useCallback(() => {
    if (phase === 'closing') return
    setOpen(false)
    setPhase('closing')
    setTimeout(onClosed, cssMs('--t-zoom-out', 440))
  }, [phase, onClosed])

  // Runs after React has dropped its own transform, so the hand-set animation back to the tile sticks.
  useLayoutEffect(() => {
    if (phase !== 'closing') return
    const el = img.current ?? video.current
    if (!el) return
    const tile = pictureRect(document.querySelector<HTMLElement>(`:is(.tile, .cover)[data-id="${card.id}"]`))
    if (tile) {
      el.style.transition = ZOOM_T
      el.style.transform = delta(tile, fit(card, p.infoOpen))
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

  const { onIndex, onInfo, onFavorite, onMark, onRotate, onCopyText, infoOpen, cards, index } = p
  const closeRef = useRef(close)
  useEffect(() => {
    closeRef.current = close
  })
  useEffect(() => {
    const key = (e: KeyboardEvent) => {
      if ((e.target as HTMLElement).closest('input, textarea') && e.key !== 'Escape') return
      const cmd = e.metaKey || e.ctrlKey
      const [cx, cy] = center()
      if (e.key === 'Escape') {
        if (zoomed) zoomAt(1, cx, cy, true)
        else close()
      } else if (e.key === ' ' && !(e.target as HTMLElement).closest('.details')) close()
      else if (e.key === 'ArrowRight' && index < cards.length - 1) onIndex(index + 1)
      else if (e.key === 'ArrowLeft' && index > 0) onIndex(index - 1)
      else if (e.key === 'i' && cmd) onInfo(!infoOpen)
      else if ((e.key === '[' || e.key === ']') && cmd) onRotate(cards[index], e.key === '[' ? -1 : 1)
      else if (e.key === 'c' && !cmd && !e.altKey && !cards[index].video && !cards[index].unreadable) edit(cards[index], 'crop')
      else if (e.key === 'r' && !cmd && !e.altKey && cards[index].raw) toggleRaw(cards[index])
      else if (e.key === 'e' && !cmd && !e.altKey && !cards[index].video && !cards[index].unreadable) edit(cards[index], 'adjust')
      else if (e.key === 'c' && cmd && !window.getSelection()?.toString()) onCopyText([cards[index].id])
      else if ((e.key === '.' || e.key === 'f') && !cmd) onFavorite(cards[index])
      else if (!cmd && !e.altKey && markFor(e.key, cards[index].rating ?? 0)) onMark(cards[index], markFor(e.key, cards[index].rating ?? 0)!)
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
  // A two-finger horizontal swipe turns the page; pinching a fitted photo smaller and letting go closes it.
  const stage = useRef<HTMLDivElement>(null)
  const gesture = useRef({ swipe: 0, swiped: false, timer: 0 })
  useEffect(() => {
    const el = stage.current
    if (!el) return
    const settle = () => {
      const g = gesture.current
      g.swipe = 0
      g.swiped = false
      setZoom((z) => {
        if (z.s >= 1) return z
        if (z.s < PINCH_CLOSE) window.setTimeout(() => closeRef.current(), 0)
        setSmooth(true)
        return z.s < PINCH_CLOSE ? z : NONE
      })
    }
    const wheel = (e: WheelEvent) => {
      e.preventDefault()
      const g = gesture.current
      window.clearTimeout(g.timer)
      g.timer = window.setTimeout(settle, 160)
      const pinch = e.ctrlKey || e.metaKey
      const sideways = Math.abs(e.deltaX) > Math.abs(e.deltaY) * 1.2
      if (!pinch && sideways) {
        setZoom((z) => {
          if (z.s > 1) return clampZoom({ ...z, x: z.x - e.deltaX, y: z.y - e.deltaY }, fit(card, infoOpen), infoOpen)
          if (!g.swiped) {
            g.swipe += e.deltaX
            if (Math.abs(g.swipe) > SWIPE) {
              g.swiped = true // one page per gesture
              const to = index + Math.sign(g.swipe)
              if (to >= 0 && to < cards.length) window.setTimeout(() => onIndex(to), 0)
            }
          }
          return z
        })
        setSmooth(false)
        return
      }
      if (pinch || !isMac) {
        const k = Math.exp(-e.deltaY * (pinch ? 0.01 : 0.0025))
        setZoom((z) => {
          const s = z.s * k
          const box = fit(card, infoOpen)
          if (s < 1 && pinch) return clampZoom({ s, x: 0, y: 0 }, box, infoOpen, true)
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
  }, [card, infoOpen, index, cards.length, onIndex])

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
  const facts = detail?.facts ?? null
  const camera = facts && cameraLine(facts)
  const exposure = facts && exposureLine(facts)
  const place = facts && placeLine(facts)
  const albumNames = (detail?.albums ?? []).map((id) => p.albums.find((a) => a.id === id)?.name).filter(Boolean)
  const paras = detail ? reflow(detail.text) : []
  const folded = overflow && unfolded !== card.id
  const more = (e: React.MouseEvent) => {
    const r = e.currentTarget.getBoundingClientRect()
    p.onMenu(r.right - 220, r.bottom + 6, [
      { label: 'Copy Image', icon: 'image', run: () => p.onCopyImage(card) },
      { label: 'Show Similar', icon: 'photos', run: () => p.onShowSimilar(card) },
      { label: 'Add to Album', icon: 'album', submenu: p.albumEntries([card.id]) },
      { label: 'Export…', icon: 'export', run: () => p.onExport(card) },
      { label: 'Print…', icon: 'print', run: () => p.onPrint(card) },
      { label: 'Play Slideshow', icon: 'play', run: () => p.onSlideshow(card) },
      ...(card.raw ? [{ label: rawFor === card.id ? 'Show JPEG' : 'Show RAW', icon: 'camera' as const, run: () => toggleRaw(card) }] : []),
      ...(card.video || card.unreadable
        ? []
        : [
            { label: 'Adjust Light & Color…', icon: 'sliders' as const, run: () => edit(card, 'adjust') },
            { label: 'Crop…', icon: 'crop' as const, run: () => edit(card, 'crop') },
            { label: 'Rotate Left', icon: 'turnLeft' as const, run: () => p.onRotate(card, -1) },
            { label: 'Rotate Right', icon: 'turnRight' as const, run: () => p.onRotate(card, 1) },
          ]),
      { label: 'Adjust Date and Time…', icon: 'calendar', run: () => p.onAdjustDate(card) },
      { label: 'Adjust Location…', icon: 'pin', run: () => p.onAdjustPlace(card) },
      { label: p.hiddenView ? 'Unhide' : 'Hide', icon: 'hidden', run: () => p.onHide(card) },
      'separator',
      { label: revealLabel, icon: 'reveal', run: () => api.reveal(card.path).catch((err) => p.toast(String(err))) },
    ])
  }
  const reveal = () => api.reveal(card.path).catch((err) => p.toast(String(err)))
  const photoStyle: React.CSSProperties = {
    left: target.x,
    top: target.y,
    width: target.width,
    height: target.height,
    ...(phase === 'open' && {
      transform: zoom.s !== 1 ? `translate(${zoom.x}px, ${zoom.y}px) scale(${zoom.s})` : 'none',
      transition:
        [smooth && ZOOM_T, !zoomed && 'left var(--t-zoom) var(--ease-zoom), top var(--t-zoom) var(--ease-zoom), width var(--t-zoom) var(--ease-zoom), height var(--t-zoom) var(--ease-zoom)']
          .filter(Boolean)
          .join(', ') || 'none',
    }),
  }
  const lines = textLines?.id === card.id ? textLines.lines : []
  const size = detail ? (detail.size >= 1_048_576 ? `${(detail.size / 1_048_576).toFixed(1)} MB` : `${Math.max(1, Math.round(detail.size / 1024))} KB`) : null

  return (
    <div className={['viewer', open && 'open', phase === 'closing' && 'closing', p.infoOpen && 'with-details'].filter(Boolean).join(' ')} role="dialog" aria-modal="true" aria-label={card.name}>
      {/* Pinching the photo smaller lets the library show through: letting go goes back to it. */}
      <div className="viewer-bg" style={zoom.s < 1 ? { opacity: Math.max(0.2, 0.2 + ((zoom.s - 0.6) / 0.4) * 0.8) } : undefined} />
      <header className="viewer-bar" data-tauri-drag-region>
        <div className="glass group labeled back">
          <button onClick={close} title="Back (Esc)">
            <Icon name="left" />
            <span>{p.backLabel}</span>
          </button>
        </div>
        <div className="viewer-title" data-tauri-drag-region>
          <b>{date.toLocaleDateString(undefined, { month: 'long', day: 'numeric', year: 'numeric' })}</b>
          <span>
            {(p.index + 1).toLocaleString()} of {p.cards.length.toLocaleString()}
          </span>
        </div>
        <div className="viewer-actions glass group">
          <button
            onClick={(e) => {
              if (!card.favorite) pop(e.currentTarget)
              p.onFavorite(card)
            }}
            aria-pressed={card.favorite} title={card.favorite ? 'Remove from Favorites (F)' : 'Add to Favorites (F)'} aria-label="Favorite">
            <Icon name="heart" filled={card.favorite} className={card.favorite ? 'heart on' : 'heart'} />
          </button>
          <button onClick={(e) => p.onShare(card, e.currentTarget, isMac ? e.altKey : e.shiftKey)} title={tip(isMac)} aria-label="Share">
            <Icon name="share" />
          </button>
          {!card.video && !card.unreadable && (
            <button onClick={() => edit(card, 'adjust')} title="Edit (E)" aria-label="Edit">
              <Icon name="sliders" />
            </button>
          )}
          <button onClick={() => p.onCopyText([card.id])} disabled={detail ? !detail.text.trim() : false} title={`Copy text (${mod}C)`} aria-label="Copy text">
            <Icon name="copy" />
          </button>
          <button onClick={() => p.onInfo(!p.infoOpen)} aria-pressed={p.infoOpen} title={`Details (${mod}I)`} aria-label="Details">
            <Icon name="info" />
          </button>
          <button onClick={more} aria-label="More" title="More">
            <Icon name="more" />
          </button>
        </div>
      </header>

      <div className={zoomed ? 'viewer-stage zoomed' : 'viewer-stage'} ref={stage}>
        {card.unreadable ? (
          <div className="viewer-unreadable" role="status">
            <Icon name="warning" />
            <p>Opal can't open {card.name}.</p>
            <button onClick={() => api.openDefault(card.id).catch((err) => p.toast(String(err)))}>Open in Default App</button>
          </div>
        ) : card.video ? (
          <>
            <video
              key={card.id}
              ref={video}
              className="viewer-img viewer-video"
              src={api.src(card.path) + (card.at ? `#t=${card.at.toFixed(1)}` : '')}
              poster={api.src(card.thumb)}
              controls
              autoPlay
              playsInline
              onError={(e) => {
                const err = e.currentTarget.error
                void api.logClient(`video ${card.name} failed: ${err?.code ?? '?'} ${err?.message ?? ''}`).catch(() => {})
                setVideoFailed(card.id)
              }}
              style={{ left: target.x, top: target.y, width: target.width, height: target.height }}
            />
            {videoFailed === card.id && (
              <div className="viewer-unplayable glass" role="status">
                <span>This video can't play here.</span>
                <button onClick={() => api.openDefault(card.id).catch((err) => p.toast(String(err)))}>Open in Default App</button>
              </div>
            )}
          </>
        ) : (
          <>
          <img
            key={card.id}
            ref={img}
            className={turn ? `viewer-img turn-${turn}` : 'viewer-img'}
            src={api.src(rawFor === card.id && rawCopy?.id === card.id ? rawCopy.path : fullId === card.id && full?.id === card.id ? full.path : card.thumb)}
            alt=""
            draggable={false}
            onDoubleClick={(e) => (zoomed ? zoomAt(1, e.clientX, e.clientY, true) : zoomAt(detailZoom(), e.clientX, e.clientY, true))}
            onPointerDown={panStart}
            onPointerMove={panMove}
            onPointerUp={panEnd}
            onPointerCancel={panEnd}
            style={photoStyle}
          />
          {rawFor === card.id && phase === 'open' && (
            <span className="viewer-badge glass" style={{ left: target.x + 12, top: target.y + 12 }} role="status">
              {rawCopy?.id === card.id ? 'RAW' : 'Opening RAW…'}
            </span>
          )}
          {phase === 'open' && lines.length > 0 && (
            // The words, invisible but selectable, laid over the photo where they are; moves and zooms with it.
            <svg className="viewer-text" style={photoStyle} viewBox={`0 0 ${target.width} ${target.height}`} aria-label="Text in the photo">
              {lines.map((l, i) => (
                <text
                  key={i}
                  x={l.x * target.width}
                  y={(l.y + l.h * 0.8) * target.height}
                  fontSize={l.h * target.height * 0.9}
                  textLength={Math.max(1, l.w * target.width)}
                  lengthAdjust="spacingAndGlyphs"
                >
                  {l.text}
                </text>
              ))}
            </svg>
          )}
          {card.live && liveFor === card.id && (
            <video key={`live ${card.id}`} className="viewer-img viewer-live-motion" src={api.src(card.live)} autoPlay muted playsInline onEnded={() => setLiveFor(null)} style={photoStyle} />
          )}
          {card.live && !zoomed && (
            <button
              className={liveFor === card.id ? 'viewer-live glass on' : 'viewer-live glass'}
              aria-label="Play Live Photo"
              title="Live Photo: point here to play"
              onPointerEnter={() => setLiveFor(card.id)}
              onPointerLeave={() => setLiveFor(null)}
              onClick={() => setLiveFor((f) => (f === card.id ? null : card.id))}
            >
              <Icon name="live" />
              LIVE
            </button>
          )}
          {fullId !== card.id && full?.id === card.id && <img hidden src={api.src(full.path)} alt="" onLoad={() => setFullId(card.id)} />}
          </>
        )}
        {p.index > 0 && !zoomed && (
          <button className="viewer-nav glass circle prev" onClick={() => p.onIndex(p.index - 1)} aria-label="Previous" title="Previous (←)">
            <Icon name="left" />
          </button>
        )}
        {p.index < p.cards.length - 1 && !zoomed && (
          <button className="viewer-nav glass circle next" onClick={() => p.onIndex(p.index + 1)} aria-label="Next" title="Next (→)">
            <Icon name="right" />
          </button>
        )}
        {zoomed && (
          <button className="viewer-zoom-badge glass" onClick={() => zoomAt(1, ...center(), true)} title="Fit to window (0)">
            {Math.round(zoom.s * 100)}%
          </button>
        )}
      </div>

      <aside className="details" aria-label="Details" aria-hidden={!p.infoOpen} inert={!p.infoOpen}>
        <div className="details-scroll" key={card.id}>
          <header className="details-head">
            <h2 title={card.path}>{card.name}</h2>
            <p>
              <button className="date-link" onClick={() => p.onAdjustDate(card)} title="Adjust Date and Time…">
                {longDate(date)}
                {card.taken != null && <> · {date.toLocaleTimeString(undefined, { hour: 'numeric', minute: '2-digit' })}</>}
              </button>
            </p>
          </header>

          <section className="details-card marks" aria-label="Rating, flag and note">
            <div className="rate" role="group" aria-label="Rating and flag">
              <div className="stars">
                {[1, 2, 3, 4, 5].map((n) => (
                  <button
                    key={n}
                    className={n <= (card.rating ?? 0) ? 'star on' : 'star'}
                    aria-label={`${n} ${n === 1 ? 'star' : 'stars'}`}
                    aria-pressed={card.rating === n}
                    title={`${n} ${n === 1 ? 'star' : 'stars'} (${n})`}
                    onClick={(e) => {
                      if (card.rating !== n) pop(e.currentTarget)
                      p.onMark(card, { rating: card.rating === n ? 0 : n })
                    }}
                  >
                    <Icon name="star" filled={n <= (card.rating ?? 0)} />
                  </button>
                ))}
              </div>
              <div className="flags">
                <button className={card.flag === 'pick' ? 'flag on' : 'flag'} aria-pressed={card.flag === 'pick'} title="Pick (P)" onClick={() => p.onMark(card, { flag: card.flag === 'pick' ? 'none' : 'pick' })}>
                  <Icon name="flag" filled={card.flag === 'pick'} />
                  Pick
                </button>
                <button className={card.flag === 'reject' ? 'flag reject on' : 'flag reject'} aria-pressed={card.flag === 'reject'} title="Reject (X)" onClick={() => p.onMark(card, { flag: card.flag === 'reject' ? 'none' : 'reject' })}>
                  <Icon name="reject" />
                  Reject
                </button>
              </div>
            </div>
            {detail && (
              <Note
                key={`${card.id}:${p.rev}`}
                id={card.id}
                initial={detail.note}
                onError={p.toast}
                onEdited={(id, before, after) => p.record({ label: 'Note', undo: () => api.setNote(id, before), redo: () => api.setNote(id, after) })}
              />
            )}
          </section>

          {detail && paras.length > 0 && (
            <section className={['details-sec', 'words', folded && 'folded'].filter(Boolean).join(' ')} aria-label="Text in this image">
              <h3>
                Text
                <button className="details-act" onClick={() => p.onCopyText([card.id])} title={`Copy text (${mod}C)`}>
                  <Icon name="copy" />
                  Copy
                </button>
              </h3>
              <div className="details-card words-page">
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
              {folded && (
                <button className="link words-more" onClick={() => setUnfolded(card.id)}>
                  Show more
                </button>
              )}
              </div>
            </section>
          )}

          {detail && detail.people.length > 0 && (
            <section className="details-sec" aria-label="People">
              <h3>People</h3>
              <div className="chip-row">
                {detail.people.map((who) => (
                  <button key={who.id} className={who.name ? 'person-chip' : 'person-chip unnamed'} title="Show their photos" onClick={() => p.onOpenPerson(who)}>
                    <Icon name="person" />
                    {who.name ?? 'Unnamed'}
                  </button>
                ))}
              </div>
            </section>
          )}

          {detail && (
            <section className="details-sec" aria-label="Tags">
              <h3>Tags</h3>
              <Tags
                tags={detail.tags}
                known={p.knownTags}
                onAdd={(add) => {
                  const id = card.id
                  setDetail((d) => d && { ...d, tags: [...d.tags, ...add].sort((a, b) => a.localeCompare(b)) })
                  api.addTags([id], add).then((added) => {
                    p.onTagsChanged()
                    if (added.length) p.record({ label: 'Tag', undo: async () => void (await Promise.all(added.map((a) => api.removeTag(a.ids, a.tag)))), redo: async () => void (await api.addTags([id], add)) })
                  }, (e) => p.toast(String(e)))
                }}
                onRemove={(tag) => {
                  const id = card.id
                  setDetail((d) => d && { ...d, tags: d.tags.filter((t) => t !== tag) })
                  api.removeTag([id], tag).then(() => {
                    p.onTagsChanged()
                    p.record({ label: 'Remove Tag', undo: async () => void (await api.addTags([id], [tag])), redo: () => api.removeTag([id], tag) })
                  }, (e) => p.toast(String(e)))
                }}
                onOpen={p.onOpenTag}
              />
            </section>
          )}

          <section className="details-sec" aria-label="Information">
            <h3>Information</h3>
            <ul className="details-card facts">
              {(camera || exposure) && (
                <li>
                  <Icon name="camera" />
                  <div>
                    <span className="clip">{camera ?? 'Camera'}</span>
                    {facts?.lens && <small className="clip">{facts.lens}</small>}
                    {exposure && (
                      <span className="exposure">
                        {exposure.split(' · ').map((x) => (
                          <span key={x}>{x}</span>
                        ))}
                      </span>
                    )}
                  </div>
                </li>
              )}
              <li title={card.path}>
                <Icon name="image" />
                <div>
                  <span>
                    {card.fullWidth.toLocaleString()} × {card.fullHeight.toLocaleString()}
                  </span>
                  <small>{[card.name.includes('.') ? card.name.split('.').pop()!.toUpperCase() : null, size, megapixels(card)].filter(Boolean).join(' · ')}</small>
                </div>
              </li>
              <li>
                <Icon name="pin" />
                <button className="fact-link" onClick={() => p.onAdjustPlace(card)} title={place ? `${place} · Adjust Location…` : 'Add a Location…'}>
                  <span className="clip">{detail?.place ?? place ?? 'No location'}</span>
                  <small>{place ? 'Adjust Location' : 'Add a Location'}</small>
                </button>
              </li>
              <li>
                <Icon name="folder" />
                <button className="fact-link" onClick={reveal} title={`${revealLabel}: ${card.path}`}>
                  <span className="clip">{[detail?.source, card.folder].filter(Boolean).join(' / ') || 'Folder'}</span>
                  <small>{revealLabel}</small>
                </button>
              </li>
              {detail?.imported && (
                <li>
                  <Icon name={IMPORT_ICON[detail.imported.kind] ?? 'download'} />
                  <div>
                    <span className="clip">Imported from {detail.imported.name}</span>
                    <small>{importWhen(detail.imported.at)}</small>
                  </div>
                </li>
              )}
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
          </section>

          {similarCards && similarCards.length > 0 && (
            <section className="details-sec similar" aria-label="Similar photos">
              <h3>
                Similar
                {similarCards.length > SIMILAR && (
                  <button className="details-act" onClick={() => p.onShowSimilar(card)}>
                    Show All
                  </button>
                )}
              </h3>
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

      {editing?.id === card.id && (
        <Editor
          card={card}
          tab={editing.tab}
          onCancel={() => setEditing(null)}
          onDone={(crop, adjust) => {
            setEditing(null)
            p.onEdit(card, crop, adjust)
          }}
        />
      )}
    </div>
  )
}
