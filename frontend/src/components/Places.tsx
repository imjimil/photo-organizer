import { isMac } from '../lib/platform'
import { useEffect, useLayoutEffect, useMemo, useRef, useState } from 'react'
import { api, type City } from '../api'
import { clampPan, cluster, MAX_ZOOM, zoomAt, type Cluster, type View } from '../lib/cluster'
import { LAND } from '../lib/land'
import { byCountry } from '../lib/places'
import { Icon } from './Icon'

/** The first view: the box around every place, padded, at least 40° wide, 5:2, within 84°N to 60°S (no poles). */
function frame(cities: City[]): View {
  const xs = cities.map((c) => c.lon + 180)
  const ys = cities.map((c) => 90 - c.lat)
  const [left, right, top, bottom] = [Math.min(...xs), Math.max(...xs), Math.min(...ys), Math.max(...ys)]
  const w = Math.min(360, Math.max(40, (right - left) * 1.3, (bottom - top) * 1.3 * 2.5))
  return clampPan({ x: (left + right) / 2 - w / 2, y: (top + bottom) / 2 - w / 5, w, h: w / 2.5 })
}

const key = (c: Pick<City, 'cc' | 'city'>) => `${c.cc} ${c.city}`
const PIN_RADIUS = 22
const ZOOM_MS = 300
/** The house ease, cubic-bezier(0.2, 0.8, 0.2, 1), close enough for a view tween. */
const ease = (t: number) => 1 - Math.pow(1 - t, 3.2)
const calm = () => window.matchMedia('(prefers-reduced-motion: reduce)').matches

/** The finer coastline and state lines, loaded once the map is zoomed in. */
let detail: Promise<{ land: string; admin1: string }> | null = null
const loadDetail = () =>
  (detail ??= Promise.all(['land50', 'admin1'].map((n) => fetch(`/map/${n}.json`).then((r) => r.json() as Promise<{ d: string }>))).then(([l, a]) => ({ land: l.d, admin1: a.d })))

