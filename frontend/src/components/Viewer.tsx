import { useCallback, useEffect, useLayoutEffect, useRef, useState } from 'react'
import { api, mod, revealLabel, type Album, type Card, type Detail } from '../api'
import { dateOf, longDate } from '../lib/dates'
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

const STRIP = 64
const TOP = 52
const INFO = 352
/** Similar images shown in the info panel (two rows of three). */
const SIMILAR = 6

function fit(card: Card, info: boolean): DOMRect {
  const w = window.innerWidth - (info ? INFO : 0) - 64
  const h = window.innerHeight - TOP - STRIP - 24
  const s = Math.min(w / card.fullWidth, h / card.fullHeight, 3)
  const iw = card.fullWidth * s
  const ih = card.fullHeight * s
  return new DOMRect(32 + (w - iw) / 2, TOP + 12 + (h - ih) / 2, iw, ih)
}

const delta = (from: DOMRect, to: DOMRect) =>
  `translate(${from.x - to.x}px, ${from.y - to.y}px) scale(${from.width / to.width}, ${from.height / to.height})`

const ZOOM = 'transform var(--t-zoom) var(--ease-zoom)'

/** Apple Photos–style viewer. The tile grows into place and returns to it on close. */
export function Viewer(p: Props) {
  const card = p.cards[p.index]
  const img = useRef<HTMLImageElement>(null)
  const strip = useRef<HTMLDivElement>(null)
  const [open, setOpen] = useState(false)
  const [loaded, setDetail] = useState<Detail | null>(null)
  const [fullId, setFullId] = useState<number | null>(null)
  const [similar, setSimilar] = useState<{ id: number; cards: Card[] } | null>(null)
  const [, setSize] = useState(0)
  const closing = useRef(false)
  const detail = loaded?.card.id === card.id ? loaded : null
  const target = fit(card, p.infoOpen)

  useLayoutEffect(() => {
    const el = img.current!
    el.style.transition = 'none'
    el.style.transform = delta(p.origin, fit(p.cards[p.index], p.infoOpen))
    void el.getBoundingClientRect()
    const raf = requestAnimationFrame(() => {
      el.style.transition = ZOOM
      el.style.transform = 'none'
      setOpen(true)
    })
    return () => cancelAnimationFrame(raf)
    // Opening runs once; index changes swap in place.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [])

  useEffect(() => {
    const r = () => setSize((n) => n + 1)
    window.addEventListener('resize', r)
    return () => window.removeEventListener('resize', r)
  }, [])

  useEffect(() => {
    let live = true
    api.imageDetail(card.id).then((d) => live && setDetail(d), () => {})
    strip.current?.querySelector('[aria-current="true"]')?.scrollIntoView({ inline: 'center', block: 'nearest', behavior: 'smooth' })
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

  const close = useCallback(() => {
    if (closing.current) return
    closing.current = true
    const el = img.current!
    const tile = document.querySelector<HTMLElement>(`.tile[data-id="${card.id}"]`)
    setOpen(false)
    if (tile) {
      el.style.transition = ZOOM
      el.style.transform = delta(tile.getBoundingClientRect(), fit(card, p.infoOpen))
    } else {
      el.style.transition = 'opacity var(--t) linear'
      el.style.opacity = '0'
    }
    const ms = parseFloat(getComputedStyle(document.documentElement).getPropertyValue('--t-zoom')) || 380
    setTimeout(p.onClosed, ms)
  }, [card, p])

  const { onIndex, onInfo, onFavorite, onCopyText, infoOpen, cards, index } = p
  useEffect(() => {
    const key = (e: KeyboardEvent) => {
      if ((e.target as HTMLElement).closest('input, .info-text') && e.key !== 'Escape') return
      const cmd = e.metaKey || e.ctrlKey
      if (e.key === 'Escape' || e.key === ' ') close()
      else if (e.key === 'ArrowRight' && index < cards.length - 1) onIndex(index + 1)
      else if (e.key === 'ArrowLeft' && index > 0) onIndex(index - 1)
      else if (e.key === 'i' && cmd) onInfo(!infoOpen)
      else if (e.key === 'c' && cmd && !window.getSelection()?.toString()) onCopyText([cards[index].id])
      else if (e.key === '.' || e.key === 'f') onFavorite(cards[index])
      else return
      e.preventDefault()
    }
    window.addEventListener('keydown', key)
    return () => window.removeEventListener('keydown', key)
  }, [close, index, cards, onIndex, onInfo, infoOpen, onCopyText, onFavorite])

  const date = dateOf(card)
  const albumNames = (detail?.albums ?? []).map((id) => p.albums.find((a) => a.id === id)?.name).filter(Boolean)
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

  return (
    <div className={open ? 'viewer open' : 'viewer'} role="dialog" aria-modal="true" aria-label={card.name}>
      <div className="viewer-bg" />
      <div className="viewer-bar" data-tauri-drag-region>
        <button className="tb-btn" onClick={close}>
          <Icon name="left" />
          {p.backLabel}
        </button>
        <div className="viewer-title" data-tauri-drag-region>
          <b>{date.toLocaleDateString(undefined, { month: 'long', day: 'numeric', year: 'numeric' })}</b>
          <span>
            {p.index + 1} of {p.cards.length.toLocaleString()}
          </span>
        </div>
        <button className="tb-btn" onClick={() => p.onFavorite(card)} aria-pressed={card.favorite} title="Favorite (F)" aria-label="Favorite">
          <Icon name="heart" filled={card.favorite} className={card.favorite ? 'heart on' : 'heart'} />
        </button>
        <button className="tb-btn" onClick={() => p.onCopyText([card.id])} disabled={detail ? !detail.text.trim() : false} title={`Copy text (${mod}C)`}>
          <Icon name="copy" />
          Copy Text
        </button>
        <button className="tb-btn" onClick={() => p.onInfo(!p.infoOpen)} aria-pressed={p.infoOpen} title={`Info (${mod}I)`} aria-label="Info">
          <Icon name="info" />
        </button>
        <button className="tb-btn" onClick={more} aria-label="More">
          <Icon name="more" />
        </button>
      </div>

      <div className="viewer-stage" onClick={(e) => e.target === e.currentTarget && close()}>
        <img
          ref={img}
          className="viewer-img"
          src={api.src(fullId === card.id ? card.path : card.thumb)}
          alt=""
          draggable={false}
          style={{ left: target.x, top: target.y, width: target.width, height: target.height, transition: open ? 'left var(--t) var(--ease), top var(--t) var(--ease), width var(--t) var(--ease), height var(--t) var(--ease)' : undefined }}
        />
        {fullId !== card.id && <img hidden src={api.src(card.path)} alt="" onLoad={() => setFullId(card.id)} />}
        {p.index > 0 && (
          <button className="viewer-nav prev" onClick={() => p.onIndex(p.index - 1)} aria-label="Previous">
            <Icon name="left" />
          </button>
        )}
        {p.index < p.cards.length - 1 && (
          <button className="viewer-nav next" onClick={() => p.onIndex(p.index + 1)} aria-label="Next">
            <Icon name="right" />
          </button>
        )}
      </div>

      <div className="viewer-strip" ref={strip}>
        {p.cards.slice(Math.max(0, p.index - 40), p.index + 41).map((c) => {
          const i = p.cards.indexOf(c)
          return (
            <button key={c.id} aria-current={i === p.index} onClick={() => p.onIndex(i)} aria-label={c.name}>
              <img src={api.src(c.thumb)} alt="" draggable={false} loading="lazy" />
            </button>
          )
        })}
      </div>

      {p.infoOpen && (
        <aside className="info" aria-label="Info">
          <div className={detail && !detail.text.trim() ? 'info-text none' : 'info-text'}>
            {detail ? (detail.text.trim() ? highlight(detail.text.trim(), p.terms) : 'No words were found in this image.') : null}
          </div>
          <dl>
            <dt>Saved</dt>
            <dd>{longDate(date)}</dd>
            <dt>File</dt>
            <dd title={card.path}>{card.name}</dd>
            <dt>Folder</dt>
            <dd>{[detail?.source, card.folder].filter(Boolean).join(' / ') || '—'}</dd>
            {detail && (
              <>
                <dt>Size</dt>
                <dd>{detail.size >= 1_048_576 ? `${(detail.size / 1_048_576).toFixed(1)} MB` : `${Math.max(1, Math.round(detail.size / 1024))} KB`}</dd>
              </>
            )}
            {albumNames.length > 0 && (
              <>
                <dt>Albums</dt>
                <dd className="albums">
                  {albumNames.map((a) => (
                    <span key={a}>{a}</span>
                  ))}
                </dd>
              </>
            )}
            {detail && detail.copies.length > 0 && (
              <>
                <dt>Copies</dt>
                <dd title={detail.copies.join('\n')}>{detail.copies.length} more</dd>
              </>
            )}
          </dl>
          {similarCards && similarCards.length > 0 && (
            <section className="info-similar" aria-label="Similar quotes">
              <div className="info-similar-head">
                <span>Similar</span>
                {similarCards.length > SIMILAR && <button onClick={() => p.onShowSimilar(card)}>Show All</button>}
              </div>
              <div className="info-similar-grid">
                {similarCards.slice(0, SIMILAR).map((c, i) => (
                  <button key={c.id} onClick={() => p.onOpenSimilar(card, similarCards, i)} aria-label={c.name} title={c.name}>
                    <img src={api.src(c.thumb)} alt="" draggable={false} loading="lazy" />
                  </button>
                ))}
              </div>
            </section>
          )}
          <div className="info-actions">
            <button className="btn primary" onClick={() => p.onCopyText([card.id])} disabled={!detail?.text.trim()}>
              Copy Text
            </button>
            <button className="btn" onClick={() => api.reveal(card.path).catch((err) => p.toast(String(err)))}>
              {revealLabel}
            </button>
          </div>
        </aside>
      )}
    </div>
  )
}
