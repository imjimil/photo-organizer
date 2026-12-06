import { useMemo } from 'react'
import { api, type City } from '../api'
import { LAND } from '../lib/land'
import { byCountry } from '../lib/places'

/** The map's view: the box around every place, padded, at least 40° wide, 5:2, within 84°N to 60°S (no poles). */
function frame(cities: City[]): string {
  const xs = cities.map((c) => c.lon + 180)
  const ys = cities.map((c) => 90 - c.lat)
  const [left, right, top, bottom] = [Math.min(...xs), Math.max(...xs), Math.min(...ys), Math.max(...ys)]
  const w = Math.min(360, Math.max(40, (right - left) * 1.3, (bottom - top) * 1.3 * 2))
  const h = w / 2.5
  const x = Math.min(Math.max((left + right) / 2 - w / 2, 0), 360 - w)
  const y = Math.min(Math.max((top + bottom) / 2 - h / 2, 6), 150 - h)
  return `${x} ${y} ${w} ${h}`
}

/** Where the photos were taken: a map with a dot per city (bigger for more photos), then the cities by country. */
export function Places({ cities, onOpen }: { cities: City[]; onOpen: (c: City) => void }) {
  const view = useMemo(() => frame(cities), [cities])
  const width = Number(view.split(' ')[2])
  const most = Math.max(...cities.map((c) => c.count))
  return (
    <div className="places">
      <svg className="places-map" viewBox={view} role="img" aria-label={`Map of ${cities.length} ${cities.length === 1 ? 'place' : 'places'}`}>
        <path d={LAND} className="land" />
        {[...cities].reverse().map((c) => (
          <circle
            key={`${c.cc} ${c.city}`}
            cx={c.lon + 180}
            cy={90 - c.lat}
            r={(width / 360) * (1.2 + 2.8 * Math.sqrt(c.count / most))}
            className="place-dot"
            onClick={() => onOpen(c)}
          >
            <title>{`${c.city}, ${c.country}: ${c.count.toLocaleString()}`}</title>
          </circle>
        ))}
      </svg>
      {byCountry(cities).map((g) => (
        <section key={g.country} className="place-country">
          <h3>
            {g.country} <span>{g.count.toLocaleString()}</span>
          </h3>
          <div className="place-cities">
            {g.cities.map((c) => (
              <button key={c.city} className="place" onClick={() => onOpen(c)}>
                {c.cover ? <img src={api.src(c.cover.thumb)} alt="" draggable={false} loading="lazy" /> : <span className="place-blank" />}
                <span className="place-name">{c.city}</span>
                <span className="place-count">{c.count.toLocaleString()}</span>
              </button>
            ))}
          </div>
        </section>
      ))}
      <p className="places-credit">Place names from GeoNames (CC BY 4.0), map from Natural Earth. Looked up on this Mac or PC; nothing is sent anywhere.</p>
    </div>
  )
}
