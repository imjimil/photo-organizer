import { useEffect, useRef, useState, type ReactNode } from 'react'
import { api, isMac, revealLabel, type Backup, type ImportTarget, type IndexSpeed, type Overview, type Settings, type Source, type SystemInfo } from '../api'
import { cloudProvider } from '../lib/cloud'
import { whenLabel } from '../lib/dates'
import { useFocusTrap } from '../lib/focusTrap'
import { packFacts } from '../lib/packs'
import { Icon, type IconName } from './Icon'

export type Theme = 'system' | 'light' | 'dark'
export type SettingsPage = 'library' | 'appearance' | 'performance' | 'models' | 'help'

interface Props {
  page: SettingsPage
  onPage: (page: SettingsPage) => void
  overview: Overview | null
  sources: Source[]
  theme: Theme
  onTheme: (t: Theme) => void
  features: boolean
  onFeatures: (on: boolean) => void
  settings: Settings | null
  onSetting: <K extends keyof Settings>(key: K, value: Settings[K]) => void
  system: SystemInfo | null
  /** A model download is running: packs can't be switched until it ends. */
  downloading: boolean
  onModelPack: (id: string) => void
  /** Resolves once the folder's models passed the check and are in use; rejects with what failed. */
  onCustomModels: () => Promise<void>
  onRemovePack: (id: string) => void
  onAddFolder: () => void
  onRemoveFolder: (s: Source) => void
  onRescan: () => void
  onPause: () => void
  onResume: () => void
  onAttention: () => void
  onReveal: (path: string) => void
  onShortcuts: () => void
  onCopyDiagnostics: () => void
  onClose: () => void
}

const PAGES: { id: SettingsPage; label: string; icon: IconName; advanced?: boolean }[] = [
  { id: 'library', label: 'Library', icon: 'photos' },
  { id: 'appearance', label: 'Appearance', icon: 'appearance' },
  { id: 'performance', label: 'Performance', icon: 'cpu', advanced: true },
  { id: 'models', label: 'Models', icon: 'layers', advanced: true },
  { id: 'help', label: 'Help', icon: 'help' },
]

const n = (x = 0) => x.toLocaleString()
/** Disk sizes, decimal like Finder and Explorer. */
const gb = (b: number) => (b >= 1e9 ? `${(b / 1e9).toFixed(1)} GB` : `${Math.round(b / 1e6)} MB`)
/** Installed memory, in the binary units it is sold in (16 GB, not 17.2). */
const ram = (b: number) => `${Math.round(b / 2 ** 30)} GB`

/** Same shares as opal_core::runtime, so the numbers shown match what indexing really uses. */
const coresFor = (speed: IndexSpeed, cores: number) =>
  speed === 'gentle' ? Math.max(1, Math.floor(cores / 4)) : speed === 'balanced' ? Math.min(cores, Math.max(2, Math.floor(cores / 2))) : cores

const SPEEDS: { id: IndexSpeed; label: string; hint: string }[] = [
  { id: 'gentle', label: 'Gentle', hint: 'Quiet fans, slowest' },
  { id: 'balanced', label: 'Balanced', hint: 'Room for other work' },
  { id: 'full', label: 'Fastest', hint: 'Finishes soonest' },
]

/** Settings window: everyday choices first, the machine-level ones under Advanced. */
export function SettingsSheet(p: Props) {
  const { page, onPage: setPage, onClose } = p
  const box = useRef<HTMLDivElement>(null)
  useFocusTrap(box)
  useEffect(() => {
    const key = (e: KeyboardEvent) => e.key === 'Escape' && onClose()
    window.addEventListener('keydown', key)
    return () => window.removeEventListener('keydown', key)
  }, [onClose])

  const title = PAGES.find((x) => x.id === page)!.label
  return (
    <div className="sheet-backdrop" onMouseDown={(e) => e.target === e.currentTarget && p.onClose()}>
      <div ref={box} className="prefs" role="dialog" aria-modal="true" aria-label="Settings" tabIndex={-1}>
        <nav className="prefs-nav" aria-label="Settings sections">
          {PAGES.map((x, i) => (
            <div key={x.id}>
              {x.advanced && !PAGES[i - 1]?.advanced && <div className="prefs-group">Advanced</div>}
              {!x.advanced && PAGES[i - 1]?.advanced && <div className="prefs-gap" />}
              <button className="side-row" aria-current={page === x.id} onClick={() => setPage(x.id)}>
                <Icon name={x.icon} />
                <span className="label">{x.label}</span>
              </button>
            </div>
          ))}
        </nav>
        <div className="prefs-body">
          <header>
            <h2>{title}</h2>
            <button className="tb-btn" onClick={p.onClose} aria-label="Close settings" title="Close (Esc)">
              <Icon name="close" />
            </button>
          </header>
          <div className="prefs-scroll">
            {page === 'library' && <LibraryPage {...p} />}
            {page === 'appearance' && <AppearancePage {...p} />}
            {page === 'performance' && <PerformancePage {...p} />}
            {page === 'models' && <ModelsPage {...p} />}
            {page === 'help' && <HelpPage {...p} />}
          </div>
        </div>
      </div>
    </div>
  )
}

