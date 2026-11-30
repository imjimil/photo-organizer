import { useCallback, useEffect, useLayoutEffect, useRef, useState, type ReactNode } from 'react'
import { api, revealLabel, type Card, type Detail } from '../api'
import { Icon } from './Icon'

interface Props {
  cards: Card[]
  index: number
  origin: DOMRect
  terms: string[]
  onIndex: (i: number) => void
  onClosed: () => void
  toast: (msg: string) => void
}

const PANEL = 360
const PAD = 40

function fit(card: Card): DOMRect {
  const narrow = window.innerWidth <= 860
  const w = (narrow ? window.innerWidth : window.innerWidth - PANEL) - PAD * 2
  const h = (narrow ? window.innerHeight * 0.58 : window.innerHeight) - PAD * 2
  const s = Math.min(w / card.width, h / card.height)
  const iw = card.width * s
  const ih = card.height * s
  return new DOMRect(PAD + (w - iw) / 2, PAD + (h - ih) / 2, iw, ih)
}

function delta(from: DOMRect, to: DOMRect) {
  return `translate(${from.x - to.x}px, ${from.y - to.y}px) scale(${from.width / to.width}, ${from.height / to.height})`
}

const ZOOM = 'transform var(--t-zoom) var(--ease)'

/** Tile grows into the viewer (FLIP) and returns to its tile on close. */
export function Viewer({ cards, index, origin, terms, onIndex, onClosed, toast }: Props) {
  const card = cards[index]
  const img = useRef<HTMLImageElement>(null)
  const [open, setOpen] = useState(false)
  const [loaded, setDetail] = useState<Detail | null>(null)
  const [fullId, setFullId] = useState<number | null>(null)
  const detail = loaded?.card.id === card.id ? loaded : null
  const full = fullId === card.id
  const closing = useRef(false)
  const target = fit(card)

  useLayoutEffect(() => {
    const el = img.current!
    el.style.transition = 'none'
    el.style.transform = delta(origin, fit(cards[index]))
    void el.getBoundingClientRect()
    requestAnimationFrame(() => {
      el.style.transition = ZOOM
      el.style.transform = 'none'
      setOpen(true)
    })
    // Opening animation runs once; later index changes swap in place.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [])

  useEffect(() => {
    let live = true
    api.imageDetail(card.id).then((d) => live && setDetail(d), () => {})
    return () => {
      live = false
    }
  }, [card.id])

  const close = useCallback(() => {
    if (closing.current) return
    closing.current = true
    const el = img.current!
    const tile = document.querySelector<HTMLElement>(`.tile[data-id="${card.id}"]`)
    setOpen(false)
    if (tile) {
      el.style.transition = ZOOM
      el.style.transform = delta(tile.getBoundingClientRect(), fit(card))
    } else {
      el.style.transition = 'opacity var(--t-state) linear'
      el.style.opacity = '0'
    }
    const ms = parseFloat(getComputedStyle(document.documentElement).getPropertyValue('--t-zoom')) || 420
    setTimeout(onClosed, ms)
  }, [card, onClosed])

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key === 'Escape') close()
      else if (e.key === 'ArrowRight' && index < cards.length - 1) onIndex(index + 1)
      else if (e.key === 'ArrowLeft' && index > 0) onIndex(index - 1)
      else return
      e.preventDefault()
    }
    window.addEventListener('keydown', onKey)
    return () => window.removeEventListener('keydown', onKey)
  }, [close, index, cards.length, onIndex])

  const copyText = async () => {
    if (!detail?.text) return
    await navigator.clipboard.writeText(detail.text)
    toast('Text copied')
  }

  const copyImage = async () => {
    try {
      const blob = await fetch(api.src(card.path)).then((r) => r.blob())
      const png = blob.type === 'image/png' ? blob : await toPng(blob)
      await navigator.clipboard.write([new ClipboardItem({ 'image/png': png })])
      toast('Image copied')
    } catch {
      toast('This image could not be copied')
    }
  }

  return (
    <div className={open ? 'viewer open' : 'viewer'} role="dialog" aria-modal="true" aria-label={card.name}>
      <div className="viewer-scrim" onClick={close} />
      <div className="viewer-stage" onClick={close}>
        <img
          ref={img}
          className="viewer-img"
          src={api.src(full ? card.path : card.thumb)}
          alt=""
          draggable={false}
          style={{ left: target.x, top: target.y, width: target.width, height: target.height }}
          onClick={(e) => e.stopPropagation()}
        />
        {/* Full resolution decodes off-screen, then swaps in without a flash. */}
        {!full && <img hidden src={api.src(card.path)} alt="" onLoad={() => setFullId(card.id)} />}
      </div>
      <aside className="viewer-panel">
        <div className={detail && !detail.text.trim() ? 'viewer-text none' : 'viewer-text'}>
          {detail ? detail.text.trim() ? highlight(detail.text.trim(), terms) : 'No words found in this image.' : null}
        </div>
        <div className="viewer-facts">
          <span className="name">{card.name}</span>
          <span>{[detail?.source, card.folder].filter(Boolean).join(' / ')}</span>
          <span>{new Date(card.mtime * 1000).toLocaleDateString(undefined, { day: 'numeric', month: 'long', year: 'numeric' })}</span>
        </div>
        <div className="viewer-actions">
          <button className="button" onClick={copyText} disabled={!detail?.text.trim()}>
            Copy text
          </button>
          <button className="button quiet" onClick={copyImage}>
            Copy image
          </button>
          <button className="button quiet" onClick={() => api.reveal(card.path).catch((e) => toast(String(e)))}>
            {revealLabel}
          </button>
        </div>
      </aside>
      <button className="viewer-close" onClick={close} aria-label="Close">
        <Icon name="close" />
      </button>
    </div>
  )
}

async function toPng(blob: Blob): Promise<Blob> {
  const bmp = await createImageBitmap(blob)
  const c = new OffscreenCanvas(bmp.width, bmp.height)
  c.getContext('2d')!.drawImage(bmp, 0, 0)
  return c.convertToBlob({ type: 'image/png' })
}

const esc = (s: string) => s.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')

/** Marks search terms in the transcribed text; phrases match across line breaks. */
function highlight(text: string, terms: string[]): ReactNode {
  const parts = terms.filter((t) => t.trim().length >= 3).map((t) => t.trim().split(/\s+/).map(esc).join('\\s+'))
  if (!parts.length) return text
  const re = new RegExp(`(${parts.sort((a, b) => b.length - a.length).join('|')})`, 'gi')
  return text.split(re).map((p, i) => (i % 2 ? <mark key={i}>{p}</mark> : p))
}
