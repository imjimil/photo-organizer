import { useEffect, useRef, useState, type ReactNode } from 'react'
import { api, isMac, mod, revealLabel, type Backup, type DownloadEvent, type ImportTarget, type IndexSpeed, type Overview, type Settings, type Source, type SystemInfo } from '../api'
import { cloudProvider } from '../lib/cloud'
import { whenLabel } from '../lib/dates'
import { useFocusTrap } from '../lib/focusTrap'
import { indexTime, isHeavy, packFacts } from '../lib/packs'
import { SLIDE_KEY, SLIDE_SECONDS, slidePace } from '../lib/slideshow'
import type { Layout } from '../lib/layout'
import { Segmented } from './Segmented'
import { SizeSlider } from './SizeSlider'
import { Icon, type IconName } from './Icon'

export type Theme = 'system' | 'light' | 'dark'
export type SettingsPage = 'general' | 'library' | 'files' | 'search' | 'performance' | 'about'

interface Props {
  page: SettingsPage
  onPage: (page: SettingsPage) => void
  overview: Overview | null
  sources: Source[]
  theme: Theme
  onTheme: (t: Theme) => void
  features: boolean
  onFeatures: (on: boolean) => void
  layout: Layout
  onLayout: (l: Layout) => void
  zoom: number
  onZoom: (z: number, follow?: boolean) => void
  /** The viewer opens with its details beside the photo. */
  details: boolean
  onDetails: (open: boolean) => void
  settings: Settings | null
  onSetting: <K extends keyof Settings>(key: K, value: Settings[K]) => void
  system: SystemInfo | null
  /** The model download: packs can't be switched while it runs. */
  download: { progress: DownloadEvent | null; running: boolean; error: string | null }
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
  onWelcome: () => void
  onCopyDiagnostics: () => void
  onClose: () => void
}

/** Pages in groups: how Opal looks and holds your photos; what it runs; about it. */
const PAGES: { id: SettingsPage; label: string; icon: IconName; blurb: string; gap?: boolean }[] = [
  { id: 'general', label: 'General', icon: 'gear', blurb: 'How Opal looks and how the library is laid out.' },
  { id: 'library', label: 'Library', icon: 'photos', blurb: 'The folders Opal shows, where imports go, and how far indexing has come.' },
  { id: 'files', label: 'Files & Backups', icon: 'folder', blurb: 'What Opal writes next to your photos, and the copies it keeps of your library.' },
  { id: 'search', label: 'Search & People', icon: 'search', blurb: 'The models that read, look at and group your photos, all on this computer.', gap: true },
  { id: 'performance', label: 'Performance', icon: 'cpu', blurb: 'How hard indexing works, and when.' },
  { id: 'about', label: 'About', icon: 'info', blurb: 'Version, shortcuts and diagnostics.', gap: true },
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
    const key = (e: KeyboardEvent) => e.key === 'Escape' && !box.current?.closest('.leaving') && onClose()
    window.addEventListener('keydown', key)
    return () => window.removeEventListener('keydown', key)
  }, [onClose])

  const current = PAGES.find((x) => x.id === page) ?? PAGES[0]
  return (
    <div className="sheet-backdrop" onMouseDown={(e) => e.target === e.currentTarget && p.onClose()}>
      <div ref={box} className="prefs" role="dialog" aria-modal="true" aria-label="Settings" tabIndex={-1}>
        <nav className="prefs-nav" aria-label="Settings sections">
          {PAGES.map((x) => (
            <div key={x.id}>
              {x.gap && <div className="prefs-gap" />}
              <button className="side-row" aria-current={current.id === x.id} onClick={() => setPage(x.id)}>
                <Icon name={x.icon} />
                <span className="label">{x.label}</span>
              </button>
            </div>
          ))}
        </nav>
        <div className="prefs-body">
          <header>
            <div>
              <h2>{current.label}</h2>
              <p>{current.blurb}</p>
            </div>
            <button className="tb-btn" onClick={p.onClose} aria-label="Close settings" title="Close (Esc)">
              <Icon name="close" />
            </button>
          </header>
          <div className="prefs-scroll" key={current.id}>
            {current.id === 'general' && <GeneralPage {...p} />}
            {current.id === 'library' && <LibraryPage {...p} />}
            {current.id === 'files' && (
              <>
                <SidecarGroup {...p} />
                <BackupsGroup />
              </>
            )}
            {current.id === 'search' && (
              <>
                <PeopleGroup {...p} />
                <ModelsPage {...p} />
              </>
            )}
            {current.id === 'performance' && <PerformancePage {...p} />}
            {current.id === 'about' && <AboutPage {...p} />}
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

      <ImportsGroup />
      <Group title="Index" note={running ? 'Indexing runs in the background at low priority. Browsing never waits for it.' : undefined}>
        <div className="list">
          <Row title="Photos and videos" detail={`${n(o?.images)} in your folders`} />
          <Progress label="Words read" done={o?.read ?? 0} total={o?.images ?? 0} />
          <Progress label="Photos looked at" done={o?.seen ?? 0} total={o?.images ?? 0} />
          <Row title="Need attention" detail={o && o.failed > 0 ? `${n(o.failed)} ${o.failed === 1 ? 'file' : 'files'} couldn’t be read` : 'Every file could be read'}>
            {o && o.failed > 0 && (
              <button className="btn" onClick={p.onAttention}>
                Review…
              </button>
            )}
          </Row>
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
    </>
  )
}