function Group({ title, note, children }: { title?: string; note?: ReactNode; children: ReactNode }) {
  return (
    <section className="prefs-section">
      {title && <h3>{title}</h3>}
      {children}
      {note && <p className="prefs-note">{note}</p>}
    </section>
  )
}

function Row({ title, detail, children }: { title: ReactNode; detail?: ReactNode; children?: ReactNode }) {
  return (
    <div className="list-row">
      <div className="main">
        <div>{title}</div>
        {detail && <div className="detail">{detail}</div>}
      </div>
      {children}
    </div>
  )
}

function Switch({ checked, disabled, onChange, label }: { checked: boolean; disabled?: boolean; onChange: (on: boolean) => void; label: string }) {
  return <input type="checkbox" role="switch" className="switch" aria-label={label} checked={checked} disabled={disabled} onChange={(e) => onChange(e.target.checked)} />
}

function LibraryPage(p: Props) {
  const [confirm, setConfirm] = useState<string | null>(null)
  const o = p.overview
  const running = o?.status.running ?? false
  const pending = o ? o.images > 0 && (o.read < o.images || o.seen < o.images) : false
  return (
    <>
      <Group title="Folders" note="Removing a folder only removes it from Opal. Your files stay where they are.">
        <div className="list">
          {p.sources.map((s) => (
            <Row
              key={s.id}
              title={s.name}
              detail={
                <>
                  <span className={s.online ? undefined : 'warn'} title={s.path}>
                    {s.online ? s.path : `Not connected: ${s.path}`}
                  </span>
                  {s.online && s.cloudOnly > 0 && (
                    <span className="cloud-note">
                      {s.cloudOnly === 1 ? '1 photo is' : `${s.cloudOnly.toLocaleString()} photos are`} only in {cloudProvider(s.path)}, so Opal
                      leaves {s.cloudOnly === 1 ? 'it' : 'them'} there. To include {s.cloudOnly === 1 ? 'it' : 'them'}, right-click the folder and choose{' '}
                      {isMac ? '“Keep Downloaded”' : '“Always keep on this device”'}.
                    </span>
                  )}
                </>
              }
            >
              {confirm === s.id ? (
                <>
                  <button className="btn" onClick={() => setConfirm(null)}>
                    Cancel
                  </button>
                  <button className="btn danger" onClick={() => p.onRemoveFolder(s)}>
                    Remove
                  </button>
                </>
              ) : (
                <>
                  {s.online && (
                    <button className="tb-btn" onClick={() => p.onReveal(s.path)} title={revealLabel} aria-label={`${revealLabel}: ${s.name}`}>
                      <Icon name="reveal" />
                    </button>
                  )}
                  <button className="btn" onClick={() => setConfirm(s.id)}>
                    Remove…
                  </button>
                </>
              )}
            </Row>
          ))}
          <div className="list-row add-row">
            <button className="btn" onClick={p.onAddFolder}>
              <Icon name="plus" />
              Add Folder…
            </button>
          </div>
        </div>
      </Group>

      <Group title="Index">
        <div className="stats">
          <div className="stat">
            <b>{n(o?.images)}</b>
            <span>Items</span>
          </div>
          <div className="stat">
            <b>{n(o?.read)}</b>
            <span>Text read</span>
          </div>
          <div className="stat">
            <b>{n(o?.seen)}</b>
            <span>Images analyzed</span>
          </div>
          {o && o.failed > 0 ? (
            <button className="stat attention" onClick={p.onAttention}>
              <b>{n(o.failed)}</b>
              <span>Need attention</span>
            </button>
          ) : (
            <div className="stat">
              <b>0</b>
              <span>Need attention</span>
            </div>
          )}
        </div>
        <div className="prefs-actions">
          <button className="btn" onClick={p.onRescan}>
            Rescan Folders
          </button>
          {running ? (
            <button className="btn" onClick={p.onPause}>
              Pause Indexing
            </button>
          ) : (
            pending && (
              <button className="btn" onClick={p.onResume}>
                Resume Indexing
              </button>
            )
          )}
        </div>
      </Group>

      <ImportsGroup />
      <BurstsGroup {...p} />
      <SidecarGroup {...p} />
      <BackupsGroup />
    </>
  )
}

