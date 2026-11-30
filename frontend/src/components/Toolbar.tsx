import type { ReactNode, Ref } from 'react'
import { mod } from '../api'
import { ZOOM_ROWS } from '../lib/zoom'
import { Icon } from './Icon'
import { SearchField } from './SearchField'

interface Props {
  title: string
  subtitle: string
  scrolled: boolean
  query: string
  busy: boolean
  searchRef: Ref<HTMLInputElement>
  zoom: number
  selected: number
  selectionActions: ReactNode
  onQuery: (q: string) => void
  onCommit: (q: string) => void
  onZoom: (z: number) => void
  onClearSelection: () => void
  onSettings: () => void
  /** Opens the view options menu (sort, shuffle) under the given button rect. */
  onViewOptions?: (r: DOMRect) => void
  /** Shown as a back button before the title (e.g. leaving Similar). */
  onBack?: () => void
}

/** Unified title-bar toolbar; swaps to selection actions while items are selected (Google Photos). */
export function Toolbar({ searchRef, ...p }: Props) {
  return (
    <header className={p.scrolled ? 'toolbar scrolled' : 'toolbar'} data-tauri-drag-region>
      {p.selected > 0 ? (
        <div className="tb-selection" key="sel">
          <button className="tb-btn" onClick={p.onClearSelection} aria-label="Clear selection" title="Clear selection (Esc)">
            <Icon name="close" />
          </button>
          <strong>{p.selected.toLocaleString()} selected</strong>
          {p.selectionActions}
        </div>
      ) : (
        <>
          {p.onBack && (
            <button className="tb-btn back" onClick={p.onBack} aria-label="Back" title="Back (Esc)">
              <Icon name="left" />
            </button>
          )}
          <div className="tb-title" data-tauri-drag-region>
            <h1>{p.title}</h1>
            <p>{p.subtitle}</p>
          </div>
          <SearchField ref={searchRef} value={p.query} busy={p.busy} onChange={p.onQuery} onCommit={p.onCommit} />
          <label className="zoom" title={`Zoom (${mod}+ / ${mod}−)`}>
            <Icon name="minus" />
            <input type="range" min={0} max={ZOOM_ROWS.length - 1} step={1} value={p.zoom} onChange={(e) => p.onZoom(+e.target.value)} aria-label="Thumbnail size" />
            <Icon name="plus" />
          </label>
          {p.onViewOptions && (
            <button className="tb-btn" onClick={(e) => p.onViewOptions?.(e.currentTarget.getBoundingClientRect())} aria-label="View options" title="Sort and shuffle">
              <Icon name="more" />
            </button>
          )}
          <button className="tb-btn" onClick={p.onSettings} aria-label="Settings" title={`Settings (${mod},)`}>
            <Icon name="gear" />
          </button>
        </>
      )}
    </header>
  )
}
