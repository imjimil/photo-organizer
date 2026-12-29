import { expandBurst, type OpenBurst } from './lib/bursts'
import { useCallback, useEffect, useLayoutEffect, useMemo, useRef, useState, type CSSProperties, type MouseEvent, type PointerEvent as ReactPointerEvent } from 'react'
import { flushSync } from 'react-dom'
import { api, fullPath, isMac, revealLabel, type SuggestedFolder, type Phone, type ImportBatch, type ImportFrom, type ImportReport, type Album, type Card, type Chapter, type ExportOptions, type City, type MediaType, type Memory, type Person, type PhotoTheme, type DownloadEvent, type DupGroup, type Failure, type ModelStatus, type IndexStatus, type Overview, type SearchResult, type Settings, type SmartAlbum, type Sort, type Source, type SystemInfo, type View } from './api'
import { timeLeft } from './lib/eta'
import { Grid } from './components/Grid'
import { Palette, type Command } from './components/Palette'
import { Scrubber } from './components/Scrubber'
import { Icon, type IconName } from './components/Icon'
import { Menu, type MenuEntry } from './components/Menu'
import { SettingsSheet, type SettingsPage, type Theme } from './components/SettingsSheet'
import { Sidebar, type Pinned } from './components/Sidebar'
import { Toolbar } from './components/Toolbar'
import { TitleBar } from './components/TitleBar'
import { WindowControls } from './components/WindowControls'
import { SearchField } from './components/SearchField'
import { Viewer } from './components/Viewer'
import { Exit } from './components/Exit'
import { ExportSheet } from './components/ExportSheet'
import { ImportSheet } from './components/ImportSheet'
import { GooglePhotosSheet } from './components/GooglePhotosSheet'
import { importedOn } from './lib/importCopy'
import { Slideshow } from './components/Slideshow'
import { Compare } from './components/Compare'
import { DateSheet, PlaceSheet } from './components/AdjustSheets'
import { PrintSheet } from './components/PrintSheet'
import { shareTip } from './lib/exporting'
import { Welcome } from './components/Welcome'
import { Setup } from './components/Setup'
import { WelcomeSheet } from './components/WelcomeSheet'
import { memoryDates } from './lib/memories'
import { placeQuery } from './lib/places'
import { namedLike, personQuery } from './lib/people'
import { AttentionSheet } from './components/AttentionSheet'
import { ShortcutsSheet } from './components/ShortcutsSheet'
import { KEY_COMMANDS, keyLabel, SHORTCUTS, type MenuId } from './lib/shortcuts'
import { copyImage, copyText } from './lib/clipboard'
import { byDateDesc, dateOf, monthKey } from './lib/dates'
import { markFor, starsLabel, type Flag, type Mark } from './lib/marks'
import { splitTags, tagQuery } from './lib/tags'
import { MEDIA } from './lib/media'
import { type Month } from './lib/timeline'
import { pictureRect, type Layout } from './lib/layout'
import { LEVELS, type Level } from './lib/chapters'
import { offsetOf } from './lib/photoWindow'
import { chapterAt, pressedAt, showChapter, stage, stopZoom, type Point } from './lib/stage'
import { readPins, savePins, togglePin, type Pin } from './lib/pins'
import { CollectionPage, type CollectionKind } from './components/CollectionPage'
import { Collections } from './components/Collections'
import { Filters } from './components/Filters'
import { filtersIn } from './lib/filters'
import { IMPORT_ICON } from './lib/importCopy'
import { indexState } from './lib/indexState'
import { Months, Years } from './components/Chapters'
import { Segmented } from './components/Segmented'
import { remember } from './lib/recent'
import { PAGE, usePhotos } from './lib/usePhotos'
import { resultsShown } from './lib/results'
import { rangeSelect, selectionAfterRefresh, toggle } from './lib/selection'
import { termsOf } from './lib/text'
import { clampZoom, DEFAULT_ZOOM, rowHeightOf, stepZoom } from './lib/zoom'
import { forgetFeelings } from './lib/feelings'
import { createUndo, groupIds, type UndoEntry } from './lib/undo'
import { inTauri } from './lib/platform'
import { cssMs } from './lib/motion'


/** "1 item", "1,204 items" ("400+ items" while more may load). */
const count = (n: number, plus = false) => `${n.toLocaleString()}${plus ? '+' : ''} ${n === 1 ? 'item' : 'items'}`

/** Photos shown in place of the view: alike ones, a memory, or someone unnamed (`person`). */
interface Similar {
  cards: Card[]
  title?: string
  subtitle?: string
  person?: number
  theme?: string
}
/** Somewhere Back returns to. */
interface Stop {
  view: View
  query: string
  similarTo: Similar | null
  result: SearchResult | null
  top: number
}

/** Views that show something other than a grid of photos. */
const PAGES = new Set<View['kind']>(['collections', 'memories', 'themes', 'people', 'places', 'duplicates'])
const NAMES: Partial<Record<View['kind'], string>> = { all: 'Library', favorites: 'Favorites', recent: 'Recently Added', collections: 'Collections', duplicates: 'Duplicates', hidden: 'Hidden', places: 'Places', memories: 'Memories', themes: 'Themes', people: 'People' }

/** Sidebar width bounds; dragging below SIDEBAR_SNAP collapses it (Finder, Photos). */
const SIDEBAR_MIN = 190
const SIDEBAR_MAX = 340
const SIDEBAR_DEFAULT = 236
const SIDEBAR_SNAP = 150
const clampSide = (w: number) => Math.max(SIDEBAR_MIN, Math.min(SIDEBAR_MAX, Math.round(w)))
const dayRange = new Intl.DateTimeFormat(undefined, { month: 'short', day: 'numeric', year: 'numeric' })

const IDLE: IndexStatus = { running: false, phase: 'idle', done: 0, total: 0, error: null, paused: null }

const stored = <T,>(key: string, fallback: T): T => {
  try {
    const v = localStorage.getItem(key)
    return v === null ? fallback : (JSON.parse(v) as T)
  } catch {
    return fallback
  }
}
const store = (key: string, v: unknown) => {
  try {
    localStorage.setItem(key, JSON.stringify(v))
  } catch {
    /* per-device preference only */
  }
}

/** Google Photos album titles already offered as albums (asked once each). */
const TAKEOUT_ASKED = 'opal.takeout.asked'

