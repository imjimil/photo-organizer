import { useLayoutEffect, useMemo, useRef, useState, type CSSProperties, type MouseEvent, type RefObject } from 'react'
import { flushSync } from 'react-dom'
import { api, type Card, type Chapter } from '../api'
import { monthRows, unitsOf, yearsOf } from '../lib/chapters'
import type { Point } from '../lib/stage'

/** A row of months, as tall as `.month-row` in app.css. */
const ROW = 352

const photos = (n: number) => `${n.toLocaleString()} ${n === 1 ? 'photo' : 'photos'}`
const nameOf = (month: string) => new Date(+month.slice(0, 4), +month.slice(5) - 1, 1).toLocaleDateString(undefined, { month: 'long' })
/** Where to zoom from: the pointer, or the middle of what was pressed from the keyboard. */
const pointOf = (e: MouseEvent<HTMLElement>): Point => {
  if (e.detail) return { x: e.clientX, y: e.clientY }
  const r = e.currentTarget.getBoundingClientRect()
  return { x: r.left + r.width / 2, y: r.top + r.height / 2 }
}

const Cover = ({ card }: { card: Card | undefined }) => (card ? <img src={api.src(card.thumb)} alt="" draggable={false} loading="lazy" decoding="async" /> : null)

/** The library by year: a cover each, the two newest larger. */
export function Years({ chapters, onOpen }: { chapters: Chapter[]; onOpen: (month: string, at: Point) => void }) {
  const years = useMemo(() => yearsOf(chapters), [chapters])
  return (
    <div className="years">
      {years.map((y) => (
        <button key={y.year} className="year" data-month={y.month} onClick={(e) => onOpen(y.month, pointOf(e))}>
          <Cover card={y.cover} />
          <span className="year-text">
            <strong>{y.year}</strong>
            <span>{photos(y.count)}</span>
          </span>
        </button>
      ))}
    </div>
  )
}

/** The library by month: its best photos, small months side by side. */
export function Months({ chapters, scroller, onOpen }: { chapters: Chapter[]; scroller: RefObject<HTMLElement | null>; onOpen: (month: string, at: Point, photo?: number) => void }) {
  const ref = useRef<HTMLDivElement>(null)
  const [width, setWidth] = useState(0)
  useLayoutEffect(() => {
    const el = ref.current!
    setWidth(el.clientWidth)
    const ro = new ResizeObserver(([e]) => setWidth(Math.round(e.contentRect.width)))
    ro.observe(el)
    return () => ro.disconnect()
  }, [])
  // Every row holds its place; only those on screen or about to be have their photos.
  const [near, setNear] = useState<[number, number]>([0, 4])
  useLayoutEffect(() => {
    const sc = scroller.current!
    const update = () => {
      const first = Math.floor(sc.scrollTop / ROW)
      const last = Math.ceil((sc.scrollTop + sc.clientHeight) / ROW)
      // At once: after a jump the photos are there in the same frame.
      flushSync(() => setNear((n) => (n[0] === first - 2 && n[1] === last + 2 ? n : [first - 2, last + 2])))
    }
    sc.addEventListener('scroll', update, { passive: true })
    window.addEventListener('resize', update)
    return () => {
      sc.removeEventListener('scroll', update)
      window.removeEventListener('resize', update)
    }
  }, [scroller])
  const rows = useMemo(() => (width ? monthRows(chapters, width) : []), [chapters, width])
  return (
    <div ref={ref} className="months">
      {rows.map((row, i) => (
        <div key={row.months[0].month} className="month-row" style={{ maxWidth: row.units * 330 }}>
          {row.months.map((m) => {
            if (i < near[0] || i > near[1]) return <section key={m.month} className="month" data-month={m.month} />
            const n = m.covers.length
            const flip = row.months.length === 1 && i % 2 === 1
            const side = Math.ceil(Math.max(0, n - 1) / 2)
            const big = n >= 4 ? '2fr' : '1.4fr'
            return (
              <section key={m.month} className="month" data-month={m.month} style={{ flexGrow: unitsOf(n) }}>
                <button className="month-name" onClick={(e) => onOpen(m.month, pointOf(e))}>
                  <h2>
                    {nameOf(m.month)} <span>{m.month.slice(0, 4)}</span>
                  </h2>
                  <p>{[m.place, photos(m.count)].filter(Boolean).join(', ')}</p>
                </button>
                <div className="month-covers" style={{ gridTemplateColumns: (flip ? [side && `repeat(${side}, 1fr)`, big] : [big, side && `repeat(${side}, 1fr)`]).filter(Boolean).join(' ') } as CSSProperties}>
                  {n === 0 && <button className="cover" aria-label={`Open ${nameOf(m.month)}`} onClick={(e) => onOpen(m.month, pointOf(e))} style={{ gridRow: '1 / 3' }} />}
                  {m.covers.map((c, k) => (
                    <button
                      key={c.id}
                      className="cover"
                      aria-label={c.name}
                      onClick={(e) => onOpen(m.month, pointOf(e), c.id)}
                      style={k === 0 ? { gridRow: '1 / 3', gridColumn: flip ? side + 1 : 1 } : k === n - 1 && n % 2 === 0 ? { gridRow: '1 / 3' } : undefined}
                    >
                      <Cover card={c} />
                    </button>
                  ))}
                </div>
              </section>
            )
          })}
        </div>
      ))}
    </div>
  )
}
