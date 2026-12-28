import { useEffect, useRef, useState } from 'react'
import { createPortal } from 'react-dom'
import { api, type Card } from '../api'
import { dateOf } from '../lib/dates'
import { pages, PER_PAGE, type PrintLayout } from '../lib/print'
import { Switch } from './ExportSheet'
import { Segmented } from './Segmented'
import { Sheet } from './Sheet'
import '../styles/print.css'

const LAYOUT_KEY = 'opal.print.layout'
const TITLES_KEY = 'opal.print.titles'
const LAYOUTS = [
  ['one', 'One per Page'],
  ['two', 'Two per Page'],
  ['contact', 'Contact Sheet'],
] as const

const caption = (c: Card) => `${c.name} · ${dateOf(c).toLocaleDateString(undefined, { dateStyle: 'medium' })}`

/** The pages as they print: also shown, scaled down, as the preview. */
function Pages({ cards, srcs, layout, titles }: { cards: Card[]; srcs: Record<number, string>; layout: PrintLayout; titles: boolean }) {
  return (
    <>
      {pages(cards, layout).map((page, i) => (
        <div key={i} className={`print-page ${layout}`}>
          {page.map((c) => (
            <figure key={c.id}>
              {srcs[c.id] && <img src={srcs[c.id]} alt="" />}
              {titles && <figcaption>{caption(c)}</figcaption>}
            </figure>
          ))}
        </div>
      ))}
    </>
  )
}

/** Print sheet: a layout, titles on or off, a preview, and the system print dialog. See DESIGN.md, Print. */
export function PrintSheet({ cards, onClose }: { cards: Card[]; onClose: () => void }) {
  const photos = cards.filter((c) => !c.video && !c.unreadable)
  const [layout, setLayout] = useState<PrintLayout>(() => (LAYOUTS.some(([v]) => v === localStorage.getItem(LAYOUT_KEY)) ? (localStorage.getItem(LAYOUT_KEY) as PrintLayout) : photos.length > 4 ? 'contact' : 'one'))
  const [titles, setTitles] = useState(() => localStorage.getItem(TITLES_KEY) === '1')
  const [srcs, setSrcs] = useState<Record<number, string>>({})
  const [waiting, setWaiting] = useState(false)

  // Big pictures for one or two a page, thumbnails for the contact sheet's small cells.
  useEffect(() => {
    let live = true
    for (const c of photos) {
      const big = layout !== 'contact'
      ;(big ? api.displayImage(c.id) : Promise.resolve(c.thumb)).then(
        (p) => live && setSrcs((m) => ({ ...m, [c.id]: api.src(p) })),
        () => live && setSrcs((m) => ({ ...m, [c.id]: api.src(c.thumb) })),
      )
    }
    return () => {
      live = false
    }
    // eslint-disable-next-line react-hooks/exhaustive-deps -- the photos are fixed while the sheet is open
  }, [layout])

  const root = useRef<HTMLDivElement>(null)
  const print = async () => {
    setWaiting(true)
    // Every picture loaded first, or the paper gets blanks.
    const imgs = [...(root.current?.querySelectorAll('img') ?? [])]
    await Promise.all(imgs.map((img) => (img.complete ? Promise.resolve() : img.decode().catch(() => {}))))
    setWaiting(false)
    window.print()
  }
  const ready = photos.every((c) => srcs[c.id])
  const count = pages(photos, layout).length

  return (
    <>
      <Sheet
        title={photos.length === 1 ? 'Print 1 photo' : `Print ${photos.length.toLocaleString()} photos`}
        onClose={onClose}
        footer={
          <>
            <span className="export-estimate">{count === 1 ? '1 page' : `${count.toLocaleString()} pages`}</span>
            <button className="btn" onClick={onClose}>
              Cancel
            </button>
            <button className="btn primary" onClick={() => void print()} disabled={!ready || waiting || !photos.length}>
              Print…
            </button>
          </>
        }
      >
        <div className="export-sheet print-sheet">
          <section>
            <Segmented
              label="Layout"
              value={layout}
              choices={LAYOUTS}
              onChange={(v) => {
                setLayout(v)
                localStorage.setItem(LAYOUT_KEY, v)
              }}
            />
          </section>
          <section>
            <div className="list">
              <Switch
                label="Show titles and dates"
                checked={titles}
                onChange={(on) => {
                  setTitles(on)
                  localStorage.setItem(TITLES_KEY, on ? '1' : '0')
                }}
              />
            </div>
          </section>
          <section>
            <div className="print-preview" aria-label="Preview">
              <Pages cards={photos.slice(0, PER_PAGE[layout] * 6)} srcs={srcs} layout={layout} titles={titles} />
            </div>
          </section>
          {cards.length > photos.length && <p className="muted export-note">Videos aren't printed.</p>}
        </div>
      </Sheet>
      {createPortal(
        <div className="print-root" ref={root}>
          <Pages cards={photos} srcs={srcs} layout={layout} titles={titles} />
        </div>,
        document.body,
      )}
    </>
  )
}
