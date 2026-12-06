import { useLayoutEffect, useRef, useState, type PointerEvent } from 'react'
import { monthAt, monthLabel, yearTicks, type Month } from '../lib/timeline'

interface Props {
  /** Toolbar height: the rail starts below it. */
  top: number
  months: Month[]
  /** Where the top of the screen is in the library, 0 (newest) to 1. */
  position: number
  onJump: (month: string) => void
}

/** Rail on the grid's right edge (Google Photos): years spaced by how much they hold; hover names the month, click or drag jumps there. */
export function Scrubber({ top, months, position, onJump }: Props) {
  const ref = useRef<HTMLDivElement>(null)
  const [height, setHeight] = useState(0)
  const [hover, setHover] = useState<{ y: number; month: string } | null>(null)
  const dragging = useRef(false)
  const last = useRef<string | null>(null)

  useLayoutEffect(() => {
    const el = ref.current!
    const ro = new ResizeObserver(([e]) => setHeight(e.contentRect.height))
    ro.observe(el)
    return () => ro.disconnect()
  }, [])

  const at = (e: PointerEvent) => {
    const r = ref.current!.getBoundingClientRect()
    const y = Math.max(0, Math.min(r.height, e.clientY - r.top))
    const month = monthAt(months, y / (r.height || 1))
    return month ? { y, month } : null
  }
  const jump = (h: { month: string } | null) => {
    if (h && h.month !== last.current) {
      last.current = h.month
      onJump(h.month)
    }
  }

  return (
    <div
      ref={ref}
      className={hover ? 'scrubber active' : 'scrubber'}
      style={{ top: top + 8 }}
      role="slider"
      aria-label="Timeline"
      aria-valuemin={0}
      aria-valuemax={100}
      aria-valuenow={Math.round(position * 100)}
      aria-valuetext={monthAt(months, position) ? monthLabel(monthAt(months, position)!) : undefined}
      tabIndex={0}
      onKeyDown={(e) => {
        const i = months.findIndex(([m]) => m === monthAt(months, position))
        const to = { ArrowDown: i + 1, ArrowUp: i - 1, Home: 0, End: months.length - 1 }[e.key]
        if (to === undefined) return
        e.preventDefault()
        const m = months[Math.max(0, Math.min(months.length - 1, to))]
        if (m) onJump(m[0])
      }}
      onPointerMove={(e) => {
        const h = at(e)
        setHover(h)
        if (dragging.current) jump(h)
      }}
      onPointerLeave={() => !dragging.current && setHover(null)}
      onPointerDown={(e) => {
        e.preventDefault()
        e.currentTarget.setPointerCapture(e.pointerId)
        dragging.current = true
        last.current = null
        jump(at(e))
      }}
      onPointerUp={(e) => {
        dragging.current = false
        if (!e.currentTarget.matches(':hover')) setHover(null)
      }}
      onPointerCancel={() => {
        dragging.current = false
        setHover(null)
      }}
    >
      {yearTicks(months, height, 22).map((t) => (
        <span key={t.year} className="scrub-year" style={{ top: t.y }}>
          {t.year}
        </span>
      ))}
      <div className="scrub-thumb" style={{ transform: `translateY(${position * height}px)` }} />
      {hover && (
        <div className="scrub-hover" style={{ transform: `translateY(${hover.y}px)` }}>
          <span>{monthLabel(hover.month)}</span>
        </div>
      )}
    </div>
  )
}
