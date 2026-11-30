import { api, type IndexStatus, type Source } from '../api'
import { Icon } from './Icon'

interface Props {
  sources: Source[]
  total: number
  status: IndexStatus
  onLibrary: () => void
  libraryActive: boolean
  onAdd: () => void
  onRemove: (s: Source) => void
}

const PHASE: Record<IndexStatus['phase'], string> = {
  idle: '',
  scanning: 'Checking folders',
  reading: 'Reading text',
  understanding: 'Indexing meaning',
  looking: 'Indexing images',
}

const n = (x: number) => x.toLocaleString()

export function Sidebar({ sources, total, status, onLibrary, libraryActive, onAdd, onRemove }: Props) {
  return (
    <nav className="sidebar" aria-label="Library" data-tauri-drag-region>
      <div className="side-group">
        <button className="side-row" aria-current={libraryActive} onClick={onLibrary}>
          <Icon name="library" />
          <span className="label">Library</span>
          {total > 0 && <span className="count">{n(total)}</span>}
        </button>
      </div>

      <div className="side-group">
        <div className="side-title">Folders</div>
        {sources.map((s) => (
          <div key={s.id} className={s.online ? 'side-row' : 'side-row offline'} title={s.online ? s.path : `${s.path} is not connected`}>
            <Icon name="folder" />
            <span className="label">{s.name}</span>
            <button className="remove" onClick={() => onRemove(s)} aria-label={`Remove ${s.name}`}>
              <Icon name="minus" />
            </button>
          </div>
        ))}
        <button className="side-row side-add" onClick={onAdd}>
          <Icon name="plus" />
          <span className="label">Add folder</span>
        </button>
      </div>

      <div className="side-spacer" data-tauri-drag-region />

      {status.running ? (
        <div className="progress" aria-live="polite">
          <span>
            {PHASE[status.phase]}
            {status.total > 0 && ` ${n(status.done)} of ${n(status.total)}`}
          </span>
          <button onClick={() => api.cancelIndex()}>Pause</button>
          <div className="progress-line">
            <div style={{ transform: `scaleX(${status.total ? status.done / status.total : 0.04})` }} />
          </div>
        </div>
      ) : status.error ? (
        <div className="progress" role="alert">
          <span className="error">{status.error}</span>
        </div>
      ) : null}
    </nav>
  )
}