/** Where File ▸ Import copies to. */
function ImportsGroup() {
  const [target, setTarget] = useState<ImportTarget | null>(null)
  const [error, setError] = useState<string | null>(null)
  useEffect(() => {
    let live = true
    api.importTarget().then((t) => live && setTarget(t), (e) => live && setError(String(e)))
    return () => {
      live = false
    }
  }, [])
  const change = async () => {
    const picked = await api.pickFolder('Choose where imports go')
    if (!picked) return
    setError(null)
    api.setImportTarget(picked).then(setTarget, (e) => setError(String(e)))
  }
  return (
    <Group title="Imports" note={error ?? 'Photos from your iPhone, Photos and cards are copied here, filed by day. Each import is listed under Imports in the sidebar.'}>
      <div className="list">
        <Row title="Copy to" detail={target && <span title={target.path}>{target.online ? target.label : `${target.label} isn’t connected`}</span>}>
          <button className="btn" onClick={() => void change()}>
            Change…
          </button>
        </Row>
      </div>
    </Group>
  )
}

/** How often the sidecar row asks how many files are left to write. */
const SIDECAR_POLL_MS = 700

function BurstsGroup(p: Props) {
  return (
    <Group title="Bursts">
      <div className="list">
        <Row title="Stack bursts" detail="Shots from one camera a moment apart that look alike show as one photo: your Pick, else the sharpest. Click the count on it to see them all.">
          <Switch label="Stack bursts" checked={p.settings?.stackBursts ?? true} disabled={!p.settings} onChange={(v) => p.onSetting('stackBursts', v)} />
        </Row>
      </div>
    </Group>
  )
}

function SidecarGroup(p: Props) {
  const on = p.settings?.xmpSidecars ?? false
  const [status, setStatus] = useState<{ pending: number; failing: number } | null>(null)
  // How many were queued by Write All Files, so progress can count up to it.
  const [queued, setQueued] = useState(0)
  useEffect(() => {
    if (!on) return
    let live = true
    const poll = () => api.sidecarStatus().then((st) => live && setStatus(st), () => {})
    poll()
    const t = setInterval(poll, SIDECAR_POLL_MS)
    return () => {
      live = false
      clearInterval(t)
    }
  }, [on])
  const pending = on ? (status?.pending ?? 0) : 0
  const total = Math.max(queued, pending)
  const writing = pending > 0
  return (
    <Group title="Sidecar files">
      <div className="list">
        <Row
          title="Save to sidecar files"
          detail={`Ratings, tags, notes and named people go in a small file next to each photo (IMG_0001.xmp) that Lightroom, darktable and digiKam can read. Your photos themselves are never changed.`}
        >
          <Switch label="Save to sidecar files" checked={on} disabled={!p.settings} onChange={(v) => p.onSetting('xmpSidecars', v)} />
        </Row>
        {on && (
          <Row
            title={writing ? (total > pending ? `Writing files: ${n(total - pending)} of ${n(total)} photos` : 'Writing files…') : 'Files are up to date'}
            detail={
              status && status.failing > 0 ? (
                <span className="warn">
                  {status.failing === 1 ? '1 file couldn’t be saved.' : `${n(status.failing)} files couldn’t be saved.`}{' '}
                  <button className="link" onClick={p.onAttention}>
                    See why
                  </button>
                </span>
              ) : writing ? null : (
                'Opal writes the file whenever you change something. Photos you organized before turning this on get theirs with Write All Files.'
              )
            }
          >
            <button
              className="btn"
              disabled={writing}
              onClick={() =>
                api.writeAllSidecars().then((count) => {
                  setQueued(count)
                  setStatus((st) => ({ pending: count, failing: st?.failing ?? 0 }))
                })
              }
            >
              Write All Files
            </button>
          </Row>
        )}
      </div>
    </Group>
  )
}

