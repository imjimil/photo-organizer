import { useEffect, useState } from 'react'
import { api, type Card, type Spot } from '../api'
import { Sheet } from './Sheet'

const pad = (n: number) => String(n).padStart(2, '0')
const when = (c: Card) => c.taken ?? c.mtime

/** Adjust Date and Time: the earliest photo gets the date typed, the others move by as much, keeping their order. */
export function DateSheet({ cards, onDone, onClose }: { cards: Card[]; onDone: (by: number) => void; onClose: () => void }) {
  const first = Math.min(...cards.map(when))
  const was = new Date(first * 1000)
  const [day, setDay] = useState(`${was.getFullYear()}-${pad(was.getMonth() + 1)}-${pad(was.getDate())}`)
  const [time, setTime] = useState(`${pad(was.getHours())}:${pad(was.getMinutes())}`)
  const [y, mo, d] = day.split('-').map(Number)
  const [h, mi] = time.split(':').map(Number)
  const to = new Date(y, mo - 1, d, h, mi, was.getSeconds()).getTime() / 1000
  const ok = Number.isFinite(to) && y >= 1826 && y <= new Date().getFullYear() + 1
  const by = ok ? Math.round(to - first) : 0
  return (
    <Sheet
      title="Adjust Date and Time"
      onClose={onClose}
      footer={
        <>
          <button className="btn" onClick={onClose}>
            Cancel
          </button>
          <button className="btn primary" onClick={() => onDone(by)} disabled={!ok || by === 0}>
            Adjust
          </button>
        </>
      }
    >
      <section>
        <div className="date-fields">
          <input className="field" type="date" aria-label="Date" value={day} onChange={(e) => setDay(e.target.value)} autoFocus />
          <input className="field" type="time" aria-label="Time" value={time} onChange={(e) => setTime(e.target.value)} />
        </div>
        <p className="muted export-note">
          {cards.length > 1
            ? `The first of these ${cards.length.toLocaleString()} photos was ${was.toLocaleString(undefined, { dateStyle: 'medium', timeStyle: 'short' })}. All of them move by as much, so they stay in order.`
            : `Was ${was.toLocaleString(undefined, { dateStyle: 'medium', timeStyle: 'short' })}.`}{' '}
          The file isn't changed.
        </p>
      </section>
    </Sheet>
  )
}

/** "48.85, 2.35" typed as a place. */
function coords(q: string): Spot | null {
  const m = q.trim().match(/^(-?\d{1,2}(?:\.\d+)?)\s*[,\s]\s*(-?\d{1,3}(?:\.\d+)?)$/)
  if (!m) return null
  const [lat, lon] = [Number(m[1]), Number(m[2])]
  return Math.abs(lat) <= 90 && Math.abs(lon) <= 180 ? { city: `${lat.toFixed(4)}, ${lon.toFixed(4)}`, country: 'Coordinates', lat, lon } : null
}

/** Adjust Location: pick a city as you type (or type coordinates), or remove the location. */
export function PlaceSheet({ cards, onDone, onClose }: { cards: Card[]; onDone: (at: [number, number] | null) => void; onClose: () => void }) {
  const [query, setQuery] = useState('')
  const [found, setFound] = useState<Spot[]>([])
  const exact = coords(query)
  const hits = exact ? [exact] : found
  useEffect(() => {
    let live = true
    api.findPlaces(query).then((h) => live && setFound(h), () => {})
    return () => {
      live = false
    }
  }, [query])
  const n = cards.length
  return (
    <Sheet
      title={n > 1 ? `Adjust Location of ${n.toLocaleString()} Photos` : 'Adjust Location'}
      onClose={onClose}
      footer={
        <>
          <button className="btn" onClick={() => onDone(null)}>
            Remove Location
          </button>
          <button className="btn" onClick={onClose}>
            Cancel
          </button>
        </>
      }
    >
      <section>
        <input
          className="field"
          type="search"
          placeholder="City, or latitude and longitude"
          aria-label="Place"
          value={query}
          onChange={(e) => setQuery(e.target.value)}
          onKeyDown={(e) => e.key === 'Enter' && hits[0] && onDone([hits[0].lat, hits[0].lon])}
          autoFocus
        />
      </section>
      {hits.length > 0 && (
        <section>
          <div className="list place-hits" role="list" aria-label="Places">
            {hits.map((s) => (
              <button key={`${s.city}${s.lat}${s.lon}`} className="list-row" role="listitem" onClick={() => onDone([s.lat, s.lon])}>
                <div className="main">
                  <div>{s.city}</div>
                  <div>{s.country}</div>
                </div>
              </button>
            ))}
          </div>
        </section>
      )}
    </Sheet>
  )
}