/** A step of indexing: how far it has come, as a bar. */
function Progress({ label, done, total }: { label: string; done: number; total: number }) {
  const share = total ? Math.min(1, done / total) : 1
  return (
    <div className="list-row progress-row">
      <div className="main">
        <div>{label}</div>
        <div className="detail">{share === 1 ? `All ${n(total)}` : `${n(done)} of ${n(total)}`}</div>
      </div>
      <span className={share === 1 ? 'meter-bar full' : 'meter-bar'} role="progressbar" aria-label={label} aria-valuenow={Math.round(share * 100)} aria-valuemin={0} aria-valuemax={100}>
        <i style={{ width: `${share * 100}%` }} />
      </span>
      <span className="meter-pct">{share === 1 ? <Icon name="check" /> : `${Math.floor(share * 100)}%`}</span>
    </div>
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

const SIZES = ['Smallest', 'Small', 'Medium', 'Large', 'Largest']

function GeneralPage(p: Props) {
  const [pace, setPace] = useState(slidePace)
  return (
    <>
      <Group title="Appearance">
        <div className="themes" role="radiogroup" aria-label="Appearance">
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
      <Group title="Library" note="Also in View Options and the View menu: a change in one place shows in the other.">
        <div className="list">
          <Row title="Layout">
            <Segmented label="Layout" value={p.layout} onChange={p.onLayout} choices={[['justified', 'Justified'], ['square', 'Square'], ['list', 'List']] as const} />
          </Row>
          <Row title="Photo size" detail={SIZES[Math.round(p.zoom)]}>
            <SizeSlider zoom={p.zoom} onZoom={p.onZoom} />
          </Row>
          <Row title="Feature some photos larger" detail="Favorites, and every so often another photo, take a bigger spot in the grid.">
            <Switch label="Feature some photos larger" checked={p.features} onChange={p.onFeatures} />
          </Row>
          <Row title="Stack bursts" detail="Shots from one camera a moment apart that look alike show as one photo: your Pick, else the sharpest.">
            <Switch label="Stack bursts" checked={p.settings?.stackBursts ?? true} disabled={!p.settings} onChange={(v) => p.onSetting('stackBursts', v)} />
          </Row>
        </div>
      </Group>
      <Group title="Viewer">
        <div className="list">
          <Row title="Show details beside photos" detail={`Text, rating, tags and facts beside the photo. ${mod}I shows or hides them.`}>
            <Switch label="Show details beside photos" checked={p.details} onChange={p.onDetails} />
          </Row>
          <Row title="Slideshow" detail="How long each photo stays.">
            <Segmented
              label="Time per photo"
              value={pace}
              onChange={(v) => {
                setPace(v)
                localStorage.setItem(SLIDE_KEY, String(v))
              }}
              choices={SLIDE_SECONDS.map((v) => [v, `${v} s`] as const)}
            />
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
    </>
  )
}

function PeopleGroup(p: Props) {
  const s = p.settings
  return (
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
  )
}

function ModelsPage(p: Props) {
  /** The card clicked but not switched to yet: what it means shows under the cards first. */
  const [picked, setPicked] = useState<string | null>(null)
  const sys = p.system
  if (!sys) return <p className="prefs-note">Loading…</p>
  const total = sys.models.reduce((a, m) => a + m.bytes, 0)
  const suggested = sys.packs.find((k) => k.recommended)
  const custom = sys.customModels
  const unused = sys.packs.filter((k) => !k.active && !k.switching && k.onDisk > 0)
  const next = sys.packs.find((k) => k.switching)
  const pick = sys.packs.find((k) => k.id === picked && !k.active && !k.switching)
  const chosen = pick ?? next
  return (
    <>
      <Group
        title="Search models"
        note={`${suggested ? `${suggested.name} suits this ${isMac ? 'Mac' : 'PC'} with ${ram(sys.memoryBytes)} of memory. ` : ''}Measured on an M-series Mac with 16 GB; older computers take longer.`}
      >
        <div className="speeds packs" role="radiogroup" aria-label="Search models">
          {sys.packs.map((k) => (
            // While the user's own models are in use no pack is checked; picking one switches back.
            <button key={k.id} role="radio" aria-checked={chosen ? k === chosen : k.active} className="speed" disabled={p.download.running && !k.active && !k.switching} onClick={() => setPicked(k.id)}>
              <b>
                {k.name}
                {k.active ? <span className="pack-badge on">In use</span> : k.recommended ? <span className="pack-badge">Suggested</span> : null}
              </b>
              <span>{k.summary}</span>
              <dl className="pack-facts">
                {packFacts(k, p.overview?.images ?? 0).map(([label, value]) => (
                  <div key={label}>
                    <dt>{label}</dt>
                    <dd>{value}</dd>
                  </div>
                ))}
              </dl>
            </button>
          ))}
        </div>
        {pick ? (
          <SwitchAsk {...p} sys={sys} to={pick} onCancel={() => setPicked(null)} onSwitch={() => (setPicked(null), p.onModelPack(pick.id))} />
        ) : (
          next && <Switching {...p} sys={sys} to={next} />
        )}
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

type Pack = SystemInfo['packs'][number]
const machine = isMac ? 'Mac' : 'PC'

/** What switching to a pack costs on this computer, before anything downloads. */
function SwitchAsk(p: Props & { sys: SystemInfo; to: Pack; onCancel: () => void; onSwitch: () => void }) {
  const { sys, to } = p
  const now = sys.packs.find((k) => k.active)
  const photos = p.overview?.images ?? 0
  // Room for the files and a little to spare: a full disk stops more than Opal.
  const full = sys.freeBytes !== null && to.toDownload > 0 && sys.freeBytes < to.toDownload + 1e9
  const heavy = isHeavy(to, sys.memoryBytes)
  return (
    <div className="list pack-ask" role="group" aria-label={`Switch to ${to.name}`}>
      {to.toDownload > 0 && (
        <Row
          title={`Downloads ${gb(to.toDownload)}`}
          detail={sys.freeBytes === null ? 'Once, then it works offline.' : full ? <span className="warn">Only {gb(sys.freeBytes)} is free on this {machine}. Free up some space first.</span> : `${gb(sys.freeBytes)} is free on this ${machine}.`}
        />
      )}
      {photos > 0 && (
        <Row
          title={`Looks at your ${n(photos)} ${photos === 1 ? 'photo' : 'photos'} again: ${indexTime(photos, to.photosPerMin)}`}
          detail={`In the background; you can pause it. ${now ? `Search keeps using ${now.name} until it’s done.` : 'Search finds more as it goes.'}`}
        />
      )}
      <Row
        title={`Uses up to ${to.peakGb.toFixed(1)} GB of this ${machine}’s ${ram(sys.memoryBytes)} of memory while indexing`}
        detail={heavy ? <span className="warn">That’s a lot for this {machine}: other apps may slow down until it’s done.</span> : 'Less once it’s done, and none when you haven’t searched for a while.'}
      />
      <div className="list-row pack-ask-end">
        <span className="detail">{now && photos > 0 ? `Going back to ${now.name} later looks at your photos again.` : ''}</span>
        <button className="btn" onClick={p.onCancel}>
          Cancel
        </button>
        <button className="btn primary" disabled={full} onClick={p.onSwitch}>
          {to.toDownload > 0 ? 'Download and Switch' : 'Switch'}
        </button>
      </div>
    </div>
  )
}

/** A switch under way: downloading, then looking at the photos, with a way out that loses nothing. */
function Switching(p: Props & { sys: SystemInfo; to: Pack }) {
  const { sys, to } = p
  const now = sys.packs.find((k) => k.active)
  const s = p.overview?.status
  const photos = p.overview?.images ?? 0
  const looking = s?.running && s.phase === 'switching'
  const stopped = !p.download.running && to.toDownload > 0 && !looking
  const d = p.download.progress
  const share = p.download.running ? (d?.total ? d.done / d.total : 0) : looking && photos > 0 ? Math.max(0, photos - (s.total - s.done)) / photos : 0
  const detail = p.download.running
    ? `Downloading ${gb(d?.done ?? 0)} of ${gb(d?.total || to.toDownload)}`
    : stopped
      ? (p.download.error ?? 'The download stopped. It goes on where it was.')
      : looking
        ? (s.paused ?? `Looking at your photos, ${Math.floor(share * 100)}%`)
        : s?.running
          ? 'Starts once your new photos are indexed.'
          : 'Paused. It goes on where it was.'
  return (
    <div className="list pack-ask" aria-live="polite">
      <Row title={`Switching to ${to.name}`} detail={<span className={stopped && p.download.error ? 'warn' : undefined}>{detail}</span>}>
        {(p.download.running || looking) && (
          <span className="meter-bar" aria-hidden>
            <i style={{ width: `${Math.max(2, share * 100)}%` }} />
          </span>
        )}
        {(stopped || (!p.download.running && !s?.running)) && (
          <button className="btn" onClick={() => (stopped ? p.onModelPack(to.id) : p.onResume())}>
            Resume
          </button>
        )}
        <button className="btn" onClick={() => p.onModelPack(now?.id ?? to.id)}>
          Stop
        </button>
      </Row>
    </div>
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
            <button className="btn" disabled={checking || p.download.running} onClick={choose}>
              {checking ? 'Checking…' : 'Choose Folder…'}
            </button>
          </Row>
        )}
      </div>
    </Group>
  )
}

function AboutPage(p: Props) {
  return (
    <>
      <div className="prefs-about">
        <img src="favicon.svg" alt="" width={56} height={56} />
        <div>
          <b>Opal</b>
          {p.system && <span className="version">Version {p.system.version}</span>}
          <span>A private photo library. Your photos, searches and faces never leave this {isMac ? 'Mac' : 'PC'}.</span>
        </div>
      </div>
      <Group>
        <div className="list">
          <Row title="Keyboard shortcuts" detail="Every shortcut, for the library and the viewer.">
            <button className="btn" onClick={p.onShortcuts}>
              Show
            </button>
          </Row>
          <Row title="Welcome to Opal" detail="What Opal does, in four lines, as on the first day.">
            <button className="btn" onClick={p.onWelcome}>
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
    </>
  )
}