const size = (b: number) => (b >= 1e9 ? `${(b / 1e9).toFixed(1)} GB` : `${Math.max(1, Math.round(b / 1e6))} MB`)

/** Backups listed before "Show all". */
const BACKUPS_SHOWN = 3

function BackupsGroup() {
  const [list, setList] = useState<Backup[] | null>(null)
  const [busy, setBusy] = useState<'backup' | 'restore' | null>(null)
  const [confirm, setConfirm] = useState<string | null>(null)
  const [error, setError] = useState<string | null>(null)
  const [all, setAll] = useState(false)
  useEffect(() => {
    let live = true
    api.backups().then((b) => live && setList(b), (e) => live && setError(String(e)))
    return () => {
      live = false
    }
  }, [])
  const backUp = () => {
    setBusy('backup')
    setError(null)
    api
      .backUpNow()
      .then((made) => setList((l) => [made, ...(l ?? []).filter((b) => b.path !== made.path)]))
      .catch((e) => setError(String(e)))
      .finally(() => setBusy(null))
  }
  const restore = (b: Backup) => {
    setBusy('restore')
    setError(null)
    api.restoreBackup(b.path).catch((e) => {
      setError(String(e))
      setBusy(null)
    })
  }
  return (
    <Group
      title="Backups"
      note="Once a day Opal saves a copy of your library: albums, ratings, tags, notes, people, and what it has learned about each photo. It keeps a week of daily copies, then one a week for a month. The photos themselves stay in your folders and aren’t copied."
    >
      <div className="list">
        {list && list.length === 0 && <Row title="No backups yet" detail="The first one is made shortly after Opal opens." />}
        {(list ?? []).slice(0, all ? undefined : BACKUPS_SHOWN).map((b) => (
          <Row
            key={b.path}
            title={whenLabel(b.takenAt)}
            detail={confirm === b.path ? 'Opal restarts with your library as it was then. Your library as it is now is kept as a copy.' : `${n(b.items)} photos, ${n(b.albums)} ${b.albums === 1 ? 'album' : 'albums'}, ${size(b.bytes)}`}
          >
            {confirm === b.path ? (
              <>
                <button className="btn" onClick={() => setConfirm(null)} disabled={busy === 'restore'}>
                  Cancel
                </button>
                <button className="btn primary" onClick={() => restore(b)} disabled={busy === 'restore'} autoFocus>
                  {busy === 'restore' ? 'Restoring…' : 'Restore'}
                </button>
              </>
            ) : (
              <button className="btn" onClick={() => setConfirm(b.path)} disabled={busy !== null}>
                Restore…
              </button>
            )}
          </Row>
        ))}
        {list && list.length > BACKUPS_SHOWN && (
          <div className="list-row more-row">
            <button className="link" onClick={() => setAll((v) => !v)} aria-expanded={all}>
              {all ? 'Show fewer' : `Show all ${list.length} backups`}
            </button>
          </div>
        )}
      </div>
      {error && <p className="prefs-note warn">{error}</p>}
      <div className="prefs-actions">
        <button className="btn" onClick={backUp} disabled={busy !== null}>
          {busy === 'backup' ? 'Backing Up…' : 'Back Up Now'}
        </button>
        <button className="btn" onClick={() => api.revealBackups().catch((e) => setError(String(e)))}>
          {revealLabel}
        </button>
      </div>
    </Group>
  )
}