export default function App() {
  const [view, setView] = useState<View>({ kind: 'all' })
  const photos = usePhotos()
  const { cards, more, start, breaks, edit: editCards } = photos
  const { open: openPhotos, refresh: refreshPhotos, clear: clearPhotos } = photos
  const [query, setQuery] = useState('')
  const [result, setResult] = useState<SearchResult | null>(null)
  /** Searches on their way, also those a newer one has replaced: each takes itself off when it ends. */
  const [pending, setPending] = useState(0)
  const busy = pending > 0
  const [searchError, setSearchError] = useState<string | null>(null)
  const [selection, setSelection] = useState<Set<number>>(new Set())
  const [anchor, setAnchor] = useState<number | null>(null)
  const [zoom, setZoomState] = useState(() => clampZoom(stored('opal.zoom', DEFAULT_ZOOM)))
  const [following, setFollowing] = useState(false)
  const [viewer, setViewer] = useState<{ id: number; index: number; origin: DOMRect } | null>(null)
  // The viewer opens on the photo alone; the details panel is one click (or ⌘I) away and remembered.
  const [infoOpen, setInfoOpen] = useState(() => stored('opal.details', false))
  const [features, setFeatures] = useState(() => stored('opal.features', true))
  const [layout, setLayoutState] = useState<Layout>(() => stored('opal.layout', 'justified'))
  const [albums, setAlbums] = useState<Album[]>([])
  const [sources, setSources] = useState<Source[] | null>(null)
  const [overview, setOverview] = useState<Overview | null>(null)
  const [status, setStatus] = useState<IndexStatus>(IDLE)
  // When the current indexing phase started (and how far it was), for an honest time left.
  /** Whether the last status was a switch to other models under way. */
  const switching = useRef(false)
  const phaseMark = useRef<{ phase: string; t: number; done: number } | null>(null)
  const [eta, setEta] = useState<string | null>(null)
  const [menu, setMenu] = useState<{ x: number; y: number; entries: MenuEntry[] } | null>(null)
  const [renaming, setRenaming] = useState<number | 'new' | null>(null)
  const [smartAlbums, setSmartAlbums] = useState<SmartAlbum[]>([])
  const [tags, setTags] = useState<[string, number][]>([])
  const [media, setMedia] = useState<[MediaType, number][]>([])
  /** The selection bar's tag field is open. */
  const [tagging, setTagging] = useState(false)
  const [renamingSmart, setRenamingSmart] = useState<number | null>(null)
  const [renamingImport, setRenamingImport] = useState<number | null>(null)
  const [settings, setSettings] = useState(false)
  const [googlePhotos, setGooglePhotos] = useState(false)
  const [settingsPage, setSettingsPage] = useState<SettingsPage>('general')
  const [theme, setTheme] = useState<Theme>(() => stored('opal.theme', 'system'))
  const [dropping, setDropping] = useState(false)
  const [toastMsg, setToastMsg] = useState<string | null>(null)
  /** The toast's button (Undo after a change to several items; Show after an export). */
  const [toastAction, setToastAction] = useState<{ label: string; run: () => void } | null>(null)
  /** The photos the Export sheet is open for. */
  const [exportFor, setExportFor] = useState<Card[] | null>(null)
  const [exporting, setExporting] = useState<[number, number] | null>(null)
  /** The slideshow running: its photos and where it started. */
  const [slideshow, setSlideshow] = useState<{ cards: Card[]; start: number } | null>(null)
  /** Photos side by side in Compare (2 to 4). */
  const [comparing, setComparing] = useState<Card[] | null>(null)
  /** Photos in the print sheet. */
  const [printFor, setPrintFor] = useState<Card[] | null>(null)
  const [dateFor, setDateFor] = useState<Card[] | null>(null)
  const [placeFor, setPlaceFor] = useState<Card[] | null>(null)
  const undo = useMemo(() => createUndo(), [])
  /** Goes up after each undo or redo, so open views read what they show again. */
  const [rev, setRev] = useState(0)
  /** The import running now: `[done, total]` (total 0 while the source is being listed). */
  const [importing, setImporting] = useState<[number, number] | null>(null)
  /** The Import sheet: what's about to be imported. */
  const [importAsk, setImportAsk] = useState<{ from: ImportFrom; name: string; icon: IconName; run: () => Promise<ImportReport> } | null>(null)
  const [importBatches, setImportBatches] = useState<ImportBatch[]>([])
  const [scrolled, setScrolled] = useState(false)
  const [side, setSide] = useState(() => ({ open: stored('opal.sidebar.open', true), width: clampSide(stored('opal.sidebar.width', SIDEBAR_DEFAULT)) }))
  const [resizing, setResizing] = useState(false)
  /** Set while the sidebar slides: how much wider the photos will be. */
  const [slide, setSlide] = useState<{ by: number } | null>(null)
  /** Indices of the first and last quotes on screen, for the "dates in view" subtitle. */
  const [inView, setInView] = useState<[number, number] | null>(null)
  /** Items per month for the timeline scrubber (library and folders in date order). */
  const [months, setMonths] = useState<Month[]>([])
  const [scrollTo, setScrollTo] = useState<{ index: number; seq: number; down?: number } | undefined>(undefined)
  const topbar = useRef<HTMLDivElement>(null)
  /** Years, Months or every photo; kept while a search is open over it. */
  const [level, setLevel] = useState<Level>('all')
  const [chapters, setChapters] = useState<Chapter[] | null>(null)
  const [topH, setTopH] = useState(52)
  const [shortcuts, setShortcuts] = useState(false)
  /** The welcome sheet: shown on first run (no folders, never continued), or from Help. */
  const [welcomed, setWelcomed] = useState(() => localStorage.getItem('opal.welcomed') !== null)
  const [welcomeAgain, setWelcomeAgain] = useState(false)
  const [palette, setPalette] = useState(false)
  const [attention, setAttention] = useState<Failure[] | null | false>(false)
  const [prefs, setPrefs] = useState<Settings | null>(null)
  const [system, setSystem] = useState<SystemInfo | null>(null)
  const [sort, setSort] = useState<Sort>({ kind: 'newest' })
  /** Groups, null while computing, or an error message. */
  const [dupes, setDupes] = useState<DupGroup[] | string | null>(null)
  /** The Places view's cities, or why they couldn't be read. */
  const [places, setPlaces] = useState<City[] | string | null>(null)
  const [memories, setMemories] = useState<Memory[] | string | null>(null)
  const [themes, setThemes] = useState<PhotoTheme[] | string | null>(null)
  const [people, setPeople] = useState<Person[] | string | null>(null)
  /** A set of photos shown in place of the view: similar to one photo, or a memory (with its own title). */
  const [similarTo, setSimilarTo] = useState<Similar | null>(null)
  const [models, setModels] = useState<ModelStatus | null>(null)
  const [download, setDownload] = useState<{ progress: DownloadEvent | null; running: boolean; error: string | null }>({
    progress: null,
    running: false,
    error: null,
  })
  const searchRef = useRef<HTMLInputElement>(null)
  const scroller = useRef<HTMLDivElement>(null)
  const seq = useRef(0)

  const searching = query.trim() !== ''
  /** The smart album whose search is showing (its query, exactly). */
  const openSmart = searching ? (smartAlbums.find((a) => a.query === query.trim()) ?? null) : null
  /** The tag whose photos are showing (its query, exactly). */
  const openTagged = searching ? (tags.find(([t]) => tagQuery(t) === query.trim())?.[0] ?? null) : null
  const grouped = !searching && !similarTo && sort.kind === 'newest' && (view.kind === 'all' || view.kind === 'folder' || view.kind === 'recent')
  const [openBurst, setOpenBurst] = useState<OpenBurst | null>(null)
  /** Folders that likely hold photos, offered on the first-run screen. */
  const [suggested, setSuggested] = useState<SuggestedFolder[]>([])
  /** The weaker matches of this search were asked for. */
  const [weakerToo, setWeakerToo] = useState(false)
  const found = useMemo(() => (result ? resultsShown(result, weakerToo) : null), [result, weakerToo])
  const shown = useMemo(
    () => expandBurst(similarTo ? similarTo.cards : searching && found ? found.cards : grouped ? byDateDesc(cards) : cards, openBurst),
    [similarTo, searching, found, grouped, cards, openBurst],
  )

  /** Where the photo open in the viewer is now: the list moves under it. One that has left gives way to the next. */
  const viewing = useMemo(() => {
    if (!viewer) return -1
    const now = shown[viewer.index]?.id === viewer.id ? viewer.index : shown.findIndex((c) => c.id === viewer.id)
    return now >= 0 ? now : Math.min(viewer.index, shown.length - 1)
  }, [viewer, shown])
  const viewed: Card | undefined = shown[viewing]

  // The sidebar and the photos move together: the grid takes its final width at once and its tiles glide there.
  const settle = useRef(0)
  const toggleSidebar = useCallback(() => {
    const open = !side.open
    store('opal.sidebar.open', open)
    setSide((s) => ({ ...s, open }))
    setSlide({ by: (open ? -1 : 1) * (side.width - (isMac ? 0 : 48)) })
    window.clearTimeout(settle.current)
    settle.current = window.setTimeout(() => {
      setSlide(null)
    }, cssMs('--t-smooth', 580) + 50)
  }, [side])

  /** Drag the sidebar's edge to resize it; drag far enough left and it tucks away. Double-click resets. */
  const resizeSidebar = (e: ReactPointerEvent<HTMLDivElement>) => {
    if (e.button !== 0) return
    const el = e.currentTarget
    el.setPointerCapture(e.pointerId)
    const x0 = e.clientX
    const w0 = side.open ? side.width : 0
    setResizing(true)
    let last = side
    const move = (ev: PointerEvent) => {
      const w = w0 + ev.clientX - x0
      last = w < SIDEBAR_SNAP ? { ...side, open: false } : { open: true, width: clampSide(w) }
      setSide(last)
    }
    const up = () => {
      setResizing(false)
      store('opal.sidebar.open', last.open)
      store('opal.sidebar.width', last.width)
      el.removeEventListener('pointermove', move)
      el.removeEventListener('pointerup', up)
      el.removeEventListener('pointercancel', up)
    }
    el.addEventListener('pointermove', move)
    el.addEventListener('pointerup', up)
    el.addEventListener('pointercancel', up)
  }

  // The toolbar floats over the grid; the grid starts below it and scrolls underneath.
  useLayoutEffect(() => {
    const el = topbar.current
    if (!el) return
    const ro = new ResizeObserver(() => setTopH(el.offsetHeight))
    ro.observe(el)
    return () => ro.disconnect()
  }, [])

  /** The timer of the toast showing: a new one starts its own, or saying the same thing twice would cut it short. */
  const toastEnds = useRef(0)
  const toast = useCallback((msg: string, ms = 2000, action: { label: string; run: () => void } | null = null) => {
    setToastMsg(msg)
    setToastAction(action)
    window.clearTimeout(toastEnds.current)
    toastEnds.current = window.setTimeout(() => setToastMsg(null), ms)
  }, [])
  const toggleBurst = useCallback(
    (c: Card) => {
      if (openBurst?.id === c.id) return setOpenBurst(null)
      api.burstMembers(c.id).then(
        (members) => setOpenBurst(members.length > 1 ? { id: c.id, members } : null),
        (e) => toast(String(e)),
      )
    },
    [openBurst, toast],
  )
  const copyDiagnostics = useCallback(
    () =>
      api
        .diagnostics()
        .then((t) => navigator.clipboard.writeText(t))
        .then(() => toast('Diagnostics copied'), (e) => toast(String(e))),
    [toast],
  )
  // GitHub builds: a newer Opal downloaded quietly waits for a restart at the foot of the sidebar.
  const [update, setUpdate] = useState<string | null>(null)
  useEffect(() => {
    api.updateReady().then(setUpdate, () => {})
    return api.onUpdateReady(setUpdate)
  }, [])
  // After a crash: one quiet message with the report a click away, shown once. Nothing is sent anywhere.
  useEffect(() => {
    api.crashNotice().then((line) => {
      if (!line) return
      const forget = () => void api.forgetCrash().catch(() => {})
      toast('Opal quit unexpectedly last time.', 12000, { label: 'Copy Report', run: () => void copyDiagnostics().finally(forget) })
      window.setTimeout(forget, 13000)
    }, () => {})
  }, [toast, copyDiagnostics])
  const openAttention = useCallback(() => {
    setAttention(null)
    api.failures().then(setAttention, (e) => toast(String(e)))
  }, [toast])

  // The Edit menu says what Undo and Redo would act on.
  useEffect(
    () =>
      undo.subscribe(() => {
        const { undo: u, redo: r } = undo.peek()
        api.setEditLabels(u ?? null, r ?? null).catch(() => {})
      }),
    [undo],
  )

  // What happened to the library as Opal opened (a restore, a recovery), said once.
  useEffect(() => {
    api.startupNotice().then((n) => {
      if (!n) return
      const day = new Date(n.takenAt * 1000).toLocaleDateString(undefined, { month: 'short', day: 'numeric' })
      const msg =
        n.kind === 'restored'
          ? `Restored your library from ${day}`
          : n.kind === 'recovered'
            ? `Opal’s library file was damaged, so it opened your backup from ${day}`
            : 'Opal couldn’t restore that backup. Your library is as it was.'
      toast(msg, 6000)
    }, () => {})
  }, [toast])

  // ---------- data ----------

  const refreshMeta = useCallback(async () => {
    const [s, o, a, sm, t, m] = await Promise.all([api.sources(), api.overview(), api.albums(), api.smartAlbums(), api.allTags(), api.mediaTypes()])
    setTags(t)
    setMedia(m)
    setSources(s)
    setOverview(o)
    setStatus(o.status)
    setAlbums(a)
    setSmartAlbums(sm)
    api.themes().then(setThemes, (e) => setThemes(String(e)))
  }, [])

  /** After a scan finds Google Photos albums in a Takeout folder, offers once to make them albums here. */
  const takeoutChecked = useRef(false)
  const offerTakeoutAlbums = useCallback(async () => {
    const asked = new Set<string>(JSON.parse(localStorage.getItem(TAKEOUT_ASKED) ?? '[]'))
    const found = (await api.takeoutAlbums().catch(() => [])).filter((a) => !asked.has(a.title))
    if (!found.length) return
    localStorage.setItem(TAKEOUT_ASKED, JSON.stringify([...asked, ...found.map((a) => a.title)]))
    const titles = found.map((a) => a.title)
    toast(found.length === 1 ? `Make an album “${titles[0]}” from your Google Photos album?` : `Make ${found.length} albums from your Google Photos albums?`, 12000, {
      label: found.length === 1 ? 'Make Album' : 'Make Albums',
      run: async () => {
        const made = await api.makeTakeoutAlbums(titles).catch((e) => (toast(String(e)), 0))
        if (made) {
          await refreshMeta()
          toast(made === 1 ? 'Made 1 album' : `Made ${made} albums`)
        }
      },
    })
  }, [toast, refreshMeta])


  const viewRef = useRef(view)
  useEffect(() => {
    viewRef.current = view
  }, [view])

  /** A few of the photos a refresh must not move; none at the top, where new ones should show. */
  const onScreen = useRef<() => number[]>(() => [])

  /** Reads a view from its start; `again` reads in place what it already shows. */
  const load = useCallback(async (v: View, order: Sort, again = false) => {
    const read = async <T,>(kind: View['kind'], get: () => Promise<T[]>, set: (list: T[] | string) => void) => {
      const list = await get().catch((e) => String(e))
      if (viewRef.current.kind !== kind) return // the user moved on
      clearPhotos()
      set(list)
    }
    switch (v.kind) {
      case 'memories':
        return read(v.kind, api.memories, setMemories)
      case 'themes':
        return read(v.kind, api.themes, setThemes)
      case 'people':
        return read(v.kind, api.people, setPeople)
      case 'places':
        return read(v.kind, api.places, setPlaces)
      case 'duplicates':
        return read(v.kind, api.duplicates, setDupes)
      case 'collections':
        await Promise.all([read(v.kind, api.memories, setMemories), read(v.kind, api.people, setPeople), read(v.kind, api.places, setPlaces), read(v.kind, api.themes, setThemes)])
        return
    }
    await (again ? refreshPhotos(v, order, onScreen.current()) : openPhotos(v, order))
  }, [clearPhotos, openPhotos, refreshPhotos])

  useEffect(() => {
    // Both only set state after awaiting the backend.
    // eslint-disable-next-line react-hooks/set-state-in-effect
    refreshMeta().then(() => api.startIndex())
    api.modelStatus().then(setModels)
    const offDownload = api.onModelDownload((e) => {
      if (!e.finished) return setDownload({ progress: e, running: true, error: null })
      const failed = e.error && e.error !== 'cancelled' ? e.error : null
      setDownload((d) => ({ ...d, running: false, error: failed }))
      api.modelStatus().then(setModels)
      api.systemInfo().then(setSystem, () => {})
    })
    const offStatus = api.onIndexStatus((s) => {
      setStatus(s)
      if (switching.current && s.phase !== 'switching') {
        // The new models may have taken over, or the switch was paused: Settings and the toast say which.
        api.systemInfo().then((sys) => {
          setSystem(sys)
          const now = sys.packs.find((k) => k.active)
          if (now && !sys.packs.some((k) => k.switching)) toast(`Now searching with ${now.name}`)
        }, () => {})
      }
      switching.current = s.phase === 'switching'
      const m = phaseMark.current
      const now = { t: Date.now(), done: s.done }
      if (!s.running || s.paused || !m || m.phase !== s.phase || s.done < m.done) {
        phaseMark.current = s.running && !s.paused ? { phase: s.phase, ...now } : null
        setEta(null)
      } else setEta(timeLeft(m, now, s.total))
      if (!s.running) {
        forgetFeelings()
        refreshMeta()
        // An import's photos are counted once the scan has reached them.
        api.imports().then(setImportBatches, () => {})
        // Looking for Takeout albums walks every folder: once a session, and after a folder is added or imported into.
        if (!takeoutChecked.current) {
          takeoutChecked.current = true
          void offerTakeoutAlbums()
        }
      }
    })
    return () => {
      offDownload()
      offStatus()
    }
  }, [refreshMeta, offerTakeoutAlbums, toast])

  const startDownload = useCallback(() => {
    setDownload((d) => ({ ...d, running: true, error: null }))
    api.downloadModels().catch((err) => setDownload((d) => ({ ...d, running: false, error: String(err) })))
  }, [])

  useEffect(() => {
    void load(view, sort)
    scroller.current?.scrollTo({ top: 0 })
  }, [view, sort, load])

  // New images appear while indexing.
  const photoGrid = !searching && !viewer && !PAGES.has(view.kind)
  const live = useRef(photoGrid)
  useEffect(() => {
    live.current = photoGrid
  }, [photoGrid])
  const empty = photoGrid && cards.length === 0
  useEffect(() => {
    if (!status.running) return
    const tick = () => {
      api.overview().then(setOverview, () => {})
      if (live.current) void load(view, sort, true)
    }
    // At once when indexing starts or changes phase (a scan just finished), then often while nothing is on screen yet.
    tick()
    const t = window.setInterval(tick, empty ? 1500 : 10_000)
    return () => window.clearInterval(t)
  }, [status.running, status.phase, empty, view, sort, load])

  // ---------- timeline scrubber ----------
  const dated = grouped && (view.kind === 'all' || view.kind === 'folder')
  useEffect(() => {
    if (!dated) return
    let live = true
    api.months(view).then((m) => live && setMonths(m), () => live && setMonths([]))
    return () => {
      live = false
    }
  }, [dated, view, overview])
  const timeline = dated && months.length > 1
  /** The grid shows this view's photos, not a search or a set. */
  const ownPhotos = !searching && !similarTo
  const monthTotal = useMemo(() => months.reduce((n, [, c]) => n + c, 0), [months])

  /** Where a month starts in what is loaded, or -1. */
  const loadedAt = (month: string) => {
    const at = offsetOf(months, month)
    return at >= start && at < start + cards.length ? shown.findIndex((c) => monthKey(dateOf(c)) <= month) : -1
  }

  // A jump scrolls to its month, or opens the library there. While the rail is dragged only the latest month counts.
  const jump = useRef<{ next: string | null; running: boolean }>({ next: null, running: false })
  const jumpTo = async (month: string) => {
    jump.current.next = month
    if (jump.current.running) return
    jump.current.running = true
    let moved = false // after the first page, what this render knows of the window is out of date
    try {
      while (jump.current.next) {
        const to = jump.current.next
        jump.current.next = null
        const here: number = moved ? -1 : loadedAt(to)
        if (here < 0 && !(await openPhotos(view, sort, offsetOf(months, to)))) break // another view was opened meanwhile
        setScrollTo((s) => ({ index: Math.max(0, here), seq: (s?.seq ?? 0) + 1 }))
        moved ||= here < 0
        if (moved && jump.current.next) await new Promise(requestAnimationFrame) // let it show before the next
      }
    } finally {
      jump.current.running = false
    }
  }

  // ---------- years, months, all ----------
  const at: Level = timeline && ownPhotos ? level : 'all'
  // Read once the first photos are up, then kept fresh only while on screen: it goes over the whole library.
  const chaptersOn = at !== 'all'
  const haveChapters = chapters !== null
  useEffect(() => {
    if (!timeline || (haveChapters && !chaptersOn)) return
    let live = true
    const t = window.setTimeout(() => api.chapters(view).then((c) => live && setChapters(c), () => {}), haveChapters || chaptersOn ? 0 : 700)
    return () => {
      live = false
      window.clearTimeout(t)
    }
    // eslint-disable-next-line react-hooks/exhaustive-deps -- `haveChapters` turning true is this effect's own doing
  }, [timeline, view, overview, chaptersOn])

  /** Where the grid was left: its first photo, and how far down it was. */
  const left = useRef<{ month: string; id: number; down: number } | null>(null)
  const shownNow = useRef(shown)
  useLayoutEffect(() => {
    shownNow.current = shown
    onScreen.current = () => {
      if (at !== 'all') return left.current ? [left.current.id] : []
      if (!inView || (start === 0 && (scroller.current?.scrollTop ?? 0) < 5)) return []
      return shown.slice(inView[0], inView[1] + 1).filter((c) => !selection.has(c.id)).slice(0, 2).map((c) => c.id)
    }
  })
  /** Has `photo`, taken in `month`, among the loaded photos. False when another view was opened meanwhile. */
  const loadAround = async (month: string, photo: number) => {
    if (shown.some((c) => c.id === photo)) return true
    const from = offsetOf(months, month)
    const deep = await api.position(view, photo, sort).catch(() => null)
    // Far into a big month: from the photo itself, as the start of the month would not reach it.
    return openPhotos(view, sort, deep !== null && deep > from + PAGE / 2 ? deep : from)
  }
  /** The month the last change of level landed on, until it is scrolled. */
  const landed = useRef<{ month: string; top: number } | null>(null)
  /** Moves between Years, Months and all photos, staying at the same time in the library or going to `month`. */
  const goLevel = async (to: Level, month?: string, from: Point | null = null) => {
    const sc = scroller.current
    if (!sc || (to === at && !month)) return
    const turn = ++nav.current
    stopZoom(sc)
    const first = inView ? shown[inView[0]] : undefined
    const here = first ? monthKey(dateOf(first)) : null
    const m = month ?? (at === 'all' ? here : landed.current && Math.abs(landed.current.top - sc.scrollTop) < 2 ? landed.current.month : chapterAt(sc, topH)) ?? months[0][0]
    if (at === 'all') {
      const tile = first && sc.querySelector(`.tile[data-id="${first.id}"]`)
      left.current = tile ? { month: m, id: first.id, down: tile.getBoundingClientRect().top - tile.closest('.grid')!.getBoundingClientRect().top - sc.scrollTop } : null
    }
    const back = to === 'all' && left.current?.month === m && shown.some((c) => c.id === left.current!.id) ? left.current : null
    // The photos are there before anything moves, so the zoom never lands on an empty page.
    if (to === 'all' && !back && loadedAt(m) < 0 && !(await openPhotos(view, sort, offsetOf(months, m)))) return
    if (turn !== nav.current) return
    stage(sc, LEVELS.indexOf(to) > LEVELS.indexOf(at) ? 'in' : 'out', from, () => {
      flushSync(() => {
        setLevel(to)
        setSelection(new Set())
        setScrollTo(undefined)
      })
      if (to === 'all') {
        const list = shownNow.current
        const i = list.findIndex((c) => c.id === back?.id)
        const index = i >= 0 ? i : list.findIndex((c) => monthKey(dateOf(c)) <= m)
        flushSync(() => setScrollTo({ index: Math.max(0, index), seq: 1, down: back?.down }))
      } else {
        showChapter(sc, topH, m)
        landed.current = { month: m, top: sc.scrollTop }
      }
    })
  }

  // Paging in the viewer keeps the grid on the photo showing (Photos), so closing flies back to a tile that's
  // drawn: the grid only draws tiles near the screen, and without one the close can only fade.
  useEffect(() => {
    if (viewing < 0 || !inView || (viewing >= inView[0] && viewing <= inView[1])) return
    // eslint-disable-next-line react-hooks/set-state-in-effect -- follows the viewer, which the grid can't see
    setScrollTo((s) => ({ index: viewing, seq: (s?.seq ?? 0) + 1 }))
  }, [viewing, inView])

  /** A search whose results are on screen already. */
  const ready = useRef<string | null>(null)

  // Search as you type (newest query wins).
  const sent = query.trim()

  useEffect(() => {
    const id = ++seq.current
    if (!sent) return
    if (ready.current === sent) {
      ready.current = null
      return
    }
    const t = window.setTimeout(async () => {
      setPending((n) => n + 1)
      try {
        const r = await api.search(sent, 300)
        if (id !== seq.current) return
        setResult(r)
        setWeakerToo(false)
        setSearchError(null)
        setSelection((s) => selectionAfterRefresh(s, resultsShown(r, false).cards.map((c) => c.id)))
        scroller.current?.scrollTo({ top: 0 })
      } catch (e) {
        if (id === seq.current) setSearchError(String(e))
      } finally {
        setPending((n) => n - 1)
      }
    }, 250)
    return () => window.clearTimeout(t)
  }, [sent])

  useEffect(() => {
    if (!settings) return
    api.settings().then(setPrefs, () => {})
    api.systemInfo().then(setSystem, () => {})
    api.overview().then(setOverview, () => {})
  }, [settings])

  // Theme
  useEffect(() => {
    if (theme === 'system') document.documentElement.removeAttribute('data-theme')
    else document.documentElement.setAttribute('data-theme', theme)
    store('opal.theme', theme)
    // The native material (Mica, the Mac sidebar) follows the app's choice, not just the system's.
    api.window.setTheme(theme === 'system' ? null : theme).catch(() => {})
  }, [theme])

  // Windows: the user's accent colour, and a painted background where Mica isn't available (Windows 10).
  useEffect(() => {
    if (isMac) return
    api.windowLook().then((l) => {
      const root = document.documentElement.style
      if (l.accent) root.setProperty('--sys-accent', l.accent)
      if (l.accentDark) root.setProperty('--sys-accent-dark', l.accentDark)
      document.body.classList.toggle('no-mica', !l.mica)
    }, () => document.body.classList.add('no-mica'))
  }, [])
  // Full screen on a Mac hides the window buttons: the bars close the gap kept for them.
  useEffect(() => {
    if (!isMac) return
    const check = () => void api.window.isFullscreen().then((on) => document.body.classList.toggle('full', on))
    check()
    return api.window.onResized(check)
  }, [])

  // Drag a folder onto the window to add it.
  useEffect(
    () =>
      api.onDrop(async (paths, over) => {
        setDropping(over)
        if (!paths?.length) return
        let added = 0
        for (const p of paths) {
          try {
            await api.addSource(p)
            added++
          } catch (e) {
            toast(String(e))
          }
        }
        if (added) {
          toast(added === 1 ? 'Folder added' : `${added} folders added`)
          refreshMeta()
        }
      }),
    [toast, refreshMeta],
  )

  // ---------- actions ----------

  /** `follow`: the slider is being dragged, so tiles keep up with it instead of gliding after it. */
  const setZoom = useCallback((z: number, follow = false) => {
    const next = clampZoom(z)
    setFollowing(follow)
    setZoomState(next)
    store('opal.zoom', next)
  }, [])

  /** Typing a search leaves Similar. */
  /** Where Back goes: what was on screen before each thing opened from Collections or one of its pages. */
  const [trail, setTrail] = useState<Stop[]>([])
  const entering = useRef<Stop[] | null>(null)
  /** Goes up each time the user goes somewhere: a slower thing asked for earlier no longer opens over it. */
  const nav = useRef(0)
  /** Opens something from a collection: the content zooms into it, and Back returns to where it was. */
  const enter = (open: () => void | Promise<void>) => {
    entering.current = [...trail, { view, query, similarTo, result, top: scroller.current?.scrollTop ?? 0 }]
    void open()
    entering.current = null
  }
  /**
   * Starts going somewhere, before anything is waited for. What it returns shows the place (a zoom when `enter`
   * asked), unless the user has gone somewhere else meanwhile.
   */
  const going = () => {
    const turn = ++nav.current
    const next = entering.current
    return (update: () => void) => {
      if (turn !== nav.current) return
      const sc = scroller.current
      if (!next || !sc) {
        setTrail([])
        setScrollTo(undefined)
        return update()
      }
      stage(sc, 'in', pressedAt(), () => {
        flushSync(() => {
          update()
          setTrail(next)
          setScrollTo(undefined)
        })
        sc.scrollTop = 0
      })
    }
  }
  const back = () => {
    const to = trail[trail.length - 1]
    const sc = scroller.current
    if (!to || !sc) return
    nav.current++
    stage(sc, 'out', null, () => {
      flushSync(() => {
        setScrollTo(undefined)
        if (to.query.trim() !== query.trim()) ready.current = to.query.trim()
        setQuery(to.query)
        setResult(to.result)
        setSimilarTo(to.similarTo)
        setSelection(new Set())
        setView(to.view)
        setTrail(trail.slice(0, -1))
      })
      sc.scrollTop = to.top
    })
  }

  const onQuery = (q: string) => {
    nav.current++
    setSimilarTo(null)
    if (!searching) setResult(null) // a new search doesn't start on the last one's photos
    setQuery(q)
    // Clearing a search shows the view under it, so Back must not lead there again.
    if (!q.trim()) setTrail((t) => t.slice(0, t.findLastIndex((x) => x.view !== view) + 1))
  }

  const goTo = (v: View) => {
    seq.current++ // a search still on its way must not open over it
    going()(() => {
      setLevel('all')
      if (JSON.stringify(v) !== JSON.stringify(view)) setChapters(null)
      setSimilarTo(null)
      if (v.kind === 'duplicates') setDupes(null)
      setQuery('')
      setSelection(new Set())
      setView(v)
    })
  }

  /** Pushes something to undo and says what was done: after a change to several items the toast offers Undo. */
  const record = (e: UndoEntry, msg?: string, items = 1) => {
    undo.push(e)
    if (msg) toast(msg, items > 1 ? 5000 : 2000, items > 1 ? { label: 'Undo', run: () => void step('undo') } : null)
  }

  /** The selected photos as last seen: a jump to another date unloads them, and they stay selected. */
  const kept = useRef(new Map<number, Card>())
  useEffect(() => {
    if (!selection.size) return kept.current.clear()
    for (const c of shown) if (selection.has(c.id)) kept.current.set(c.id, c)
  }, [shown, selection])
  /** The cards of these photos, on screen or selected. */
  const cardsOf = (ids: number[]) => {
    const want = new Set(ids)
    const here = shown.filter((c) => want.delete(c.id))
    return want.size ? byDateDesc([...here, ...[...want].flatMap((id) => kept.current.get(id) ?? [])]) : here
  }

  /** The value each photo had before a change, grouped: undo sets each group back. */
  const before = <T,>(ids: number[], of: (c: Card) => T) => groupIds(cardsOf(ids).map((c): [number, T] => [c.id, of(c)]))
  const each = <T,>(groups: [T, number[]][], f: (v: T, ids: number[]) => Promise<unknown>) => async () => void (await Promise.all(groups.map(([v, ids]) => f(v, ids))))

  /** After an undo or redo: everything on screen is read again. */
  const refreshShown = async () => {
    setRev((n) => n + 1)
    const x = similarTo
    if (x?.person != null) api.personPhotos(x.person).then((cs) => setSimilarTo((y) => y && { ...y, cards: cs }), () => {})
    else if (x?.theme) api.themePhotos(x.theme).then((cs) => setSimilarTo((y) => y && { ...y, cards: cs, subtitle: count(cs.length) }), () => {})
    else if (x) api.cards(x.cards.map((c) => c.id)).then((cs) => setSimilarTo((y) => y && { ...y, cards: cs }), () => {})
    else if (searching && sent) api.search(sent, 300).then(setResult, () => {})
    else void load(view, sort, true)
    api.albums().then(setAlbums, () => {})
    api.allTags().then(setTags, () => {})
    if (Array.isArray(themes)) api.themes().then(setThemes, () => {})
  }
  const refreshRef = useRef(refreshShown)
  useEffect(() => {
    refreshRef.current = refreshShown
  })

  /** Edit ▸ Undo / Redo. In a text field they act on its typing, as everywhere on the system. */
  const step = useCallback(
    async (which: 'undo' | 'redo') => {
      const t = document.activeElement
      if (t instanceof HTMLInputElement || t instanceof HTMLTextAreaElement) return void document.execCommand(which)
      try {
        const label = await undo[which]()
        if (!label) return
        await refreshRef.current()
        toast(`${which === 'undo' ? 'Undid' : 'Redid'} ${label}`)
      } catch (e) {
        toast(`Couldn’t ${which} that: ${String(e)}`, 4000)
      }
    },
    [undo, toast],
  )

  // ⌘Z, ⇧⌘Z; Ctrl+Z, Ctrl+Y, Ctrl+Shift+Z. In the Mac app the Edit menu takes these keys first.
  useEffect(() => {
    if (inTauri && isMac) return
    const key = (e: KeyboardEvent) => {
      if (!(e.metaKey || e.ctrlKey) || e.altKey) return
      const k = e.key.toLowerCase()
      const redo = (k === 'z' && e.shiftKey) || (!isMac && k === 'y' && !e.shiftKey)
      if (k !== 'z' && !redo) return
      const t = e.target
      if (t instanceof HTMLInputElement || t instanceof HTMLTextAreaElement) return // the field's own undo
      if (document.querySelector('.slideshow, .compare')) return
      e.preventDefault()
      void step(redo ? 'redo' : 'undo')
    }
    window.addEventListener('keydown', key)
    return () => window.removeEventListener('keydown', key)
  }, [step])

  /** Changes cards wherever they are listed. */
  const fixCards = (fix: (c: Card) => Card) => {
    editCards((cs) => cs.map(fix))
    setResult((r) => r && { ...r, cards: r.cards.map(fix) })
    setSimilarTo((x) => x && { ...x, cards: x.cards.map(fix) })
    setComparing((x) => x && x.map(fix))
    kept.current.forEach((c, id) => kept.current.set(id, fix(c)))
  }
  const patchCards = (ids: number[], patch: Partial<Card>) => {
    const set = new Set(ids)
    fixCards((c) => (set.has(c.id) ? { ...c, ...patch } : c))
  }

  const setFavorite = async (ids: number[], on: boolean) => {
    const was = before(ids, (c) => c.favorite)
    patchCards(ids, { favorite: on })
    if (!on && view.kind === 'favorites') editCards((cs) => cs.filter((c) => !ids.includes(c.id)))
    await api.setFavorite(ids, on)
    record(
      { label: 'Favorite', undo: each(was, (v, is) => api.setFavorite(is, v)), redo: () => api.setFavorite(ids, on) },
      on ? (ids.length === 1 ? 'Added to Favorites' : `${ids.length} added to Favorites`) : ids.length === 1 ? 'Removed from Favorites' : `${ids.length} removed from Favorites`,
      ids.length,
    )
  }

  /** Hide (or, in the Hidden album, unhide): the photos leave what's showing at once. */
  const setHidden = async (ids: number[], on: boolean) => {
    if (!ids.length) return
    try {
      await api.setHidden(ids, on)
    } catch (e) {
      return toast(`Couldn’t ${on ? 'hide' : 'unhide'} that: ${String(e)}`, 4000)
    }
    const gone = new Set(ids)
    const drop = (cs: Card[]) => cs.filter((c) => !gone.has(c.id))
    setViewer(null)
    setSelection(new Set())
    editCards(drop)
    setResult((r) => r && { ...r, cards: drop(r.cards) })
    setSimilarTo((x) => x && { ...x, cards: drop(x.cards) })
    forgetFeelings()
    void refreshMeta()
    const flip = (v: boolean) => async () => {
      await api.setHidden(ids, v)
      void refreshMeta()
    }
    const n = ids.length === 1 ? '1 item' : `${ids.length.toLocaleString()} items`
    record({ label: on ? 'Hide' : 'Unhide', undo: flip(!on), redo: flip(on) }, on ? `${n} hidden` : `${n} unhidden`, Math.max(2, ids.length))
  }

  /** What a mark key applies to: the selection, else the focused tile. */
  const markTarget = (): Card[] => {
    if (selection.size) return cardsOf([...selection])
    const i = Number((document.activeElement as HTMLElement | null)?.dataset.index)
    return Number.isFinite(i) && shown[i] ? [shown[i]] : []
  }

  const rotate = async (targets: Card[], quarters: number) => {
    const ids = targets.filter((c) => !c.video).map((c) => c.id)
    if (!ids.length) return
    const turned = new Map((await api.rotate(ids, quarters)).map((c) => [c.id, c]))
    fixCards((c) => turned.get(c.id) ?? c)
    record({ label: 'Rotate', undo: async () => void (await api.rotate(ids, -quarters)), redo: async () => void (await api.rotate(ids, quarters)) }, ids.length > 1 ? `${ids.length} items rotated` : undefined, ids.length)
  }

  /** Adjust Date and Time: every target moves by `by` seconds, so the view is read again in its new order. */
  const shiftDates = async (targets: Card[], by: number) => {
    const ids = targets.map((c) => c.id)
    setDateFor(null)
    try {
      await api.shiftDates(ids, by)
    } catch (e) {
      return toast(`Couldn’t change the date: ${String(e)}`, 4000)
    }
    await refreshShown()
    record({ label: 'Adjust Date', undo: async () => void (await api.shiftDates(ids, -by)), redo: async () => void (await api.shiftDates(ids, by)) }, ids.length > 1 ? `${ids.length.toLocaleString()} dates changed` : 'Date changed', ids.length)
  }

  const setPlace = async (targets: Card[], at: [number, number] | null) => {
    const ids = targets.map((c) => c.id)
    setPlaceFor(null)
    let was: [number, [number, number] | null][]
    try {
      was = await api.setPlaces(ids.map((id) => [id, at]))
    } catch (e) {
      return toast(`Couldn’t change the location: ${String(e)}`, 4000)
    }
    await refreshShown()
    const label = at ? 'Location changed' : 'Location removed'
    record({ label: 'Adjust Location', undo: async () => void (await api.setPlaces(was)), redo: async () => void (await api.setPlaces(ids.map((id) => [id, at]))) }, ids.length > 1 ? `${label} for ${ids.length.toLocaleString()} items` : label, ids.length)
  }

  /** What Adjust Date and Location act on: the selection, else the photo open in the viewer. */
  const adjustTargets = () => (selection.size ? cardsOf([...selection]) : viewed ? [viewed] : markTarget())

  const mark = async (ids: number[], m: Mark) => {
    if (!ids.length) return
    const entry: UndoEntry =
      'rating' in m
        ? { label: 'Rating', undo: each(before(ids, (c) => c.rating ?? 0), (v, is) => api.setRating(is, v)), redo: () => api.setRating(ids, m.rating) }
        : { label: 'Flag', undo: each(before(ids, (c): Flag => c.flag ?? 'none'), (v, is) => api.setFlag(is, v)), redo: () => api.setFlag(ids, m.flag) }
    patchCards(ids, m)
    await ('rating' in m ? api.setRating(ids, m.rating) : api.setFlag(ids, m.flag))
    // A Pick in a burst is its new cover: show it, keeping the burst open if it was.
    const picked = 'flag' in m && m.flag === 'pick' ? ids.find((id) => openBurst?.members.some((x) => x.id === id) || shown.some((c) => c.id === id && c.burst)) : undefined
    if (picked !== undefined) {
      void load(view, sort, true)
      if (openBurst) api.burstMembers(picked).then((members) => setOpenBurst({ id: picked, members }), () => setOpenBurst(null))
    }
    const n = ids.length > 1 ? ` (${ids.length} items)` : ''
    record(entry, ('rating' in m ? starsLabel(m.rating) : m.flag === 'pick' ? 'Marked as pick' : m.flag === 'reject' ? 'Marked as rejected' : 'Flag cleared') + n, ids.length)
  }

  const addToAlbum = async (album: Album | 'new', ids: number[]) => {
    let id: number
    let name: string
    if (album === 'new') {
      name = 'New Album'
      id = await api.createAlbum(name)
    } else ({ id, name } = album)
    const added = await api.addToAlbum(id, ids)
    setAlbums(await api.albums())
    if (album === 'new') setRenaming(id)
    // Undoing a new album's first photos takes the album away too.
    const entry: UndoEntry =
      album === 'new'
        ? { label: 'New Album', undo: () => api.deleteAlbum(id), redo: async () => void (await api.addToAlbum((id = await api.createAlbum(name)), ids)) }
        : { label: 'Add to Album', undo: () => api.removeFromAlbum(id, added), redo: async () => void (await api.addToAlbum(id, added)) }
    record(entry, `Added to ${name}`, ids.length)
  }

  const albumEntries = (ids: number[]): MenuEntry[] => [
    ...albums.map((a) => ({ label: a.name, icon: 'album' as const, run: () => void addToAlbum(a, ids) })),
    ...(albums.length ? (['separator'] as const) : []),
    { label: 'New Album…', icon: 'plus', run: () => void addToAlbum('new', ids) },
  ]

  const doCopyText = async (ids: number[]) => {
    const n = await copyText(ids)
    toast(n === 0 ? 'No words in this selection' : n === 1 ? 'Text copied' : `Text from ${n} items copied`)
  }

  const doCopyImage = async (c: Card) => {
    try {
      await copyImage(await fullPath(c))
      toast('Image copied')
    } catch {
      toast('This image could not be copied')
    }
  }

  const removeFromAlbum = async (ids: number[]) => {
    if (view.kind !== 'album') return
    const album = view.id
    await api.removeFromAlbum(album, ids)
    editCards((cs) => cs.filter((c) => !ids.includes(c.id)))
    setSelection(new Set())
    setAlbums(await api.albums())
    record(
      { label: 'Remove from Album', undo: async () => void (await api.addToAlbum(album, ids)), redo: () => api.removeFromAlbum(album, ids) },
      ids.length === 1 ? 'Removed from album' : `${ids.length} removed from album`,
      ids.length,
    )
  }

  const addFolder = async (from?: string) => {
    const path = await api.pickFolder(undefined, from)
    if (!path) return
    try {
      await api.addSource(path)
      takeoutChecked.current = false
      await refreshMeta()
      toast('Folder added. Indexing has started.')
    } catch (e) {
      toast(String(e))
    }
  }

  /**
   * Import: pick what to copy from (a connected phone, a folder, or the Photos library on a Mac), then which
   * library folder gets it. With a phone or camera connected, a menu offers it before the folder picker.
   */
  const importFrom = async (photos = false, phone?: Phone | 'folder') => {
    if (importing) return toast('An import is already running')
    if (!photos && !phone) {
      const phones = await api.phones().catch(() => [] as Phone[])
      if (phones.length)
        return setMenu({
          x: window.innerWidth / 2 - 110,
          y: 80,
          entries: [
            ...phones.map((ph) => ({ label: `From ${ph.name}`, icon: 'phone' as const, run: () => void importFrom(false, ph) })),
            { label: 'From a Folder or Card…', icon: 'folder' as const, run: () => void importFrom(false, 'folder') },
          ],
        })
    }
    if (photos) return setImportAsk({ from: { kind: 'photos' }, name: 'Photos', icon: 'photos', run: () => api.importPhotosLibrary() })
    if (typeof phone === 'object') return setImportAsk({ from: { kind: 'phone', id: phone.id }, name: phone.name, icon: 'phone', run: () => api.importPhone(phone.id, phone.name) })
    const from = await api.pickFolder('Import from a camera card or folder')
    if (!from) return
    const name = from.replace(/[\\/]+$/, '').split(/[\\/]/).pop() || from
    setImportAsk({ from: { kind: 'folder', path: from }, name, icon: /dcim|volumes/i.test(from) ? 'camera' : 'folder', run: () => api.importFolder(from) })
  }

  const refreshImports = useCallback(() => api.imports().then(setImportBatches, () => {}), [])
  useEffect(() => void refreshImports(), [refreshImports])

  /** Runs the import the sheet asked about, with progress in the sidebar and the result in a toast. */
  const runImport = async (run: () => Promise<ImportReport>) => {
    setImportAsk(null)
    setImporting([0, 0])
    const off = api.onImportProgress((done, total) => setImporting([done, total]))
    try {
      const r = await run()
      const parts = [`${r.stopped ? 'Stopped · imported' : 'Imported'} ${count(r.copied)}`, r.already && `${r.already.toLocaleString()} already in the library`, r.failed.length && `${r.failed.length.toLocaleString()} couldn’t be copied`]
      // An import can run for minutes: its result stays long enough to be seen, with a way to the new photos.
      const at = r.import
      toast(parts.filter(Boolean).join(' · '), 10000, at !== null ? { label: 'Show', run: () => goTo({ kind: 'import', id: at }) } : null)
      if (r.failed.length) console.warn('Import failures', r.failed)
      takeoutChecked.current = false
      await Promise.all([refreshMeta(), refreshImports()])
    } catch (e) {
      toast(String(e), 6000)
    } finally {
      off()
      setImporting(null)
    }
  }

  /** Export ▸ the sheet, for the selection or the photo open in the viewer. */
  const openPrint = () => {
    const ids = selection.size ? cardsOf([...selection]) : viewed ? [viewed] : []
    if (!ids.some((c) => !c.video && !c.unreadable)) return toast('Select the photos to print')
    setPrintFor(ids)
  }

  const openExport = () => {
    const ids = selection.size ? cardsOf([...selection]) : viewed ? [viewed] : []
    if (!ids.length) return toast('Select the photos to export')
    if (exporting) return toast('An export is already running')
    setExportFor(ids)
  }

  /** A slideshow of the selection (2 or more), else of everything showing, from `from` or the start. */
  const playSlideshow = (from?: Card) => {
    const picked = (selection.size > 1 ? cardsOf([...selection]) : shown).filter((c) => !c.unreadable)
    if (!picked.length) return toast('Nothing to show')
    setViewer(null)
    setSlideshow({ cards: picked, start: Math.max(0, from ? picked.findIndex((c) => c.id === from.id) : 0) })
  }

  /** Ending a slideshow opens the photo it was on, as in Photos. */
  const endSlideshow = (index: number) => {
    const c = slideshow?.cards[index]
    setSlideshow(null)
    const at = c ? shown.findIndex((x) => x.id === c.id) : -1
    if (at >= 0) openAt(at)
  }

  /** The system share picker, pointing at the button that asked; ⌥ (Shift on Windows) shares the files themselves. */
  const doShare = async (ids: number[], button: HTMLElement, originals: boolean) => {
    const r = button.getBoundingClientRect()
    try {
      await api.share(ids, originals, { x: r.x, y: r.y, w: r.width, h: r.height })
    } catch (e) {
      toast(String(e), 4000)
    }
  }

  const runExport = async (items: Card[], options: ExportOptions, dest: string) => {
    setExportFor(null)
    setExporting([0, items.length])
    const off = api.onExportProgress((done, total) => setExporting([done, total]))
    try {
      const r = await api.exportPhotos(items.map((c) => c.id), options, dest)
      const what = (n: number) => `${n.toLocaleString()} ${items.some((c) => !c.video) ? (n === 1 ? 'photo' : 'photos') : n === 1 ? 'video' : 'videos'}`
      const msg = r.stopped ? `Stopped. Exported ${what(r.written)}.` : r.failed.length ? `Exported ${what(r.written)}. ${r.failed.length.toLocaleString()} couldn’t be exported.` : `Exported ${what(r.written)}`
      if (r.failed.length) console.warn('Export failures', r.failed)
      const first = r.first
      toast(msg, 6000, first ? { label: 'Show', run: () => void api.reveal(first).catch((e) => toast(String(e))) } : null)
    } catch (e) {
      toast(String(e), 5000)
    } finally {
      off()
      setExporting(null)
    }
  }

  const removeFolder = async (s: Source) => {
    await api.removeSource(s.id)
    undo.clear() // what was done to its photos can't be taken back now
    if (view.kind === 'folder' && view.id === s.id) goTo({ kind: 'all' })
    else load(view, sort, true)
    await refreshMeta()
    toast(`${s.name} removed from Opal`)
  }

  const onRename = async (id: number | 'new' | null, name?: string) => {
    setRenaming(null)
    if (id === null || !name) return
    if (id === 'new') {
      const created = await api.createAlbum(name)
      setAlbums(await api.albums())
      goTo({ kind: 'album', id: created })
    } else {
      await api.renameAlbum(id, name)
      setAlbums(await api.albums())
    }
  }

  /** Every photo with this tag, as a search the user can refine. */
  const openTag = (tag: string) => {
    setViewer(null)
    openSmartAlbum({ id: -1, name: tag, query: tagQuery(tag) })
  }

  const tagSelection = async (ids: number[], text: string) => {
    setTagging(false)
    const add = splitTags(text)
    if (!add.length) return
    const added = await api.addTags(ids, add)
    setTags(await api.allTags())
    record(
      { label: 'Tag', undo: async () => void (await Promise.all(added.map((a) => api.removeTag(a.ids, a.tag)))), redo: async () => void (await api.addTags(ids, add)) },
      `Tagged ${ids.length === 1 ? '1 item' : `${ids.length} items`} ${add.map((t) => `“${t}”`).join(', ')}`,
      ids.length,
    )
  }

  /** Shows a set of photos once they are read, unless the user has gone elsewhere by then. */
  const showSet = async (read: Promise<Similar>) => {
    const show = going()
    const set = await read.catch((e) => toast(String(e)))
    if (set)
      show(() => {
        setSelection(new Set())
        setSimilarTo(set)
      })
  }

  /** A named person's photos are a search the user can refine; someone unnamed shows as a set. */
  const openPerson = (p: { id: number; name: string | null }) => {
    setViewer(null)
    if (p.name) return openSmartAlbum({ id: -1, name: p.name, query: personQuery(p.name) })
    return showSet(api.personPhotos(p.id).then((cards) => ({ cards, title: 'Unnamed person', subtitle: `${count(cards.length)} · Name them in People`, person: p.id })))
  }

  const namePerson = async (p: Person, name: string) => {
    const list = Array.isArray(people) ? people : []
    const other = namedLike(list, p.id, name)
    if (other && !window.confirm(`Someone is already called “${other.name}”. Are they the same person? Their photos will be together under one name.`)) return
    try {
      const { merged } = await api.namePerson(p.id, name)
      setPeople(await api.people())
      // A merge is undone by giving this person back their own faces; a rename by the old name.
      record({
        label: 'Name',
        undo: merged.length ? () => api.restorePerson(p.id, p.name, p.hidden, merged) : async () => void (await api.namePerson(p.id, p.name ?? '')),
        redo: async () => void (await api.namePerson(p.id, name)),
      })
    } catch (e) {
      toast(String(e))
    }
  }

  const personMenu = (p: Person, e: React.MouseEvent) =>
    setMenu({
      x: e.clientX,
      y: e.clientY,
      entries: [
        { label: 'Show Photos', icon: 'photos', run: () => void openPerson(p) },
        'separator',
        {
          label: p.hidden ? 'Show in People' : 'Hide from People',
          icon: 'person',
          run: () =>
            void api.hidePerson(p.id, !p.hidden).then(async () => {
              setPeople(await api.people())
              record({ label: p.hidden ? 'Show Person' : 'Hide Person', undo: () => api.hidePerson(p.id, p.hidden), redo: () => api.hidePerson(p.id, !p.hidden) })
            }),
        },
      ],
    })

  const removeFromPerson = async (ids: number[]) => {
    const person = openPersonId
    if (person === null) return
    const who = Array.isArray(people) ? people.find((x) => x.id === person) : undefined
    let faces = await api.removeFromPerson(person, ids)
    setSelection(new Set())
    if (similarTo) setSimilarTo({ ...similarTo, cards: similarTo.cards.filter((c) => !ids.includes(c.id)) })
    else setResult((r) => r && { ...r, cards: r.cards.filter((c) => !ids.includes(c.id)) })
    record(
      { label: 'Not This Person', undo: () => api.restorePerson(person, who?.name ?? openNamed?.name ?? null, who?.hidden ?? false, faces), redo: async () => void (faces = await api.removeFromPerson(person, ids)) },
      ids.length === 1 ? 'Removed from this person' : `Removed from ${ids.length} photos of this person`,
      ids.length,
    )
  }

  /** Shows a photo's new card (after an edit) wherever it is listed. */
  const replaceCard = (next: Card) => fixCards((c) => (c.id === next.id ? next : c))

  const openMemory = (m: Memory) => showSet(api.cards(m.ids).then((cards) => ({ cards, title: m.title, subtitle: `${memoryDates(m)} · ${count(cards.length)}` })))

  const openTheme = (t: PhotoTheme) => showSet(api.themePhotos(t.title).then((cards) => ({ cards, title: t.title, subtitle: count(cards.length), theme: t.title })))

  /** The open theme as a real album: the user's to keep, name and change; the theme goes on as it is. */
  const keepThemeAsAlbum = async (title: string, ids: number[]) => {
    const id = await api.createAlbum(title)
    await api.addToAlbum(id, ids)
    setAlbums(await api.albums())
    goTo({ kind: 'album', id })
    toast(`Kept as the album “${title}”`)
  }

  const removeFromTheme = async (ids: number[]) => {
    const title = similarTo?.theme
    if (!title) return
    await api.removeFromTheme(title, ids)
    setSelection(new Set())
    const left = similarTo.cards.filter((c) => !ids.includes(c.id))
    setSimilarTo({ ...similarTo, cards: left, subtitle: count(left.length) })
    api.themes().then(setThemes, () => {})
    record(
      { label: 'Remove from Theme', undo: () => api.restoreToTheme(title, ids), redo: () => api.removeFromTheme(title, ids) },
      ids.length === 1 ? `Removed from ${title}` : `${ids.length} items removed from ${title}`,
      ids.length,
    )
  }

  const themeMenu = (e: React.MouseEvent, t: PhotoTheme) =>
    setMenu({
      x: e.clientX,
      y: e.clientY,
      entries: [
        { label: 'Open', icon: 'themes', run: () => void openTheme(t) },
        { label: 'Keep as Album', icon: 'album', run: () => void api.themePhotos(t.title).then((cs) => keepThemeAsAlbum(t.title, cs.map((c) => c.id))) },
        'separator',
        {
          label: 'Hide Theme',
          icon: 'minus',
          run: () =>
            void api.hideTheme(t.title).then(() => {
              setThemes((ts) => (Array.isArray(ts) ? ts.filter((x) => x.title !== t.title) : ts))
              undo.push({ label: 'Hide Theme', undo: () => api.unhideTheme(t.title), redo: () => api.hideTheme(t.title) })
              toast(`${t.title} hidden. Undo, or show it again from View Options.`, 3000)
            }),
        },
      ],
    })

  /** Shows a search the user picked by name. Its photos are found first, so it opens on them, not on an empty page. */
  const openSmartAlbum = async (a: SmartAlbum) => {
    const q = a.query.trim()
    const id = ++seq.current
    const show = going()
    setPending((n) => n + 1)
    const r = await api.search(q, 300).catch(() => null) // the search runs again on failing, and says what is wrong
    setPending((n) => n - 1)
    if (id !== seq.current) return
    show(() => {
      setSimilarTo(null)
      setSelection(new Set())
      if (r) {
        if (q !== sent) ready.current = q
        setResult(r)
        setWeakerToo(false)
        setSearchError(null)
      }
      setQuery(q)
    })
  }

  const saveSmartAlbum = async () => {
    const q = query.trim()
    const words = result?.understood?.map((u) => u.label) ?? []
    const name = words.length && words.join(' ').length >= q.length / 2 ? words.join(' · ') : q.charAt(0).toUpperCase() + q.slice(1)
    const id = await api.createSmartAlbum(name.slice(0, 60), q)
    setSmartAlbums(await api.smartAlbums())
    setRenamingSmart(id) // name it right away, in place
  }

  const onRenameSmart = async (id: number | null, name?: string) => {
    setRenamingSmart(null)
    if (id === null || !name?.trim()) return
    await api.renameSmartAlbum(id, name)
    setSmartAlbums(await api.smartAlbums())
  }

  const deleteSmartAlbum = async (a: SmartAlbum) => {
    if (!window.confirm(`Delete the smart album “${a.name}”? No photos are removed.`)) return
    await api.deleteSmartAlbum(a.id)
    setSmartAlbums(await api.smartAlbums())
    toast(`${a.name} deleted`)
  }

  const renameImport = async (id: number | null, name?: string) => {
    setRenamingImport(null)
    if (id === null || !name?.trim()) return
    await api.renameImport(id, name).catch((e) => toast(String(e)))
    await refreshImports()
  }

  /** Moves an import's copies to the Trash, after asking; where they came from keeps the originals. An import
   *  from before Imports existed is only taken off the list: its copies can't be told from what was already there. */
  const removeImport = async (b: ImportBatch) => {
    const bin = isMac ? 'Trash' : 'Recycle Bin'
    const origin = b.kind === 'photos' ? 'in Photos' : b.kind === 'phone' ? `on ${b.name}` : `in ${b.name}`
    const ask = b.removable
      ? `Move ${b.removable === 1 ? 'the photo' : `the ${b.removable.toLocaleString()} photos`} from “${b.name}” to the ${bin}?\n\nThe originals ${origin} aren’t touched. Albums that came with this import go too once they’re empty.`
      : b.removable === null
        ? `Remove “${b.name}” from Imports?\n\nIt was imported before Opal kept a history, so Opal can’t tell its copies from photos that were already in your library. Nothing is moved to the ${bin}: open the import to see its photos and delete what you don’t want.`
        : `Remove “${b.name}” from Imports?\n\nIts photos were moved out of the folder it imported into, so nothing is moved to the ${bin}.`
    if (!window.confirm(ask)) return
    try {
      const n = await api.removeImport(b.id)
      if (view.kind === 'import' && view.id === b.id) goTo({ kind: 'all' })
      toast(n ? `Moved ${count(n)} to the ${bin}` : `${b.name} removed from Imports`)
      await Promise.all([refreshImports(), refreshMeta(), api.albums().then(setAlbums)])
    } catch (e) {
      toast(String(e), 6000)
    }
  }

  const deleteAlbum = async (a: Album) => {
    if (!window.confirm(`Delete the album “${a.name}”? The photos stay in your library.`)) return
    await api.deleteAlbum(a.id)
    if (view.kind === 'album' && view.id === a.id) goTo({ kind: 'all' })
    setAlbums(await api.albums())
    toast(`${a.name} deleted`)
  }

  const openAt = (index: number) => {
    const el = document.querySelector<HTMLElement>(`.tile[data-index="${index}"]`)
    setViewer({ index, id: shown[index].id, origin: pictureRect(el) ?? new DOMRect(window.innerWidth / 2 - 50, window.innerHeight / 2 - 50, 100, 100) })
  }

  /** Opens a photo of Years or Months over them. The photos around it are loaded first, so the arrow keys go on from it. */
  const openCover = async (id: number, month: string, tile: HTMLElement) => {
    const turn = ++nav.current
    if (!(await loadAround(month, id)) || turn !== nav.current) return
    setViewer({ id, index: 0, origin: tile.getBoundingClientRect() }) // `viewing` finds its index
  }

  const onTile = (index: number, e: MouseEvent<HTMLElement>) => {
    const id = shown[index].id
    if (e.shiftKey && anchor !== null) setSelection((s) => rangeSelect(s, shown.map((c) => c.id), anchor, id))
    else if (e.metaKey || e.ctrlKey || selection.size > 0) {
      setSelection((s) => toggle(s, id))
      setAnchor(id)
    } else openAt(index)
  }

  /** Shows images like `c` in the grid; `open` opens one of them in the viewer. */
  const showSimilar = useCallback(
    async (c: Card, open?: { cards: Card[]; index: number }) => {
      const turn = ++nav.current
      try {
        const cards = open?.cards ?? (await api.similar(c.id, 120))
        if (turn !== nav.current) return
        setSelection(new Set())
        setSimilarTo({ cards })
        scroller.current?.scrollTo({ top: 0 })
        if (open) setViewer((v) => v && { ...v, index: open.index, id: cards[open.index].id })
        else setViewer(null)
      } catch (e) {
        toast(String(e))
      }
    },
    [toast],
  )

  const trashDuplicates = async (groups: number[][]) => {
    try {
      const n = await api.trashDuplicates(groups)
      undo.clear() // the files are in the Trash; Opal can't put them back
      toast(n === 1 ? 'Moved 1 file to the Trash' : `Moved ${n} files to the Trash`)
      setDupes(await api.duplicates())
    } catch (e) {
      toast(String(e))
    }
  }

  const tileMenu = (index: number, e: MouseEvent) => {
    const c = shown[index]
    const ids = selection.has(c.id) ? [...selection] : [c.id]
    const targets = cardsOf(ids)
    const allFav = targets.every((x) => x.favorite)
    setMenu({
      x: e.clientX,
      y: e.clientY,
      entries: [
        ...(ids.length === 1 ? [{ label: 'Open', icon: 'image' as const, run: () => openAt(index) }, 'separator' as const] : []),
        { label: 'Copy Text', icon: 'copy', run: () => void doCopyText(ids) },
        { label: 'Export…', icon: 'export', run: () => setExportFor(targets) },
        { label: 'Print…', icon: 'print', run: () => setPrintFor(targets) },
        { label: 'Play Slideshow', icon: 'play', run: () => playSlideshow(c) },
        ...(ids.length === 1 ? [{ label: 'Show Similar', icon: 'photos' as const, run: () => void showSimilar(c) }] : []),
        ...(ids.length === 1 ? [{ label: 'Copy Image', icon: 'image' as const, run: () => void doCopyImage(c) }] : []),
        'separator',
        { label: allFav ? 'Unfavorite' : 'Favorite', icon: 'heart', run: () => void setFavorite(ids, !allFav) },
        { label: 'Add to Album', icon: 'album', submenu: albumEntries(ids) },
        ...(targets.some((x) => !x.video)
          ? [
              { label: 'Rotate Left', icon: 'turnLeft' as const, run: () => void rotate(targets, -1) },
              { label: 'Rotate Right', icon: 'turnRight' as const, run: () => void rotate(targets, 1) },
            ]
          : []),
        { label: 'Adjust Date and Time…', icon: 'calendar', run: () => setDateFor(targets) },
        { label: 'Adjust Location…', icon: 'pin', run: () => setPlaceFor(targets) },
        { label: view.kind === 'hidden' ? 'Unhide' : 'Hide', icon: 'hidden', run: () => void setHidden(ids, view.kind !== 'hidden') },
        ...(view.kind === 'album' && !searching ? [{ label: 'Remove from Album', icon: 'minus' as const, run: () => void removeFromAlbum(ids) }] : []),
        ...(openPersonId !== null ? [{ label: 'Not This Person', icon: 'minus' as const, run: () => void removeFromPerson(ids) }] : []),
        ...(similarTo?.theme ? [{ label: 'Remove from Theme', icon: 'minus' as const, run: () => void removeFromTheme(ids) }] : []),
        'separator',
        ...(ids.length === 1 ? [{ label: revealLabel, icon: 'reveal' as const, run: () => api.reveal(c.path).catch((err) => toast(String(err))) }] : []),
      ],
    })
  }

  // ---------- keyboard ----------

  /** One handler for menu-bar commands and their keyboard shortcuts. */
  const command = (id: MenuId) => {
    // Slideshow and Compare cover the library: menu commands would act on what's hidden underneath.
    if (slideshow || comparing) return
    const nav = (v: View) => {
      setViewer(null)
      goTo(v)
    }
    switch (id) {
      case 'find':
        setViewer(null)
        searchRef.current?.focus()
        searchRef.current?.select()
        break
      case 'add-folder':
        void addFolder()
        break
      case 'import':
        void importFrom()
        break
      case 'import-photos':
        void importFrom(true)
        break
      case 'google-photos':
        setGooglePhotos(true)
        break
      case 'rescan':
        api.startIndex()
        toast('Rescanning folders')
        break
      case 'settings':
        setSettings(true)
        break
      case 'zoom-in':
        setZoom(stepZoom(zoom, 1))
        break
      case 'zoom-out':
        setZoom(stepZoom(zoom, -1))
        break
      case 'rotate-left':
      case 'rotate-right':
        void rotate(viewed ? [viewed] : markTarget(), id === 'rotate-left' ? -1 : 1)
        break
      case 'info':
        setInfoOpen((o) => {
          store('opal.details', !o)
          return !o
        })
        break
      case 'view-all':
        nav({ kind: 'all' })
        break
      case 'view-favorites':
        nav({ kind: 'favorites' })
        break
      case 'view-recent':
        nav({ kind: 'recent' })
        break
      case 'view-duplicates':
        nav({ kind: 'duplicates' })
        break
      case 'view-places':
        nav({ kind: 'places' })
        break
      case 'view-memories':
        nav({ kind: 'memories' })
        break
      case 'view-themes':
        nav({ kind: 'themes' })
        break
      case 'view-collections':
        nav({ kind: 'collections' })
        break
      case 'view-people':
        nav({ kind: 'people' })
        break
      case 'shortcuts':
        setShortcuts(true)
        break
      case 'welcome':
        setWelcomeAgain(true)
        break
      case 'sidebar':
        toggleSidebar()
        break
      case 'palette':
        setViewer(null)
        setPalette(true)
        break
      case 'export':
        openExport()
        break
      case 'print':
        openPrint()
        break
      case 'hide':
        void setHidden(adjustTargets().map((c) => c.id), view.kind !== 'hidden')
        break
      case 'adjust-date':
      case 'adjust-place': {
        const t = adjustTargets()
        if (!t.length) toast('Select the photos to adjust')
        else (id === 'adjust-date' ? setDateFor : setPlaceFor)(t)
        break
      }
      case 'undo':
      case 'redo':
        void step(id)
        break
    }
  }
  const chooseLayout = (next: Layout) => {
    setLayoutState(next)
    store('opal.layout', next)
  }
  /** Everything the command palette offers, in the order it lists them before you type. */
  const inHidden = view.kind === 'hidden'
  const paletteCommands = (): Command[] => {
    const keys = (id: MenuId) => {
      const s = SHORTCUTS.find((x) => x.menu === id)
      return s && keyLabel(isMac && s.macKeys ? s.macKeys : s.keys)
    }
    const go = (label: string, icon: IconName, v: View, id?: MenuId): Command => ({ label, group: 'Go to', icon, keys: id && keys(id), run: () => (setViewer(null), goTo(v)) })
    const view = (label: string, on: boolean, run: () => void): Command => ({ label, group: 'View', icon: on ? 'check' : undefined, run })
    const act = (label: string, icon: IconName, id: MenuId): Command => ({ label, group: 'Library', icon, keys: keys(id), run: () => command(id) })
    return [
      go('Library', 'photos', { kind: 'all' }, 'view-all'),
      go('Favorites', 'heart', { kind: 'favorites' }, 'view-favorites'),
      go('Recently Added', 'clock', { kind: 'recent' }, 'view-recent'),
      go('Collections', 'collections', { kind: 'collections' }, 'view-collections'),
      go('Duplicates', 'copy', { kind: 'duplicates' }, 'view-duplicates'),
      go('Places', 'pin', { kind: 'places' }, 'view-places'),
      go('Memories', 'calendar', { kind: 'memories' }, 'view-memories'),
      go('People', 'person', { kind: 'people' }, 'view-people'),
      ...(timeline && ownPhotos ? ([['years', 'Years'], ['months', 'Months'], ['all', 'All Photos']] as const).filter(([l]) => l !== at).map(([l, name]) => ({ label: `Show ${name}`, group: 'Go to', icon: 'calendar' as const, run: () => void goLevel(l) })) : []),
      ...(Array.isArray(themes) && themes.length > 0 ? [go('Themes', 'themes', { kind: 'themes' }, 'view-themes')] : []),
      ...(Array.isArray(themes) ? themes.map((t) => ({ label: `Theme: ${t.title}`, group: 'Library', icon: 'themes' as const, run: () => void openTheme(t) })) : []),
      ...albums.map((a) => go(`Album: ${a.name}`, 'album', { kind: 'album', id: a.id })),
      ...(sources ?? []).map((s) => go(`Folder: ${s.name}`, 'folder', { kind: 'folder', id: s.id })),
      view('Justified Grid', layout === 'justified', () => chooseLayout('justified')),
      view('Square Grid', layout === 'square', () => chooseLayout('square')),
      view('Details List', layout === 'list', () => chooseLayout('list')),
      { ...act('Larger Thumbnails', 'zoomIn', 'zoom-in'), group: 'View' },
      { ...act('Smaller Thumbnails', 'minus', 'zoom-out'), group: 'View' },
      { ...act(side.open ? 'Hide Sidebar' : 'Show Sidebar', 'sidebar', 'sidebar'), group: 'View' },
      view('Light Appearance', theme === 'light', () => setTheme('light')),
      view('Dark Appearance', theme === 'dark', () => setTheme('dark')),
      view('Match System Appearance', theme === 'system', () => setTheme('system')),
      act('Add Folder…', 'plus', 'add-folder'),
      act('Import from Camera or Folder…', 'download', 'import'),
      ...(isMac && inTauri ? [act('Import from Photos Library…', 'download', 'import-photos')] : []),
      act('Move from Google Photos…', 'download', 'google-photos'),
      act('Rescan Folders', 'refresh', 'rescan'),
      ...(selection.size ? [act(selection.size === 1 ? 'Print…' : `Print ${selection.size.toLocaleString()} Photos…`, 'print', 'print')] : []),
      ...(selection.size >= 2 && selection.size <= 4 ? [{ label: `Compare ${selection.size} Photos`, group: 'Library', icon: 'compare' as const, run: () => setComparing(cardsOf([...selection])) }] : []),
      ...(shown.length ? [{ label: selection.size > 1 ? `Play Slideshow of ${selection.size.toLocaleString()} Items` : 'Play Slideshow', group: 'Library', icon: 'play' as const, run: () => playSlideshow() }] : []),
      ...(selection.size ? [act('Adjust Date and Time…', 'calendar', 'adjust-date'), act('Adjust Location…', 'pin', 'adjust-place'), act(inHidden ? 'Unhide' : 'Hide', 'hidden', 'hide')] : []),
      ...(selection.size ? [act(selection.size === 1 ? 'Export Photo…' : `Export ${selection.size.toLocaleString()} Items…`, 'export', 'export')] : []),
      ...(models && !models.ready && !download.running ? [{ label: 'Download Search Models', group: 'Library', icon: 'download' as const, run: startDownload }] : []),
      { ...act('Settings', 'gear', 'settings'), group: 'Opal' },
      { ...act('Keyboard Shortcuts', 'keyboard', 'shortcuts'), group: 'Opal' },
    ]
  }

  const commandRef = useRef(command)
  useEffect(() => {
    commandRef.current = command
  })
  useEffect(() => api.onMenu((id) => commandRef.current(id as MenuId)), [])

  useEffect(() => {
    const key = (e: KeyboardEvent) => {
      if (viewer || menu || settings || shortcuts || palette || exportFor || printFor || dateFor || placeFor || slideshow || comparing || attention !== false) return
      const cmd = e.metaKey || e.ctrlKey
      const typing = e.target instanceof HTMLInputElement
      const id = cmd ? KEY_COMMANDS[e.key] : undefined
      if (id) command(id)
      else if (cmd && e.key === 'k') command('palette')
      else if (isMac ? e.metaKey && e.ctrlKey && e.key.toLowerCase() === 's' : e.ctrlKey && !e.shiftKey && e.key.toLowerCase() === 'b') command('sidebar')
      else if (cmd && e.key === 'a' && !typing) setSelection(new Set(shown.map((c) => c.id)))
      else if (e.key === 'Escape' && selection.size && !typing) setSelection(new Set())
      else if (e.key === 'Escape' && trail.length && !typing) back()
      else if (e.key === 'Escape' && similarTo && !typing) setSimilarTo(null)
      else if (!cmd && !e.altKey && !typing && markTarget().length && markFor(e.key, markTarget()[0].rating ?? 0)) {
        const targets = markTarget()
        void mark(
          targets.map((c) => c.id),
          markFor(e.key, targets.every((c) => c.rating === targets[0].rating) ? (targets[0].rating ?? 0) : -1)!,
        )
      }
      else if (e.altKey && !cmd && e.code === 'KeyC' && !typing && selection.size >= 2 && selection.size <= 4) setComparing(cardsOf([...selection]))
      else if (e.key === ' ' && !typing && selection.size > 1) playSlideshow()
      else if ((e.key === ' ' || e.key === 'Enter') && !typing) {
        const i = Number((document.activeElement as HTMLElement | null)?.dataset.index)
        if (Number.isFinite(i)) openAt(i)
        else return
      } else return
      e.preventDefault()
    }
    window.addEventListener('keydown', key)
    return () => window.removeEventListener('keydown', key)
  })

  // ---------- derived ----------

  const terms = useMemo(() => termsOf(query, result?.exact ?? []), [query, result])
  const openImport = view.kind === 'import' ? (importBatches.find((b) => b.id === view.id) ?? null) : null
  const viewName =
    NAMES[view.kind] ??
    (view.kind === 'album'
      ? (albums.find((a) => a.id === view.id)?.name ?? 'Album')
      : view.kind === 'import'
        ? (openImport?.name ?? 'Import')
        : (view.kind === 'folder' && sources?.find((s) => s.id === view.id)?.name) || 'Folder')
  /** The city whose photos are showing (opened from Places). */
  const openCity = searching && Array.isArray(places) ? (places.find((c) => placeQuery(c) === query.trim()) ?? null) : null
  /** The named person whose photos are showing (opened from People). */
  const openNamed = searching && Array.isArray(people) ? (people.find((p) => p.name !== null && personQuery(p.name) === query.trim()) ?? null) : null
  const openPersonId = similarTo ? (similarTo.person ?? null) : (openNamed?.id ?? null)
  const openType = searching ? (media.find(([t]) => MEDIA[t].query === query.trim())?.[0] ?? null) : null
  // ---------- kept in the sidebar ----------

  const [pins, setPins] = useState(() => readPins(localStorage))
  const pinOrUnpin = (pin: Pin) => {
    const next = togglePin(pins, pin)
    savePins(localStorage, next)
    setPins(next)
  }
  const pinEntry = (pin: Pin) => ({ label: pins.includes(pin) ? 'Remove from Sidebar' : 'Show in Sidebar', icon: 'sidebar' as const, run: () => pinOrUnpin(pin) })
  const importMenu = (b: ImportBatch, e: MouseEvent) =>
    setMenu({
      x: e.clientX,
      y: e.clientY,
      entries: [
        { label: 'Rename', icon: 'pencil', run: () => setRenamingImport(b.id) },
        ...(b.path ? [{ label: revealLabel, icon: 'reveal' as const, run: () => api.reveal(b.path!).catch((err) => toast(String(err))) }] : []),
        pinEntry(`import:${b.id}`),
        'separator',
        { label: b.removable ? 'Remove Import…' : 'Remove from Imports…', icon: 'trash', danger: true, run: () => void removeImport(b) },
      ],
    })
  const openCityPhotos = (c: City) => openSmartAlbum({ id: -1, name: c.city, query: placeQuery(c) })
  const openMediaType = (t: MediaType) => openSmartAlbum({ id: -1, name: MEDIA[t].label, query: MEDIA[t].query })
  /** What is pinned and still there: a tag nobody uses now comes back with its next photo. */
  const pinned = pins.flatMap((pin): Pinned[] => {
    const menu = (e: MouseEvent) => setMenu({ x: e.clientX, y: e.clientY, entries: [pinEntry(pin)] })
    const [kind, id] = [pin.split(':')[0], pin.slice(pin.indexOf(':') + 1)]
    if (kind === 'media') {
      const m = media.find(([t]) => t === id)
      return m ? [{ key: pin, icon: MEDIA[m[0]].icon, label: MEDIA[m[0]].label, count: m[1], on: !similarTo && openType === m[0], onOpen: () => void openMediaType(m[0]), onMenu: menu }] : []
    }
    if (kind === 'tag') {
      const t = tags.find(([x]) => x === id)
      return t ? [{ key: pin, icon: 'tag', label: t[0], count: t[1], on: !similarTo && openTagged === t[0], onOpen: () => void openTag(t[0]), onMenu: menu }] : []
    }
    if (kind === 'import') {
      const b = importBatches.find((x) => String(x.id) === id)
      const naming = !!b && renamingImport === b.id && view.kind !== 'collections'
      return b ? [{ key: pin, icon: IMPORT_ICON[b.kind], label: b.name, count: b.count, on: !searching && view.kind === 'import' && view.id === b.id, onOpen: () => goTo({ kind: 'import', id: b.id }), onMenu: (e) => importMenu(b, e), onRename: naming ? (name) => void renameImport(b.id, name) : undefined }] : []
    }
    const page = kind as CollectionKind | 'hidden'
    if (page === 'hidden' && !overview?.hidden) return []
    const icon = ({ people: 'person', places: 'pin', memories: 'calendar', themes: 'themes', duplicates: 'copy', hidden: 'hidden' } as const)[page]
    return [{ key: pin, icon, label: NAMES[page]!, count: page === 'hidden' ? overview?.hidden : undefined, on: !searching && view.kind === page, onOpen: () => goTo({ kind: page }), onMenu: menu }]
  })


  const title = similarTo ? (similarTo.title ?? 'Similar') : openType ? MEDIA[openType].label : openSmart ? openSmart.name : openTagged ? `#${openTagged}` : openCity ? openCity.city : openNamed ? (openNamed.name ?? 'Person') : searching ? 'Results' : viewName
  const shownRange = grouped && inView && shown[inView[0]] && shown[inView[1]] ? [dateOf(shown[inView[1]]), dateOf(shown[inView[0]])] : null
  /** The search without its filters, which the chips already show. */
  const asked = filtersIn(query)
  const filtered = Object.keys(asked.filters).length > 0
  const subtitle = similarTo
    ? (similarTo.subtitle ?? `${count(similarTo.cards.length)} alike in look or meaning`)
    : searching
    ? found
      ? openCity
        ? `${count(found.cards.length)} · ${openCity.country}`
        : openSmart || openTagged || openType || openNamed
        ? count(found.cards.length)
        : found.closest
        ? `Closest matches for “${asked.words}”`
        : asked.words
        ? `${count(found.cards.length)} for “${asked.words}”`
        : count(found.cards.length)
      : 'Searching…'
    : at !== 'all'
    ? [...new Set([months[months.length - 1][0], months[0][0]].map((m) => m.slice(0, 4)))].join(' – ')
    : view.kind === 'collections'
    ? ''
    : view.kind === 'duplicates'
      ? Array.isArray(dupes)
        ? `${dupes.length.toLocaleString()} ${dupes.length === 1 ? 'group' : 'groups'}`
        : dupes === null
          ? 'Checking…'
          : ''
      : view.kind === 'memories'
      ? Array.isArray(memories)
        ? `${memories.length.toLocaleString()} ${memories.length === 1 ? 'memory' : 'memories'}`
        : ''
      : view.kind === 'themes'
      ? Array.isArray(themes)
        ? `${themes.length.toLocaleString()} ${themes.length === 1 ? 'theme' : 'themes'}`
        : ''
      : view.kind === 'people'
      ? Array.isArray(people)
        ? `${people.filter((p) => !p.hidden).length.toLocaleString()} ${people.filter((p) => !p.hidden).length === 1 ? 'person' : 'people'}`
        : ''
      : view.kind === 'places'
      ? Array.isArray(places)
        ? `${places.length.toLocaleString()} ${places.length === 1 ? 'place' : 'places'}`
        : ''
      : view.kind === 'import'
      ? openImport
        ? `${importedOn(openImport.at)} · ${count(cards.length, more)}`
        : count(cards.length, more)
      : shownRange
        ? dayRange.formatRange(shownRange[0] < shownRange[1] ? shownRange[0] : shownRange[1], shownRange[0] < shownRange[1] ? shownRange[1] : shownRange[0])
        : view.kind === 'all' && overview
          ? count(overview.images)
          : count(cards.length, more)
  // People and places are read the first time they are wanted here.
  const readForSearch = () => {
    if (!Array.isArray(people)) api.people().then(setPeople, () => {})
    if (!Array.isArray(places)) api.places().then(setPlaces, () => {})
  }
  useEffect(() => {
    if (searching) readForSearch()
    // eslint-disable-next-line react-hooks/exhaustive-deps -- once as a search opens
  }, [searching])
  const searchField = (
    <SearchField
      ref={searchRef}
      value={query}
      busy={busy}
      suggestions={{
        people: Array.isArray(people) ? people : [],
        places: Array.isArray(places) ? places : [],
        ready: !!models?.ready && !!overview && overview.seen > 0,
        settled: !status.running,
        onPerson: (p) => void openPerson(p),
        onPlace: (c) => void openCityPhotos(c),
      }}
      onOpen={readForSearch}
      onChange={onQuery}
      onCommit={remember}
    />
  )
  const noSources = sources !== null && sources.length === 0
  useEffect(() => {
    // Only set after awaiting the backend.
    if (noSources) api.suggestedFolders().then(setSuggested, () => setSuggested([]))
  }, [noSources])
  const sel = [...selection]
  const allSelFav = sel.length > 0 && sel.every((id) => shown.find((c) => c.id === id)?.favorite)

  return (
    <div
      className={['app', !side.open && 'side-closed', resizing && 'resizing', viewer && 'viewing'].filter(Boolean).join(' ')}
      style={{ '--sidebar-w': `${side.width}px` } as CSSProperties}
      onContextMenu={(e) => e.preventDefault()}
    >
      {!isMac && (
        <TitleBar>
          {searchField}
        </TitleBar>
      )}
      <Sidebar
        update={update}
        onUpdate={() => void api.installUpdate().catch((e) => toast(`Couldn’t update: ${String(e)}`, 5000))}
        compact={!isMac && !side.open}
        onSettings={isMac ? undefined : () => setSettings(true)}
        view={view}
        pinned={pinned}
        searching={searching}
        overview={overview}
        eta={eta}
        status={status}
        models={models && (!models.ready || download.running) ? { missingBytes: models.missingBytes, progress: download.progress, downloading: download.running, error: download.error } : undefined}
        onDownload={startDownload}
        onCancelDownload={() => void api.cancelDownload()}
        albums={albums}
        sources={sources ?? []}
        renaming={renaming}
        onView={goTo}
        onRename={onRename}
        onStartRename={setRenaming}
        smartAlbums={smartAlbums}
        openSmart={similarTo ? null : (openSmart?.id ?? null)}
        renamingSmart={renamingSmart}
        onSmart={(a) => void openSmartAlbum(a)}
        onRenameSmart={(id, name) => void onRenameSmart(id, name)}
        onStartRenameSmart={setRenamingSmart}
        onSmartMenu={(a, e) =>
          setMenu({
            x: e.clientX,
            y: e.clientY,
            entries: [
              { label: 'Rename', icon: 'pencil', run: () => setRenamingSmart(a.id) },
              { label: 'Delete Smart Album…', icon: 'trash', danger: true, run: () => void deleteSmartAlbum(a) },
            ],
          })
        }
        onAlbumMenu={(a, e) =>
          setMenu({
            x: e.clientX,
            y: e.clientY,
            entries: [
              { label: 'Rename', icon: 'pencil', run: () => setRenaming(a.id) },
              { label: 'Delete Album…', icon: 'trash', danger: true, run: () => void deleteAlbum(a) },
            ],
          })
        }
        onFolderMenu={(s, e) =>
          setMenu({
            x: e.clientX,
            y: e.clientY,
            entries: [
              { label: revealLabel, icon: 'reveal', run: () => api.reveal(s.path).catch((err) => toast(String(err))) },
              { label: 'Rescan', icon: 'refresh', run: () => void api.startIndex() },
              'separator',
              { label: 'Remove from Opal', icon: 'trash', danger: true, run: () => void removeFolder(s) },
            ],
          })
        }
        onAddFolder={() => void addFolder()}
        onAddMenu={
          isMac
            ? undefined
            : (e) => {
                const r = (e.currentTarget as Element).getBoundingClientRect()
                setMenu({
                  x: r.left,
                  y: r.bottom + 4,
                  entries: [
                    { label: 'Add Folder…', icon: 'plus', shortcut: 'Ctrl+O', run: () => void addFolder() },
                    { label: 'Import from Camera or Phone…', icon: 'download', shortcut: 'Ctrl+Shift+I', run: () => void importFrom() },
                    'separator',
                    { label: 'Move from Google Photos…', icon: 'download', run: () => setGooglePhotos(true) },
                  ],
                })
              }
        }
        onPause={() => void api.cancelIndex()}
        onResume={() => void api.startIndex()}
        onAttention={openAttention}
      />
      <div
        className="side-handle"
        role="separator"
        aria-orientation="vertical"
        aria-label="Resize sidebar"
        onPointerDown={resizeSidebar}
        onDoubleClick={() => {
          setSide({ open: true, width: SIDEBAR_DEFAULT })
          store('opal.sidebar.width', SIDEBAR_DEFAULT)
          store('opal.sidebar.open', true)
        }}
      />
      <button
        className="side-toggle"
        onClick={toggleSidebar}
        aria-label={side.open ? 'Collapse navigation' : 'Expand navigation'}
        aria-expanded={side.open}
        title={isMac ? `${side.open ? 'Hide' : 'Show'} sidebar (⌃⌘S)` : `${side.open ? 'Collapse' : 'Expand'} navigation (Ctrl+B)`}
      >
        <Icon name={isMac ? 'sidebar' : 'menu'} />
      </button>

      <main className="content">
        {/* What a screen reader hears after a change it can't see: the selection count, then a search's result count. */}
        <div className="sr-only" aria-live="polite">
          {selection.size ? `${selection.size.toLocaleString()} selected` : searching && result ? subtitle : ''}
        </div>
        <div ref={topbar} className={scrolled ? 'topbar scrolled' : 'topbar'}>
        <Toolbar
          title={title}
          subtitle={subtitle}
          zoom={zoom}
          selected={selection.size}
          onBack={trail.length ? back : similarTo ? () => setSimilarTo(null) : undefined}
          onViewOptions={
            at !== 'all' || searching || similarTo || (PAGES.has(view.kind) && view.kind !== 'themes')
              ? undefined
              : view.kind === 'themes'
              ? (r) =>
                  setMenu({
                    x: r.right - 200,
                    y: r.bottom + 6,
                    entries: [
                      {
                        label: 'Show Hidden Themes',
                        icon: 'themes',
                        run: () =>
                          void api.unhideThemes().then((n) => {
                            toast(n === 0 ? 'No hidden themes' : n === 1 ? '1 theme shown again' : `${n} themes shown again`)
                            if (n > 0) load(view, sort, true)
                          }),
                      },
                    ],
                  })
              : (r) => {
                  const pick = (label: string, next: Sort) => ({
                    label,
                    icon: sort.kind === next.kind ? ('check' as const) : undefined,
                    run: () => setSort(next),
                  })
                  const look = (label: string, next: Layout) => ({
                    label,
                    icon: layout === next ? ('check' as const) : undefined,
                    run: () => chooseLayout(next),
                  })
                  setMenu({
                    x: r.right - 200,
                    y: r.bottom + 6,
                    entries: [
                      pick('Newest First', { kind: 'newest' }),
                      pick('Oldest First', { kind: 'oldest' }),
                      pick('Recently Added', { kind: 'added' }),
                      'separator',
                      { label: 'Shuffle', icon: 'refresh', run: () => setSort({ kind: 'shuffle', seed: Math.floor(Math.random() * 4294967295) }) },
                      'separator',
                      look('Justified Grid', 'justified'),
                      look('Square Grid', 'square'),
                      look('Details List', 'list'),
                    ],
                  })
                }
          }
          center={
            timeline && ownPhotos ? (
              <Segmented label="Look at the library by" value={at} choices={[['years', 'Years'], ['months', 'Months'], ['all', 'All']] as const} onChange={(l) => void goLevel(l)} />
            ) : undefined
          }
          sizes={at === 'all' && !(PAGES.has(view.kind) && ownPhotos)}
          search={isMac && searchField}
          onZoom={setZoom}
          onClearSelection={() => setSelection(new Set())}
          selectionActions={
            <div className="glass group labeled">
              <button title={allSelFav ? 'Unfavorite' : 'Favorite'} onClick={() => void setFavorite(sel, !allSelFav)}>
                <Icon name="heart" filled={allSelFav} />
                <span className="lbl">{allSelFav ? 'Unfavorite' : 'Favorite'}</span>
              </button>
              <button title="Add to Album"
                onClick={(e) => {
                  const r = e.currentTarget.getBoundingClientRect()
                  setMenu({ x: r.left, y: r.bottom + 6, entries: albumEntries(sel) })
                }}
              >
                <Icon name="album" />
                <span className="lbl">Add to Album</span>
              </button>
              {view.kind === 'album' && !searching && (
                <button title="Remove" onClick={() => void removeFromAlbum(sel)}>
                  <Icon name="minus" />
                  <span className="lbl">Remove</span>
                </button>
              )}
              {openPersonId !== null && (
                <button title="Not This Person" onClick={() => void removeFromPerson(sel)}>
                  <Icon name="minus" />
                  <span className="lbl">Not This Person</span>
                </button>
              )}
              {similarTo?.theme && (
                <button title="Remove from Theme" onClick={() => void removeFromTheme(sel)}>
                  <Icon name="minus" />
                  <span className="lbl">Remove from Theme</span>
                </button>
              )}
              {tagging ? (
                <input
                  className="sel-tag"
                  autoFocus
                  placeholder="Tags, separated by commas"
                  aria-label="Tags for the selected items"
                  list="all-tags"
                  onKeyDown={(e) => {
                    if (e.key === 'Enter') void tagSelection(sel, e.currentTarget.value)
                    if (e.key === 'Escape') setTagging(false)
                    e.stopPropagation()
                  }}
                  onBlur={(e) => void tagSelection(sel, e.currentTarget.value)}
                />
              ) : (
                <button title="Tag" onClick={() => setTagging(true)}>
                  <Icon name="tag" />
                  <span className="lbl">Tag</span>
                </button>
              )}
              <datalist id="all-tags">
                {tags.map(([t]) => (
                  <option key={t} value={t} />
                ))}
              </datalist>
              <button title="Copy Text" onClick={() => void doCopyText(sel)}>
                <Icon name="copy" />
                <span className="lbl">Copy Text</span>
              </button>
              {sel.length >= 2 && sel.length <= 4 && (
                <button onClick={() => setComparing(cardsOf(sel))} title={isMac ? 'Compare (⌥C)' : 'Compare (Alt+C)'}>
                  <Icon name="compare" />
                  <span className="lbl">Compare</span>
                </button>
              )}
              <button onClick={(e) => void doShare(sel, e.currentTarget, isMac ? e.altKey : e.shiftKey)} title={shareTip(isMac)}>
                <Icon name="share" />
                <span className="lbl">Share</span>
              </button>
              <button title="Export" onClick={openExport}>
                <Icon name="export" />
                <span className="lbl">Export</span>
              </button>
            </div>
          }
        />

        {similarTo?.theme && similarTo.cards.length > 0 && (
          <div className="filters" role="group" aria-label="Theme actions">
            <button className="chip save-smart" onClick={() => void keepThemeAsAlbum(similarTo.theme!, similarTo.cards.map((c) => c.id))} title="Make an album of these photos, yours to rename and change">
              <Icon name="album" />
              Keep as Album
            </button>
          </div>
        )}
        {searching && !noSources && (
          <Filters
            query={query}
            onQuery={onQuery}
            understood={result?.understood ?? []}
            people={Array.isArray(people) ? people : []}
            places={Array.isArray(places) ? places : []}
            media={media}
            sources={sources ?? []}
            onMenu={setMenu}
            onSave={openSmart || !result ? undefined : () => void saveSmartAlbum()}
          />
        )}
        </div>

        <div ref={scroller} className={timeline && at === 'all' ? 'scroller with-timeline' : 'scroller'} style={{ paddingTop: topH }} onScroll={(e) => setScrolled(e.currentTarget.scrollTop > 2)} tabIndex={-1}>
          {noSources ? (
            <Welcome dropping={dropping} suggested={suggested} onAdd={(from) => void addFolder(from)} />
          ) : searching && searchError && models && !models.ready ? (
            <Setup
              missingBytes={models.missingBytes}
              progress={download.progress}
              downloading={download.running}
              error={download.error}
              onDownload={startDownload}
              onCancel={() => void api.cancelDownload()}
            />
          ) : view.kind === 'collections' && ownPhotos ? (
            <Collections
              memories={memories}
              people={people}
              places={places}
              themes={themes}
              media={media}
              imports={importBatches}
              tags={tags}
              duplicates={Array.isArray(dupes) ? dupes.length : null}
              hidden={overview?.hidden ?? 0}
              failed={overview ? indexState(overview).failed : 0}
              pins={pins}
              renamingImport={renamingImport}
              onPage={(kind) => void enter(() => goTo({ kind }))}
              onMemory={(m) => void enter(() => openMemory(m))}
              onPerson={(p) => void enter(() => openPerson(p))}
              onPersonMenu={personMenu}
              onPlace={(c) => void enter(() => openCityPhotos(c))}
              onTheme={(t) => void enter(() => openTheme(t))}
              onThemeMenu={themeMenu}
              onMedia={(t) => void enter(() => openMediaType(t))}
              onTag={(t) => void enter(() => openTag(t))}
              onImport={(b) => void enter(() => goTo({ kind: 'import', id: b.id }))}
              onImportMenu={importMenu}
              onRenameImport={(id, name) => void renameImport(id, name)}
              onAttention={openAttention}
              onPin={pinOrUnpin}
              onPinMenu={(pin, e) => setMenu({ x: e.clientX, y: e.clientY, entries: [pinEntry(pin)] })}
            />
          ) : PAGES.has(view.kind) && ownPhotos ? (
            <CollectionPage
              kind={view.kind as CollectionKind}
              memories={memories}
              themes={themes}
              people={people}
              places={places}
              duplicates={dupes}
              indexing={status.running}
              noModels={!!models && !models.ready}
              onMemory={(m) => void enter(() => openMemory(m))}
              onTheme={(t) => void enter(() => openTheme(t))}
              onThemeMenu={themeMenu}
              onPerson={(p) => void enter(() => openPerson(p))}
              onNamePerson={(p, n) => void namePerson(p, n)}
              onPersonMenu={personMenu}
              onPlace={(c) => void enter(() => openCityPhotos(c))}
              onTrash={trashDuplicates}
            />
          ) : similarTo && similarTo.cards.length === 0 && !similarTo.title ? (
            <div className="nothing">
              <h2>Nothing similar yet</h2>
              <p>Opal finds similar photos once their words and look have been analyzed.{status.running && ' Indexing is still running.'}</p>
            </div>
          ) : searching && searchError ? (
            <div className="nothing">
              <h2>Search isn’t available yet</h2>
              <p>{searchError}</p>
            </div>
          ) : searching && result && result.cards.length === 0 && !busy ? (
            <div className="nothing">
              <h2>{openTagged ? `No photos tagged “${openTagged}”` : openSmart ? `Nothing in ${openSmart.name} yet` : asked.words ? `No results for “${asked.words}”` : 'No photos match'}</h2>
              <p>
                {filtered && asked.words && 'The filters above may leave out what you are after. '}
                Try describing it another way, or put words you remember in quotes, like <code>"happy birthday"</code>.
                {status.running && ' Some photos are still being indexed.'}
              </p>
              {filtered && asked.words && (
                <button className="btn" onClick={() => onQuery(asked.words)}>
                  Clear Filters
                </button>
              )}
            </div>
          ) : !searching && !similarTo && cards.length === 0 && !more ? (
            <div className="nothing">
              <h2>{view.kind === 'favorites' ? 'No favorites yet' : view.kind === 'album' ? 'This album is empty' : view.kind === 'import' ? 'Nothing left from this import' : 'Nothing here yet'}</h2>
              <p>
                {view.kind === 'favorites'
                  ? 'Press F on any photo, or choose Favorite from its menu.'
                  : view.kind === 'album'
                    ? 'Select photos and choose Add to Album.'
                    : view.kind === 'import'
                      ? 'Its photos were moved or removed.'
                      : status.running
                      ? 'Photos appear here as they are found.'
                      : 'Add a photo folder to get started.'}
              </p>
            </div>
          ) : at !== 'all' ? (
            chapters &&
            (at === 'years' ? (
              <Years chapters={chapters} onEnter={(m, p) => void goLevel('months', m, p)} onPhoto={openCover} hiddenId={viewed?.id ?? null} />
            ) : (
              <Months chapters={chapters} scroller={scroller} onEnter={(m, p) => void goLevel('all', m, p)} onPhoto={openCover} hiddenId={viewed?.id ?? null} />
            ))
          ) : (
            <Grid
              cards={shown}
              group={grouped ? 'day' : 'none'}
              layout={layout}
              rowHeight={rowHeightOf(zoom)}
              features={features && zoom > 0 && !searching && !similarTo}
              following={following}
              slide={slide}
              selection={selection}
              hiddenId={viewed?.id ?? null}
              showWhy={searching}
              openBurst={openBurst?.id ?? null}
              onBurst={toggleBurst}
              scroller={scroller}
              onTile={onTile}
              onOpen={(i) => openAt(i)}
              onToggle={(id) => {
                setSelection((s) => toggle(s, id))
                setAnchor(id)
              }}
              onToggleDay={(ids) =>
                setSelection((s) => {
                  const all = ids.every((id) => s.has(id))
                  const next = new Set(s)
                  ids.forEach((id) => (all ? next.delete(id) : next.add(id)))
                  return next
                })
              }
              onFavorite={(c) => void setFavorite([c.id], !c.favorite)}
              onSelect={setSelection}
              onContext={tileMenu}
              onInView={setInView}
              scrollTo={scrollTo}
              breaks={breaks}
              moreAbove={ownPhotos && start > 0}
              onStart={ownPhotos && start > 0 ? () => void photos.above(view, sort, months) : undefined}
              onEnd={ownPhotos && more ? () => void photos.below(view, sort) : undefined}
            />
          )}
          {searching && !similarTo && !searchError && !!found?.weaker && (
            <button className="weaker" onClick={() => setWeakerToo(true)}>
              {found.weaker === 1 ? 'Show 1 weaker match' : `Show ${found.weaker.toLocaleString()} weaker matches`}
            </button>
          )}
        </div>
        {timeline && at === 'all' && <Scrubber top={topH} months={months} position={inView && monthTotal ? Math.min(1, (start + inView[0]) / monthTotal) : 0} onJump={(month) => void jumpTo(month)} />}
      </main>

      {viewer && viewed && (
        <Viewer
          cards={shown}
          index={viewing}
          origin={viewer.origin}
          terms={terms}
          backLabel={title}
          albums={albums}
          infoOpen={infoOpen}
          onInfo={(o) => {
            setInfoOpen(o)
            store('opal.details', o)
          }}
          onIndex={(index) => setViewer((v) => v && { ...v, index, id: shown[index].id })}
          onClosed={() => setViewer(null)}
          onFavorite={(c) => void setFavorite([c.id], !c.favorite)}
          onMark={(c, m) => void mark([c.id], m)}
          onRotate={(c, q) => void rotate([c], q)}
          onAdjustDate={(c) => setDateFor([c])}
          onAdjustPlace={(c) => setPlaceFor([c])}
          hiddenView={view.kind === 'hidden'}
          onHide={(c) => void setHidden([c.id], view.kind !== 'hidden')}
          onEdit={(c, crop, adjust) => {
            const was = { crop: c.crop ?? null, adjust: c.adjust ?? ([0, 0, 0, 0] as [number, number, number, number]) }
            const cropped = JSON.stringify(was.crop) !== JSON.stringify(crop)
            const adjusted = JSON.stringify(was.adjust) !== JSON.stringify(adjust)
            if (!cropped && !adjusted) return
            // One after the other, so the card that comes back carries both.
            const apply = async (to: { crop: typeof crop; adjust: typeof adjust }) => {
              let next: Card | null = null
              if (cropped) next = await api.setCrop(c.id, to.crop)
              if (adjusted) next = await api.setAdjust(c.id, to.adjust)
              if (next) replaceCard(next)
            }
            apply({ crop, adjust }).then(
              () => undo.push({ label: cropped && adjusted ? 'Edit' : cropped ? 'Crop' : 'Adjust', undo: () => apply(was), redo: () => apply({ crop, adjust }) }),
              (e) => toast(String(e)),
            )
          }}
          knownTags={tags.map(([t]) => t)}
          onTagsChanged={() => void api.allTags().then(setTags)}
          onOpenTag={openTag}
          onOpenPerson={(who) => void openPerson(who)}
          onCopyText={(ids) => void doCopyText(ids)}
          onCopyImage={(c) => void doCopyImage(c)}
          onMenu={(x, y, entries) => setMenu({ x, y, entries })}
          albumEntries={albumEntries}
          onShowSimilar={(c) => void showSimilar(c)}
          onOpenSimilar={(c, cards, index) => void showSimilar(c, { cards, index })}
          toast={toast}
          record={(e) => undo.push(e)}
          onExport={(c) => setExportFor([c])}
          onShare={(c, el, originals) => void doShare([c.id], el, originals)}
          onSlideshow={(c) => playSlideshow(c)}
          onPrint={(c) => setPrintFor([c])}
          rev={rev}
        />
      )}

      <Exit>{palette && (
        <Palette
          commands={paletteCommands}
          onSearch={(q) => {
            setViewer(null)
            onQuery(q)
          }}
          onClose={() => setPalette(false)}
        />
      )}</Exit>

      <Exit>{settings && attention === false && (
        <SettingsSheet
          page={settingsPage}
          onPage={setSettingsPage}
          overview={overview}
          sources={sources ?? []}
          theme={theme}
          onTheme={setTheme}
          features={features}
          onFeatures={(on) => {
            setFeatures(on)
            store('opal.features', on)
          }}
          layout={layout}
          onLayout={chooseLayout}
          zoom={zoom}
          onZoom={setZoom}
          details={infoOpen}
          onDetails={(o) => {
            setInfoOpen(o)
            store('opal.details', o)
          }}
          settings={prefs}
          onSetting={(key, value) => {
            setPrefs((x) => x && { ...x, [key]: value })
            api
              .setSetting(key, value)
              .then(() => {
                if (key === 'stackBursts') {
                  setOpenBurst(null)
                  void load(view, sort, true)
                }
              })
              .catch((e) => {
                toast(String(e))
                api.settings().then(setPrefs, () => {})
              })
          }}
          system={system}
          download={download}
          onModelPack={(id) => {
            api
              .setModelPack(id)
              .then(() => Promise.all([api.systemInfo().then(setSystem), api.modelStatus().then(setModels)]))
              .catch((e) => toast(String(e)))
          }}
          onCustomModels={async () => {
            const dir = await api.pickFolder('Choose a folder of models')
            if (!dir) return
            try {
              await api.useCustomModels(dir)
              toast('Now searching with your own models')
              await Promise.all([api.systemInfo().then(setSystem), api.modelStatus().then(setModels)])
            } catch (e) {
              toast(String(e))
            }
          }}
          onRemovePack={(id) => {
            api
              .removeModelPack(id)
              .then((freed) => {
                toast(`Freed ${(freed / 1e9).toFixed(1)} GB`)
                return api.systemInfo().then(setSystem)
              })
              .catch((e) => toast(String(e)))
          }}
          onAddFolder={() => void addFolder()}
          onRemoveFolder={(s) => void removeFolder(s)}
          onRescan={() => {
            api.startIndex()
            toast('Rescanning folders')
          }}
          onPause={() => void api.cancelIndex()}
          onResume={() => void api.startIndex()}
          onReveal={(path) => api.reveal(path).catch((err) => toast(String(err)))}
          onShortcuts={() => {
            setSettings(false)
            setShortcuts(true)
          }}
          onWelcome={() => {
            setSettings(false)
            setWelcomeAgain(true)
          }}
          onAttention={openAttention}
          onCopyDiagnostics={copyDiagnostics}
          onClose={() => setSettings(false)}
        />
      )}</Exit>
      <Exit>{shortcuts && <ShortcutsSheet onClose={() => setShortcuts(false)} />}</Exit>
      {(welcomeAgain || (!welcomed && sources?.length === 0)) && (
        <WelcomeSheet
          missingBytes={models?.missingBytes ?? 0}
          onContinue={() => {
            localStorage.setItem('opal.welcomed', '1')
            setWelcomed(true)
            setWelcomeAgain(false)
            if (models && models.missingBytes > 0 && !download.running) startDownload()
          }}
        />
      )}
      <Exit>{attention !== false && (
        <AttentionSheet
          failures={attention}
          toast={toast}
          onClose={() => setAttention(false)}
          onRetry={(ids) => {
            api.retryFailed(ids).then(
              () => {
                toast(ids?.length === 1 ? 'Trying again' : 'Trying all again')
                setAttention((a) => (a && ids ? a.filter((f) => !ids.includes(f.id)) : []))
                refreshMeta()
              },
              (e) => toast(String(e)),
            )
          }}
        />
      )}</Exit>

      <Exit>{menu && <Menu x={menu.x} y={menu.y} entries={menu.entries} onClose={() => setMenu(null)} />}</Exit>

      {!isMac && <WindowControls />}

      {comparing && (
        <Compare
          cards={comparing}
          onMark={(c, m) => void mark([c.id], m)}
          onClose={() => setComparing(null)}
          onOpen={(c) => {
            setComparing(null)
            const at = shown.findIndex((x) => x.id === c.id)
            if (at >= 0) openAt(at)
          }}
        />
      )}

      {slideshow && <Slideshow cards={slideshow.cards} start={slideshow.start} onEnd={endSlideshow} />}

      <Exit>{printFor && <PrintSheet cards={printFor} onClose={() => setPrintFor(null)} />}</Exit>
      <Exit>{dateFor && <DateSheet cards={dateFor} onDone={(by) => void shiftDates(dateFor, by)} onClose={() => setDateFor(null)} />}</Exit>
      <Exit>{placeFor && <PlaceSheet cards={placeFor} onDone={(at) => void setPlace(placeFor, at)} onClose={() => setPlaceFor(null)} />}</Exit>
      <Exit>{googlePhotos && <GooglePhotosSheet onClose={() => setGooglePhotos(false)} onAddFolder={() => (setGooglePhotos(false), void addFolder())} />}</Exit>
      <Exit>{importAsk && <ImportSheet from={importAsk.from} name={importAsk.name} icon={importAsk.icon} onClose={() => setImportAsk(null)} onImport={() => void runImport(importAsk.run)} />}</Exit>
      <Exit>{exportFor && <ExportSheet cards={exportFor} onClose={() => setExportFor(null)} onExport={(o, dest) => void runExport(exportFor, o, dest)} />}</Exit>

      {exporting && (
        <div className="import-bar" role="status">
          <span>{`Exporting ${Math.min(exporting[0] + 1, exporting[1]).toLocaleString()} of ${exporting[1].toLocaleString()}`}</span>
          <progress max={Math.max(exporting[1], 1)} value={exporting[0]} aria-label="Export progress" />
          <button onClick={() => void api.cancelExport()}>Stop</button>
        </div>
      )}

      {importing && (
        <div className="import-bar" role="status">
          <span>{importing[1] ? `Importing ${importing[0].toLocaleString()} of ${importing[1].toLocaleString()}` : 'Getting ready to import…'}</span>
          <progress max={Math.max(importing[1], 1)} value={importing[0]} aria-label="Import progress" />
          <button onClick={() => void api.cancelImport()}>Stop</button>
        </div>
      )}

      <div className={toastMsg ? 'toast show' : 'toast'} role="status">
        {toastMsg}
        {toastMsg && toastAction && (
          <button
            className="toast-undo"
            onClick={() => {
              setToastMsg(null)
              toastAction.run()
            }}
          >
            {toastAction.label}
          </button>
        )}
      </div>
    </div>
  )
}
