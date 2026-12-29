import { indexState } from '../lib/indexState'
import { useState, type MouseEvent } from 'react'
import { isMac, type Album, type DownloadEvent, type IndexStatus, type Overview, type SmartAlbum, type Source, type View } from '../api'
import { Icon, type IconName } from './Icon'
import { NameRow } from './NameRow'

export interface Pinned {
  key: string
  icon: IconName
  label: string
  count?: number
  on: boolean
  onOpen: () => void
  onMenu: (e: MouseEvent) => void
  /** Set while its name is being changed here. */
  onRename?: (name?: string) => void
}

interface Props {
  view: View
  /** What the user keeps here from Collections. */
  pinned: Pinned[]
  searching: boolean
  overview: Overview | null
  /** "about 9 min left" for the current indexing phase, once it can be told. */
  eta?: string | null
  status: IndexStatus
  albums: Album[]
  sources: Source[]
  renaming: number | 'new' | null
  onView: (v: View) => void
  onRename: (id: number | 'new' | null, name?: string) => void
  /** Shows the name field for a new album or for renaming one. */
  onStartRename: (id: number | 'new') => void
  onAlbumMenu: (a: Album, e: MouseEvent) => void
  smartAlbums: SmartAlbum[]
  /** The smart album whose search is showing. */
  openSmart: number | null
  renamingSmart: number | null
  onSmart: (a: SmartAlbum) => void
  onRenameSmart: (id: number | null, name?: string) => void
  onStartRenameSmart: (id: number) => void
  onSmartMenu: (a: SmartAlbum, e: MouseEvent) => void
  onFolderMenu: (s: Source, e: MouseEvent) => void
  onAddFolder: () => void
  /** Windows has no File menu: + opens a menu of ways to bring photos in. */
  onAddMenu?: (e: MouseEvent) => void
  onPause: () => void
  onResume: () => void
  /** Opens the list of photos that couldn't be read. */
  onAttention: () => void
  /** A downloaded update's version, waiting for a restart. */
  update?: string | null
  onUpdate?: () => void
  /** Windows: Settings sits at the foot of the navigation pane. */
  onSettings?: () => void
  /** Windows: the collapsed pane is a rail of icons. */
  compact?: boolean
  /** Set while the search models are not on this computer: browsing works, smart search waits for them. */
  models?: { missingBytes: number; progress: DownloadEvent | null; downloading: boolean; error: string | null }
  onDownload: () => void
  onCancelDownload: () => void
}

/** The pages that open from Collections keep it selected, so the sidebar always says where you are. */
const IN_COLLECTIONS = new Set<View['kind']>(['collections', 'memories', 'themes', 'people', 'places', 'duplicates'])

const PHASE: Record<IndexStatus['phase'], string> = {
  idle: '',
  scanning: 'Checking folders',
  reading: 'Reading text',
  understanding: 'Learning meaning',
  looking: 'Analyzing images',
  people: 'Finding people',
  themes: 'Finding themes',
  switching: 'Switching models',
}

const gb = (bytes: number) => `${(bytes / 1e9).toFixed(1)} GB`

const same = (a: View, b: View) => a.kind === b.kind && ('id' in a ? a.id : null) === ('id' in b ? b.id : null)
const n = (x: number) => x.toLocaleString()

const FOLDED = 'opal.sidebar.folded'