function AppearancePage(p: Props) {
  return (
    <>
      <Group title="Theme">
        <div className="themes" role="radiogroup" aria-label="Theme">
          {(['system', 'light', 'dark'] as const).map((t) => (
            <button key={t} role="radio" aria-checked={p.theme === t} className="theme" onClick={() => p.onTheme(t)}>
              <span className={`swatch ${t}`} aria-hidden="true">
                <i />
                <i />
                <i />
              </span>
              {t === 'system' ? 'Automatic' : t === 'light' ? 'Light' : 'Dark'}
            </button>
          ))}
        </div>
      </Group>
      <Group title="Library">
        <div className="list">
          <Row title="Feature some photos larger" detail="Favorites, and every so often another photo, take a bigger spot in the grid.">
            <Switch label="Feature some photos larger" checked={p.features} onChange={p.onFeatures} />
          </Row>
        </div>
      </Group>
    </>
  )
}

function PerformancePage(p: Props) {
  const s = p.settings
  const sys = p.system
  const running = p.overview?.status.running ?? false
  const later = running ? 'Changes apply when the current indexing finishes.' : 'Changes apply the next time Opal loads its models.'
  const accel = sys?.accelerator
  return (
    <>
      <Group title="Indexing speed" note={sys ? `This ${isMac ? 'Mac' : 'PC'} has ${sys.cores} cores and ${ram(sys.memoryBytes)} of memory. Indexing always runs at low priority. ${later}` : later}>
        <div className="speeds" role="radiogroup" aria-label="Indexing speed">
          {SPEEDS.map((x) => (
            <button key={x.id} role="radio" aria-checked={s?.indexSpeed === x.id} className="speed" disabled={!s} onClick={() => p.onSetting('indexSpeed', x.id)}>
              <span className="meter" aria-hidden="true">
                {[0, 1, 2].map((i) => (
                  <i key={i} className={i <= SPEEDS.indexOf(x) ? 'on' : undefined} />
                ))}
              </span>
              <b>{x.label}</b>
              <span>{x.hint}</span>
              {sys && <small>{coresFor(x.id, sys.cores) === sys.cores ? 'All cores' : `${coresFor(x.id, sys.cores)} of ${sys.cores} cores`}</small>}
            </button>
          ))}
        </div>
      </Group>

      <Group>
        <div className="list">
          {accel && (
            <Row
              title={isMac ? 'Use the Neural Engine and GPU' : 'Use the graphics card'}
              detail={
                isMac
                  ? `Runs the models with ${accel}. Faster, but needs several GB more memory while indexing.`
                  : `Runs the models on your graphics card with ${accel}. Usually much faster. Turn it off if indexing fails or the screen stutters.`
              }
            >
              <Switch label="Use the graphics card" checked={s?.useGpu ?? false} disabled={!s} onChange={(on) => p.onSetting('useGpu', on)} />
            </Row>
          )}
          <Row title="Index on battery power" detail="When off, indexing waits until this computer is plugged in.">
            <Switch label="Index on battery power" checked={s?.indexOnBattery ?? true} disabled={!s} onChange={(on) => p.onSetting('indexOnBattery', on)} />
          </Row>
        </div>
      </Group>
      <Group title="People" note={`Faces are found and grouped on this ${isMac ? 'Mac' : 'PC'}. Nothing about them is ever sent anywhere.`}>
        <div className="list">
          <Row title="Find people" detail="Groups faces into people you can name and search for. Turning it off forgets every face and name.">
            <Switch
              label="Find people"
              checked={s?.people ?? true}
              disabled={!s}
              onChange={(on) => {
                if (!on && !window.confirm('Turn off People? Opal forgets every face it found and every name you gave. Your photos are not touched.')) return
                p.onSetting('people', on)
              }}
            />
          </Row>
        </div>
      </Group>
    </>
  )
}

