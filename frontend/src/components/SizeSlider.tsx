import type { CSSProperties } from 'react'
import { stepZoom, ZOOM_ROWS } from '../lib/zoom'
import { Icon } from './Icon'

const MAX = ZOOM_ROWS.length - 1
const SIZES = ['Smallest', 'Small', 'Medium', 'Large', 'Largest']

/** Photo size: drag anywhere between the smallest and the largest, or press an end for the next size. */
export function SizeSlider({ zoom, keys = '', onZoom }: { zoom: number; keys?: string; onZoom: (z: number, follow?: boolean) => void }) {
  return (
    <span className="size-slider">
      <button tabIndex={-1} onClick={() => onZoom(stepZoom(zoom, -1))} disabled={zoom <= 0} aria-label="Smaller photos" title={keys && `Smaller (${keys}−)`}>
        <Icon name="minus" />
      </button>
      <input
        type="range"
        min={0}
        max={MAX}
        step={0.05}
        value={zoom}
        aria-label="Photo size"
        aria-valuetext={SIZES[Math.round(zoom)]}
        style={{ '--at': `${(zoom / MAX) * 100}%` } as CSSProperties}
        onChange={(e) => onZoom(Number(e.currentTarget.value), true)}
        onKeyDown={(e) => {
          const by = { ArrowRight: 1, ArrowUp: 1, ArrowLeft: -1, ArrowDown: -1 }[e.key] as 1 | -1 | undefined
          if (!by) return
          e.preventDefault()
          onZoom(stepZoom(zoom, by))
        }}
      />
      <button tabIndex={-1} onClick={() => onZoom(stepZoom(zoom, 1))} disabled={zoom >= MAX} aria-label="Larger photos" title={keys && `Larger (${keys}+)`}>
        <Icon name="plus" />
      </button>
    </span>
  )
}
