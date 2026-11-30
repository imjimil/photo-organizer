import { useState } from 'react'
import type { Overview, Source } from '../api'
import { Sheet } from './Sheet'

export type Theme = 'system' | 'light' | 'dark'

interface Props {
  overview: Overview | null
  sources: Source[]
  theme: Theme
  onTheme: (t: Theme) => void
  onAddFolder: () => void
  onRemoveFolder: (s: Source) => void
  onRescan: () => void
  onPause: () => void
  onAttention: () => void
  indexOnBattery: boolean | null
  onIndexOnBattery: (on: boolean) => void
  onCopyDiagnostics: () => void
  onClose: () => void
}

const n = (x = 0) => x.toLocaleString()

export function SettingsSheet(p: Props) {
  const [confirm, setConfirm] = useState<string | null>(null)
  const o = p.overview
  return (
    <Sheet title="Settings" onClose={p.onClose} footer={<button className="btn primary" onClick={p.onClose}>Done</button>}>
      <section>
        <h3>Folders</h3>
        <div className="list">
          {p.sources.map((s) => (
            <div className="list-row" key={s.id}>
              <div className="main">
                <div>{s.name}</div>
                <div>{s.online ? s.path : `Not connected: ${s.path}`}</div>
              </div>
              {confirm === s.id ? (
                <>
                  <button className="btn" onClick={() => setConfirm(null)}>Cancel</button>
                  <button className="btn danger" onClick={() => p.onRemoveFolder(s)}>Remove</button>
                </>
              ) : (
                <button className="btn" onClick={() => setConfirm(s.id)}>Remove…</button>
              )}
            </div>
          ))}
          <div className="list-row">
            <div className="main muted">Removing a folder only removes it from Opal. Your files are not touched.</div>
            <button className="btn" onClick={p.onAddFolder}>Add Folder…</button>
          </div>
        </div>
      </section>
      <section>
        <h3>Index</h3>
        <div className="stats">
          <div className="stat"><b>{n(o?.images)}</b><span>Quotes</span></div>
          <div className="stat"><b>{n(o?.read)}</b><span>Text read</span></div>
          <div className="stat"><b>{n(o?.seen)}</b><span>Images analyzed</span></div>
          {o && o.failed > 0 ? (
            <button className="stat attention" onClick={p.onAttention}>
              <b>{n(o.failed)}</b>
              <span>Need attention</span>
            </button>
          ) : (
            <div className="stat"><b>0</b><span>Need attention</span></div>
          )}
        </div>
        <div style={{ display: 'flex', gap: 8, marginTop: 10 }}>
          <button className="btn" onClick={p.onRescan}>Rescan Folders</button>
          {o?.status.running && <button className="btn" onClick={p.onPause}>Pause Indexing</button>}
        </div>
        <label className="list switch-row">
          <span className="main">
            <span>Index on battery power</span>
            <span>When off, indexing waits until this computer is plugged in.</span>
          </span>
          <input
            type="checkbox"
            role="switch"
            className="switch"
            checked={p.indexOnBattery ?? false}
            disabled={p.indexOnBattery === null}
            onChange={(e) => p.onIndexOnBattery(e.target.checked)}
          />
        </label>
      </section>
      <section>
        <h3>Appearance</h3>
        <div className="segmented" role="group" aria-label="Appearance">
          {(['system', 'light', 'dark'] as const).map((t) => (
            <button key={t} aria-pressed={p.theme === t} onClick={() => p.onTheme(t)}>
              {t === 'system' ? 'Automatic' : t === 'light' ? 'Light' : 'Dark'}
            </button>
          ))}
        </div>
      </section>
      <section>
        <h3>Troubleshooting</h3>
        <div className="list">
          <div className="list-row">
            <div className="main">
              <div>Copy Diagnostics</div>
              <div>Version, library counts and recent log lines. No images or quote text.</div>
            </div>
            <button className="btn" onClick={p.onCopyDiagnostics}>
              Copy
            </button>
          </div>
        </div>
      </section>
    </Sheet>
  )
}
