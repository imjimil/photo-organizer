import { useEffect, useState } from 'react'
import { api } from '../api'

/**
 * Windows 11 caption buttons for our frameless window. Drawn as 10×10 glyphs with 1px strokes, the same
 * geometry as Segoe Fluent Icons, so they match on Windows 10 too (which lacks that font). The maximize
 * button's id is the target of tauri-plugin-snap-layout: hovering it opens the native Snap Layouts menu.
 */
export function WindowControls() {
  const [max, setMax] = useState(false)
  useEffect(() => {
    let live = true
    const sync = () => api.window.isMaximized().then((m) => live && setMax(m), () => {})
    sync()
    const off = api.window.onResized(sync)
    // Windows dims the title bar and caption glyphs while the window is in the background.
    const focus = () => document.body.classList.toggle('inactive', !document.hasFocus())
    focus()
    window.addEventListener('focus', focus)
    window.addEventListener('blur', focus)
    return () => {
      live = false
      off()
      window.removeEventListener('focus', focus)
      window.removeEventListener('blur', focus)
    }
  }, [])
  return (
    <div className="win-controls" role="group" aria-label="Window">
      <button tabIndex={-1} aria-label="Minimize" title="Minimize" onClick={() => void api.window.minimize()}>
        <svg viewBox="0 0 10 10" aria-hidden="true">
          <path d="M0 5.5h10" />
        </svg>
      </button>
      <button id="win-max" tabIndex={-1} aria-label={max ? 'Restore' : 'Maximize'} title={max ? 'Restore Down' : 'Maximize'} onClick={() => void api.window.toggleMaximize()}>
        <svg viewBox="0 0 10 10" aria-hidden="true">
          {max ? <path d="M2.5 2.5V1.2a.7.7 0 0 1 .7-.7h5.6a.7.7 0 0 1 .7.7v5.6a.7.7 0 0 1-.7.7H7.5M1.2 2.5h5.6a.7.7 0 0 1 .7.7v5.6a.7.7 0 0 1-.7.7H1.2a.7.7 0 0 1-.7-.7V3.2a.7.7 0 0 1 .7-.7z" /> : <rect x="0.5" y="0.5" width="9" height="9" rx="1" />}
        </svg>
      </button>
      <button className="close" tabIndex={-1} aria-label="Close" title="Close" onClick={() => void api.window.close()}>
        <svg viewBox="0 0 10 10" aria-hidden="true">
          <path d="M0.5 0.5l9 9M9.5 0.5l-9 9" />
        </svg>
      </button>
    </div>
  )
}
