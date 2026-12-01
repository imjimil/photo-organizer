import type { ReactNode, Ref } from 'react'
import { mod } from '../api'
import { ZOOM_ROWS } from '../lib/zoom'
import { Icon } from './Icon'
import { SearchField } from './SearchField'

interface Props {
  title: string
  subtitle: string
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

/**
 * Unified toolbar floating over the grid (content scrolls beneath it). Controls sit in glass groups, as in
 * macOS Photos; while quotes are selected it swaps to the selection's actions.
 */
export function Toolbar({ searchRef, ...p }: Props) {
  const selecting = p.selected > 0
  return (
    <header className="toolbar" data-tauri-drag-region>
      {p.onBack && !selecting && (
        <button className="glass circle back" onClick={p.onBack} aria-label="Back" title="Back (Esc)">
          <Icon name="left" />
        </button>
      )}
      <div className="tb-title" data-tauri-drag-region key={selecting ? 'title-sel' : 'title-view'}>
        {selecting ? (
          <h1>{p.selected === 1 ? '1 quote selected' : `${p.selected.toLocaleString()} quotes selected`}</h1>
        ) : (
          <>
            <h1>{p.title}</h1>
            <p>{p.subtitle}</p>
          </>
        )}
      </div>

      {selecting ? (
        <div className="tb-controls" key="controls-sel">
          {p.selectionActions}
          <button className="glass circle" onClick={p.onClearSelection} aria-label="Clear selection" title="Clear selection (Esc)">
            <Icon name="close" />
          </button>
        </div>
      ) : (
        <div className="tb-controls" key="controls-view">
          <div className="glass group" role="group" aria-label="Thumbnail size">
            <button onClick={() => p.onZoom(p.zoom - 1)} disabled={p.zoom <= 0} aria-label="Smaller thumbnails" title={`Smaller (${mod}−)`}>
              <Icon name="minus" />
            </button>
            <button onClick={() => p.onZoom(p.zoom + 1)} disabled={p.zoom >= ZOOM_ROWS.length - 1} aria-label="Larger thumbnails" title={`Larger (${mod}+)`}>
              <Icon name="plus" />
            </button>
          </div>
          <div className="glass group">
            {p.onViewOptions && (
              <button onClick={(e) => p.onViewOptions?.(e.currentTarget.getBoundingClientRect())} aria-label="Sort" title="Sort and shuffle">
                <Icon name="sort" />
              </button>
            )}
            <button onClick={p.onSettings} aria-label="Settings" title={`Settings (${mod},)`}>
              <Icon name="gear" />
            </button>
          </div>
          <SearchField ref={searchRef} value={p.query} busy={p.busy} onChange={p.onQuery} onCommit={p.onCommit} />
        </div>
      )}
    </header>
  )
}