function ModelsPage(p: Props) {
  const sys = p.system
  if (!sys) return <p className="prefs-note">Loading…</p>
  const total = sys.models.reduce((a, m) => a + m.bytes, 0)
  const suggested = sys.packs.find((k) => k.recommended)
  const custom = sys.customModels
  const unused = sys.packs.filter((k) => !k.active && k.onDisk > 0)
  return (
    <>
      <Group
        title="Search models"
        note={
          p.downloading
            ? 'You can switch once the download finishes or is cancelled.'
            : `${suggested ? `${suggested.name} suits this ${isMac ? 'Mac' : 'PC'} with ${ram(sys.memoryBytes)} of memory. ` : ''}Switching looks at your photos again with the new model; search keeps working meanwhile. Times were measured on an M-series Mac with 16 GB; older computers take longer.`
        }
      >
        <div className="speeds packs" role="radiogroup" aria-label="Search models">
          {sys.packs.map((k) => (
            // While the user's own models are in use no pack is checked; picking one switches back.
            <button key={k.id} role="radio" aria-checked={k.active} className="speed" disabled={p.downloading && !k.active} onClick={() => !k.active && p.onModelPack(k.id)}>
              <b>
                {k.name}
                {k.recommended && <span className="pack-badge">Suggested</span>}
              </b>
              <span>{k.summary}</span>
              <ul className="pack-facts">
                {packFacts(k, p.overview?.images ?? 0).map((f) => (
                  <li key={f}>{f}</li>
                ))}
              </ul>
              <small>{k.downloaded ? `${gb(k.bytes)}, downloaded` : `${gb(k.bytes)} to download`}</small>
            </button>
          ))}
        </div>
      </Group>
      <CustomModels {...p} custom={custom} suggested={suggested?.id ?? 'best'} />
      <Group note="Everything runs on this computer. Your photos and searches never leave it.">
        <div className="list models">
          <Row title="Text recognition" detail="Reads the words in each image">
            <span className="model-meta">
              <b>{sys.ocr}</b>
              <span>{sys.ocr === 'ocrs' ? 'Latin script' : 'Built in'}</span>
            </span>
          </Row>
          {sys.models.map((m) => (
            <Row key={m.repo} title={m.title} detail={m.role}>
              <span className="model-meta" title={m.repo}>
                <b>{m.name}</b>
                <span className={m.ready ? undefined : 'warn'}>{m.ready ? gb(m.bytes) : 'Not downloaded'}</span>
              </span>
            </Row>
          ))}
        </div>
      </Group>
      <Group title="Storage">
        <div className="list">
          <Row title={`${gb(total)} on disk`} detail={<span title={sys.modelsDir}>{sys.modelsDir}</span>}>
            <button className="btn" onClick={() => p.onReveal(sys.modelsDir)}>
              {revealLabel}
            </button>
          </Row>
          {unused.map((k) => (
            <Row key={k.id} title={`${k.name} models`} detail={`${gb(k.onDisk)}, not in use`}>
              <button className="btn" onClick={() => p.onRemovePack(k.id)}>
                Remove
              </button>
            </Row>
          ))}
        </div>
      </Group>
    </>
  )
}

/** Bring your own ONNX models: checked before Opal switches to them. */
function CustomModels(p: Props & { custom: string | null; suggested: string }) {
  const [checking, setChecking] = useState(false)
  const [error, setError] = useState<string | null>(null)
  const choose = () => {
    setError(null)
    setChecking(true)
    p.onCustomModels()
      .catch((e) => setError(String(e)))
      .finally(() => setChecking(false))
  }
  return (
    <Group
      title="Your own models"
      note={
        error ? <span className="warn" role="alert">{error}</span> : 'A folder with opal-models.toml (the format of eval/models.toml) and the ONNX files it names. Opal loads them and checks that they find obvious matches before switching.'
      }
    >
      <div className="list">
        {p.custom ? (
          <Row title="In use" detail={<span title={p.custom}>{p.custom}</span>}>
            <button className="btn" onClick={() => p.onModelPack(p.suggested)}>
              Stop Using
            </button>
          </Row>
        ) : (
          <Row title="Use your own models" detail={checking ? 'Loading and checking the models…' : 'Text and image models in ONNX format'}>
            <button className="btn" disabled={checking || p.downloading} onClick={choose}>
              {checking ? 'Checking…' : 'Choose Folder…'}
            </button>
          </Row>
        )}
      </div>
    </Group>
  )
}

function HelpPage(p: Props) {
  return (
    <>
      <Group>
        <div className="list">
          <Row title="Keyboard shortcuts" detail="Every shortcut, for the library and the viewer.">
            <button className="btn" onClick={p.onShortcuts}>
              Show
            </button>
          </Row>
          <Row title="Copy diagnostics" detail="Version, library counts and recent log lines. No images or text from them.">
            <button className="btn" onClick={p.onCopyDiagnostics}>
              Copy
            </button>
          </Row>
        </div>
      </Group>
      {p.system && <p className="prefs-version">Opal {p.system.version}</p>}
    </>
  )
}