export function Sidebar(p: Props) {
  // Sections the user folded, remembered on this device.
  const [folded, setFolded] = useState<Set<string>>(() => {
    try {
      return new Set(JSON.parse(localStorage.getItem(FOLDED) ?? '[]') as string[])
    } catch {
      return new Set()
    }
  })
  const open = (id: string) => !folded.has(id)
  const title = (id: string, label: string, action?: React.ReactNode) => (
    <div className="side-title">
      <button
        className="side-fold"
        aria-expanded={open(id)}
        onClick={() =>
          setFolded((f) => {
            const next = new Set(f)
            if (!next.delete(id)) next.add(id)
            try {
              localStorage.setItem(FOLDED, JSON.stringify([...next]))
            } catch {
              /* per-device preference only */
            }
            return next
          })
        }
      >
        {label}
        <Icon name="right" className="chev" />
      </button>
      {action}
    </div>
  )
  const row = (v: View, icon: IconName, label: string, count?: number, on = same(p.view, v)) => (
    <button className="side-row" aria-current={!p.searching && on} onClick={() => p.onView(v)} title={p.compact ? label : undefined}>
      <Icon name={icon} />
      <span className="label">{label}</span>
      {count !== undefined && count > 0 && <span className="count">{n(count)}</span>}
    </button>
  )
  const o = p.overview
  const { pending, failed } = o ? indexState(o) : { pending: false, failed: 0 }

  return (
    <nav className={p.compact ? 'sidebar compact' : 'sidebar'} aria-label="Sidebar" {...(isMac && { 'data-tauri-drag-region': '' })}>
      <div className="side-scroll">
        <div className="side-section">
          {row({ kind: 'all' }, 'photos', 'Library', o?.images)}
          {row({ kind: 'favorites' }, 'heart', 'Favorites')}
          {row({ kind: 'recent' }, 'clock', 'Recently Added')}
          {row({ kind: 'collections' }, 'collections', 'Collections', undefined, IN_COLLECTIONS.has(p.view.kind) && !p.pinned.some((x) => x.on))}
          {p.pinned.map((x) =>
            x.onRename ? (
              <NameRow key={x.key} initial={x.label} icon={x.icon} placeholder="Name" onDone={x.onRename} />
            ) : (
              <button
                key={x.key}
                className="side-row"
                aria-current={x.on}
                onClick={x.onOpen}
                onContextMenu={(e) => {
                  e.preventDefault()
                  x.onMenu(e)
                }}
                title={p.compact ? x.label : undefined}
              >
                <Icon name={x.icon} />
                <span className="label">{x.label}</span>
                {!!x.count && <span className="count">{n(x.count)}</span>}
              </button>
            ),
          )}
        </div>

        <div className="side-section">
          {title(
            'albums',
            'Albums',
            <button onClick={() => p.onStartRename('new')} aria-label="New album" title="New album">
              <Icon name="plus" />
            </button>,
          )}
          {(open('albums') || p.renaming !== null) && p.albums.map((a) =>
            p.renaming === a.id ? (
              <NameRow key={a.id} initial={a.name} onDone={(name) => p.onRename(a.id, name)} />
            ) : (
              <div
                key={a.id}
                onContextMenu={(e) => {
                  e.preventDefault()
                  p.onAlbumMenu(a, e)
                }}
                onDoubleClick={() => p.onStartRename(a.id)}
              >
                {row({ kind: 'album', id: a.id }, 'album', a.name, a.count)}
              </div>
            ),
          )}
          {(open('albums') || p.renamingSmart !== null) && p.smartAlbums.map((a) =>
            p.renamingSmart === a.id ? (
              <NameRow key={`s${a.id}`} initial={a.name} icon="sparkle" onDone={(name) => p.onRenameSmart(a.id, name)} />
            ) : (
              <div
                key={`s${a.id}`}
                onContextMenu={(e) => {
                  e.preventDefault()
                  p.onSmartMenu(a, e)
                }}
                onDoubleClick={() => p.onStartRenameSmart(a.id)}
              >
                <button className="side-row" aria-current={p.openSmart === a.id} onClick={() => p.onSmart(a)} title={p.compact ? a.name : a.query}>
                  <Icon name="sparkle" />
                  <span className="label">{a.name}</span>
                </button>
              </div>
            ),
          )}
          {p.renaming === 'new' && <NameRow initial="" onDone={(name) => p.onRename('new', name)} />}
          {open('albums') && !p.albums.length && !p.smartAlbums.length && p.renaming !== 'new' && <div className="side-empty">Group photos you return to</div>}
        </div>

        <div className="side-section">
          {title(
            'folders',
            'Folders',
            <button onClick={(e) => (p.onAddMenu ? p.onAddMenu(e) : p.onAddFolder())} aria-label={p.onAddMenu ? 'Add photos' : 'Add folder'} title={p.onAddMenu ? 'Add photos' : 'Add folder'} aria-haspopup={p.onAddMenu ? 'menu' : undefined}>
              <Icon name="plus" />
            </button>,
          )}
          {open('folders') && p.sources.map((s) => (
            <div
              key={s.id}
              className={s.online ? undefined : 'offline'}
              title={s.online ? s.path : `${s.path} is not connected`}
              onContextMenu={(e) => {
                e.preventDefault()
                p.onFolderMenu(s, e)
              }}
            >
              {row({ kind: 'folder', id: s.id }, 'folder', s.online ? s.name : `${s.name} (not connected)`)}
            </div>
          ))}
        </div>
      </div>

      {p.onSettings && (
        <div className="side-foot">
          <button className="side-row" onClick={p.onSettings} title={p.compact ? 'Settings' : undefined}>
            <Icon name="gear" />
            <span className="label">Settings</span>
          </button>
        </div>
      )}
      {p.update && !p.compact && (
        <div className="status" aria-live="polite">
          <div className="status-row">
            <span>Update ready</span>
            <button onClick={p.onUpdate}>Restart</button>
          </div>
          <p className="status-note">Opal {p.update}</p>
        </div>
      )}
      {p.compact ? null : p.models?.downloading ? (
        <div className="status" aria-live="polite">
          <div className="status-row">
            <span>
              Downloading models {gb(p.models.progress?.done ?? 0)} of {gb(p.models.progress?.total || p.models.missingBytes)}
            </span>
            <button onClick={p.onCancelDownload}>Cancel</button>
          </div>
          <div className="status-bar">
            <div style={{ transform: `scaleX(${p.models.progress?.total ? Math.max(0.02, p.models.progress.done / p.models.progress.total) : 0.02})` }} />
          </div>
        </div>
      ) : p.status.running ? (
        <div className="status" aria-live="polite">
          <div className="status-row">
            <span>
              {p.status.paused ?? PHASE[p.status.phase]}
              {!p.status.paused && (p.eta ? `, ${p.eta}` : p.status.total > 0 && ` ${Math.floor((100 * p.status.done) / p.status.total)}%`)}
            </span>
            <button onClick={p.onPause}>Pause</button>
          </div>
          <div className="status-bar">
            <div style={{ transform: `scaleX(${p.status.total ? Math.max(0.02, p.status.done / p.status.total) : 0.02})` }} />
          </div>
          {o && o.images > 0 && p.status.phase !== 'scanning' && (
            <p className="status-note">
              {p.status.phase === 'switching' ? 'Search works as before' : `Search covers ${o.seen.toLocaleString()} of ${o.images.toLocaleString()} photos`}
            </p>
          )}
        </div>
      ) : p.status.error ? (
        <div className="status" role="alert">
          <div className="status-row">
            <span>Indexing stopped</span>
            <button onClick={p.onResume}>Try Again</button>
          </div>
          <p className="status-note error" title={p.status.error}>
            {p.status.error.startsWith('model:')
              ? "The search models couldn't be opened. If this keeps happening, choose them again in Settings ▸ Search & People."
              : p.status.error}
          </p>
        </div>
      ) : p.models ? (
        <div className="status" role={p.models.error ? 'alert' : undefined}>
          <div className="status-row">
            <span>Smart search</span>
            <button onClick={p.onDownload}>{p.models.error ? 'Try Again' : 'Download'}</button>
          </div>
          <p className={p.models.error ? 'status-note error' : 'status-note'}>
            {p.models.error ?? `Find photos by their words, meaning and look. ${gb(p.models.missingBytes)}, once.`}
          </p>
        </div>
      ) : pending ? (
        <div className="status">
          <div className="status-row">
            <span>Indexing paused</span>
            <button onClick={p.onResume}>Resume</button>
          </div>
        </div>
      ) : failed > 0 ? (
        <div className="status">
          <div className="status-row">
            <span>{failed === 1 ? "1 photo couldn't be read" : `${n(failed)} photos couldn't be read`}</span>
            <button onClick={p.onAttention}>Review</button>
          </div>
        </div>
      ) : null}
    </nav>
  )
}
