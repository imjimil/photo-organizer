import type { MouseEvent } from 'react'
import { api, type PhotoTheme } from '../api'

/** The library's themes as cover tiles: title and count over the best match. They rise in once, in order. */
export function Themes({ themes, onOpen, onMenu }: { themes: PhotoTheme[]; onOpen: (t: PhotoTheme) => void; onMenu: (e: MouseEvent, t: PhotoTheme) => void }) {
  return (
    <div className="memories themes">
      {themes.map((t, i) => (
        <button
          key={t.title}
          className="memory theme"
          style={{ '--i': Math.min(i, 12) } as React.CSSProperties}
          onClick={() => onOpen(t)}
          onContextMenu={(e) => {
            e.preventDefault()
            onMenu(e, t)
          }}
        >
          <img src={api.src(t.cover.thumb)} alt="" draggable={false} loading="lazy" />
          <span className="memory-text">
            <span className="memory-title">{t.title}</span>
            <span className="memory-dates">
              {t.count.toLocaleString()} {t.count === 1 ? 'item' : 'items'}
            </span>
          </span>
        </button>
      ))}
    </div>
  )
}
