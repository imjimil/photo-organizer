import type { ReactNode } from 'react'
import { isMac, mod } from '../api'
import { Icon } from './Icon'
import { SizeSlider } from './SizeSlider'

interface Props {
  title: string
  subtitle: string
  /** Between the title and the controls: Years, Months, All. */
  center?: ReactNode
  /** Photo size, where there is a grid. */
  sizes?: boolean
  zoom: number
  selected: number
  selectionActions: ReactNode
  onZoom: (z: number, follow?: boolean) => void
  onClearSelection: () => void
  /** Opens the view options menu (order, layout) under the given button rect. */
  onViewOptions?: (r: DOMRect) => void
  /** Shown as a back button before the title (e.g. leaving Similar). */
  onBack?: () => void
  /** The search field lives here on macOS; Windows puts it in the title bar. */
  search?: ReactNode
}

/** macOS moves the window from any empty toolbar space; on Windows only the title bar does. */
const drag = isMac ? { 'data-tauri-drag-region': '' } : {}

/**
 * Unified toolbar floating over the grid (content scrolls beneath it). Controls sit in glass groups, as in
 * macOS Photos; while quotes are selected it swaps to the selection's actions.
 */
export function Toolbar({ sizes = true, search, ...p }: Props) {
  const selecting = p.selected > 0
  return (
    <header className="toolbar" {...drag}>
      {p.onBack && !selecting && (
        <button className="glass circle back" onClick={p.onBack} aria-label="Back" title="Back (Esc)">
          <Icon name="left" />
        </button>
      )}
      <div className="tb-title" {...drag} key={selecting ? 'title-sel' : 'title-view'}>
        {selecting ? (
          <h1>{p.selected === 1 ? '1 item selected' : `${p.selected.toLocaleString()} items selected`}</h1>
        ) : (
          <>
            <h1>{p.title}</h1>
            {p.subtitle && <p>{p.subtitle}</p>}
          </>
        )}
      </div>

      {!selecting && p.center}

      {selecting ? (
        <div className="tb-controls" key="controls-sel">
          {p.selectionActions}
          <button className="glass circle" onClick={p.onClearSelection} aria-label="Clear selection" title="Clear selection (Esc)">
            <Icon name="close" />
          </button>
        </div>
      ) : (
        <div className="tb-controls" key="controls-view">
          {sizes && (
            <div className="glass group size-group">
              <SizeSlider zoom={p.zoom} keys={mod} onZoom={p.onZoom} />
            </div>
          )}
          {p.onViewOptions && (
            <button className="glass circle" onClick={(e) => p.onViewOptions?.(e.currentTarget.getBoundingClientRect())} aria-label="View options" title="View options" aria-haspopup="menu">
              <Icon name="sliders" />
            </button>
          )}
          {search}
        </div>
      )}
    </header>
  )
}