/** A map you can zoom (1–12×) and pan, with photo clusters; then the cities by country. See DESIGN.md, Places. */
export function Places({ cities, onOpen }: { cities: City[]; onOpen: (c: City) => void }) {
  const base = useMemo(() => frame(cities), [cities])
  const [view, setView] = useState(base)
  // Where the view is headed: clusters are made for it, so they don't churn during a zoom.
  const [goal, setGoal] = useState(base)
  const [width, setWidth] = useState(0)
  const [hiRes, setHiRes] = useState<{ land: string; admin1: string } | null>(null)
  const box = useRef<HTMLDivElement>(null)
  const anim = useRef(0)
  const viewRef = useRef(view)
  useLayoutEffect(() => {
    viewRef.current = view
  }, [view])
  // A new set of places starts from the whole of it again.
  const [seen, setSeen] = useState(base)
  if (seen !== base) {
    setSeen(base)
    setView(base)
    setGoal(base)
  }

  useEffect(() => {
    const el = box.current
    if (!el) return
    const ro = new ResizeObserver(() => setWidth(el.clientWidth))
    ro.observe(el)
    return () => ro.disconnect()
  }, [])

  const zoom = base.w / goal.w
  useEffect(() => {
    if (zoom > 2 && !hiRes) void loadDetail().then(setHiRes, () => {})
  }, [zoom, hiRes])

  /** Jumps (wheel, drag) or tweens (buttons, clicks) to `to`. */
  const go = (to: View, tween: boolean) => {
    cancelAnimationFrame(anim.current)
    setGoal(to)
    if (!tween || calm()) return setView(to)
    const from = viewRef.current
    const start = performance.now()
    const step = (now: number) => {
      const t = Math.min(1, (now - start) / ZOOM_MS)
      const k = ease(t)
      setView({ x: from.x + (to.x - from.x) * k, y: from.y + (to.y - from.y) * k, w: from.w + (to.w - from.w) * k, h: from.h + (to.h - from.h) * k })
      if (t < 1) anim.current = requestAnimationFrame(step)
    }
    anim.current = requestAnimationFrame(step)
  }
  useEffect(() => () => cancelAnimationFrame(anim.current), [])

  const scale = width / view.w
  /** A pointer position as a map point. */
  const toMap = (clientX: number, clientY: number) => {
    const r = box.current!.getBoundingClientRect()
    const v = viewRef.current
    return [v.x + ((clientX - r.left) / r.width) * v.w, v.y + ((clientY - r.top) / r.height) * v.h] as const
  }
  const zoomBy = (factor: number, at?: readonly [number, number], tween = true) => {
    const v = viewRef.current
    const [px, py] = at ?? [v.x + v.w / 2, v.y + v.h / 2]
    go(zoomAt(v, base, factor, px, py), tween)
  }

  // Wheel and trackpad pinch (Chromium sends it as a wheel with ctrlKey); Safari's gesture events for WebKit.
  useEffect(() => {
    const el = box.current
    if (!el) return
    const wheel = (e: WheelEvent) => {
      e.preventDefault()
      zoomBy(Math.exp(-e.deltaY / (e.ctrlKey ? 100 : 400)), toMap(e.clientX, e.clientY), false)
    }
    let last = 1
    const gstart = (e: Event) => {
      e.preventDefault()
      last = 1
    }
    const gchange = (e: Event) => {
      e.preventDefault()
      const g = e as Event & { scale: number; clientX: number; clientY: number }
      zoomBy(g.scale / last, toMap(g.clientX, g.clientY), false)
      last = g.scale
    }
    el.addEventListener('wheel', wheel, { passive: false })
    el.addEventListener('gesturestart', gstart)
    el.addEventListener('gesturechange', gchange)
    return () => {
      el.removeEventListener('wheel', wheel)
      el.removeEventListener('gesturestart', gstart)
      el.removeEventListener('gesturechange', gchange)
    }
  })

  // Drag to pan; a drag is never also a click on a marker.
  const dragged = useRef(false)
  const down = (e: React.PointerEvent) => {
    if (e.button !== 0) return
    const el = e.currentTarget as HTMLElement
    const r = el.getBoundingClientRect()
    const start = { x: e.clientX, y: e.clientY, v: viewRef.current }
    dragged.current = false
    const move = (m: PointerEvent) => {
      const dx = m.clientX - start.x
      const dy = m.clientY - start.y
      if (!dragged.current && Math.hypot(dx, dy) < 4) return
      if (!dragged.current) el.setPointerCapture(e.pointerId)
      dragged.current = true
      go(clampPan({ ...start.v, x: start.v.x - (dx / r.width) * start.v.w, y: start.v.y - (dy / r.height) * start.v.h }), false)
    }
    const up = () => {
      el.removeEventListener('pointermove', move)
      el.removeEventListener('pointerup', up)
      el.removeEventListener('pointercancel', up)
    }
    el.addEventListener('pointermove', move)
    el.addEventListener('pointerup', up)
    el.addEventListener('pointercancel', up)
  }

  const byKey = useMemo(() => new Map(cities.map((c) => [key(c), c])), [cities])
  const points = useMemo(() => cities.map((c) => ({ id: key(c), x: c.lon + 180, y: 90 - c.lat, count: c.count })), [cities])
  const clusters = useMemo(() => (width ? cluster(points, width / goal.w, PIN_RADIUS) : []), [points, width, goal.w])

  /** A single place opens its photos; a cluster zooms to show its places apart. */
  const pick = (c: Cluster) => {
    if (dragged.current) return
    if (c.members.length === 1) return onOpen(byKey.get(c.id)!)
    const ms = c.members.map((id) => byKey.get(id)!)
    const xs = ms.map((m) => m.lon + 180)
    const ys = ms.map((m) => 90 - m.lat)
    const v = viewRef.current
    const w = Math.min(v.w / 2, Math.max(base.w / MAX_ZOOM, (Math.max(...xs) - Math.min(...xs)) * 1.8, (Math.max(...ys) - Math.min(...ys)) * 1.8 * 2.5))
    const cx = (Math.max(...xs) + Math.min(...xs)) / 2
    const cy = (Math.max(...ys) + Math.min(...ys)) / 2
    go(clampPan({ x: cx - w / 2, y: cy - w / 5, w, h: w / 2.5 }), true)
  }

  return (
    <div className="places">
      <div className="places-map" ref={box} onPointerDown={down} onDoubleClick={(e) => !(e.target as Element).closest('button') && zoomBy(2, toMap(e.clientX, e.clientY))}>
        <svg viewBox={`${view.x} ${view.y} ${view.w} ${view.h}`} role="img" aria-label={`Map of ${cities.length} ${cities.length === 1 ? 'place' : 'places'}`}>
          <path d={hiRes && zoom > 2 ? hiRes.land : LAND} className="land" />
          {hiRes && zoom > 2 && <path d={hiRes.admin1} className="admin1" />}
        </svg>
        {clusters.map((c) => {
          const top = byKey.get(c.id)!
          const x = (c.x - view.x) * scale
          const y = (c.y - view.y) * scale
          if (x < -PIN_RADIUS || y < -PIN_RADIUS || x > width + PIN_RADIUS || y > (width / 2.5) + PIN_RADIUS) return null
          const more = c.members.length - 1
          return (
            <button
              key={c.id}
              className="map-pin"
              style={{ transform: `translate(${x}px, ${y}px)` }}
              onClick={() => pick(c)}
              aria-label={`${top.city}${more ? ` and ${more} more ${more === 1 ? 'place' : 'places'}` : ''}: ${c.count.toLocaleString()} ${c.count === 1 ? 'photo' : 'photos'}`}
              title={more ? `${top.city} and ${more} more` : `${top.city}, ${top.country}`}
            >
              {top.cover ? <img src={api.src(top.cover.thumb)} alt="" draggable={false} /> : <span className="place-blank" />}
              {c.count > 1 && <span className="map-pin-count">{c.count > 999 ? `${Math.round(c.count / 100) / 10}k` : c.count}</span>}
            </button>
          )
        })}
        <div className="map-zoom">
          <button onClick={() => zoomBy(2)} disabled={zoom >= MAX_ZOOM - 0.01} aria-label="Zoom in" title="Zoom in">
            <Icon name="plus" />
          </button>
          <button onClick={() => zoomBy(0.5)} disabled={zoom <= 1.01} aria-label="Zoom out" title="Zoom out">
            <Icon name="minus" />
          </button>
        </div>
      </div>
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
      <p className="places-credit">Place names from GeoNames (CC BY 4.0), map from Natural Earth. Looked up on this {isMac ? 'Mac' : 'PC'}; nothing is sent anywhere.</p>
    </div>
  )
}
