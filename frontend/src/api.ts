import type { Flag } from './lib/marks'
import { convertFileSrc, invoke } from '@tauri-apps/api/core'
import { listen } from '@tauri-apps/api/event'
import { isMac } from './lib/platform'

export type Matched = 'words' | 'meaning' | 'look' | 'mood'

/** How photos are exported (see DESIGN.md, Export). */
export interface ExportOptions {
  format: 'original' | 'jpeg' | 'png'
  quality: number
  /** Longest edge in pixels; null is full size. */
  longEdge: number | null
  edits: boolean
  location: boolean
  metadata: boolean
  naming: 'original' | 'date' | 'title'
  title: string
  liveVideo: boolean
  /** With originals: a JPEG's RAW goes beside it. */
  raw: boolean
}

export interface Exported {
  written: number
  /** The first file written, to show in Finder or Explorer. */
  first: string | null
  failed: string[]
  stopped: boolean
}

export interface Card {
  id: number
  thumb: string
  path: string
  name: string
  folder: string
  width: number
  height: number
  fullWidth: number
  fullHeight: number
  mtime: number
  /** When the photo was taken (EXIF or file name), Unix seconds; null when unknown. */
  taken?: number | null
  /** False when the web view cannot show the original (RAW; HEIC/TIFF on Windows): view it through `displayImage`. */
  webSafe?: boolean
  /** Videos play in the viewer; `duration` is their length in milliseconds. */
  video?: boolean
  duration?: number | null
  /** The file could not be decoded; its reason is in the attention list. */
  unreadable?: boolean
  favorite: boolean
  /** Stars 0–5. */
  rating?: number
  flag?: Flag
  matched: Matched[]
  /** A search result that is only among the closest there is; they come after all strong ones. */
  weak?: boolean
  /** For a Live Photo's still, its motion (a .MOV beside it). */
  live?: string | null
  /** For a JPEG a camera wrote beside its RAW: the RAW's path (the viewer can show it). */
  raw?: string
  /** A burst's cover: how many shots it stacks. */
  burst?: number
  /** A video found by one of its moments: that moment, in seconds. */
  at?: number
  /** `[x, y, w, h]` of the turned picture, when cropped. */
  crop?: [number, number, number, number] | null
  /** `[light, contrast, color, warmth]`, each −1 to 1; absent when as taken. */
  adjust?: [number, number, number, number]
}

/** A city to set as a photo's place. */
export interface Spot {
  city: string
  country: string
  lat: number
  lon: number
}

/** What a photo file says about itself. */
export interface Facts {
  make: string | null
  model: string | null
  lens: string | null
  fNumber: number | null
  exposure: string | null
  iso: number | null
  focalMm: number | null
  lat: number | null
  lon: number | null
  orientation: number
}

export type View =
  | { kind: 'all' }
  | { kind: 'favorites' }
  | { kind: 'recent' }
  | { kind: 'album'; id: number }
  | { kind: 'folder'; id: string }
  | { kind: 'import'; id: number }
  | { kind: 'hidden' }
  | { kind: 'duplicates' }
  | { kind: 'places' }
  | { kind: 'memories' }
  | { kind: 'themes' }
  | { kind: 'people' }
  | { kind: 'collections' }

export type MediaType = 'video' | 'screenshot' | 'raw' | 'pet'

/** Where imports copy to. */
export interface ImportTarget {
  path: string
  /** "Pictures ▸ Opal". */
  label: string
  /** False until a folder is chosen: `path` is then the suggestion. */
  chosen: boolean
  online: boolean
}

export type ImportFrom = { kind: 'folder'; path: string } | { kind: 'phone'; id: string } | { kind: 'photos' }

/** What an import would copy, told before it copies. */
export interface Survey {
  count: number
  bytes: number | null
  /** Brought in by an earlier import, when that can be told before copying. */
  already: number | null
  /** Free space where the import goes. */
  free: number | null
}

/** One import in the sidebar's Imports. */
export interface ImportBatch {
  id: number
  kind: 'phone' | 'photos' | 'card' | 'folder'
  name: string
  /** Unix seconds. */
  at: number
  count: number
  /** One of its photos, for Show in Finder. */
  path: string | null
  /** How many files Remove Import moves to the Trash; null for an import from before Imports existed. */
  removable: number | null
}

export interface Phone {
  id: string
  name: string
}

export interface ImportReport {
  copied: number
  /** Already in the library (or copied by an earlier import). */
  already: number
  /** "file: why" for each file that could not be copied. */
  failed: string[]
  /** Stopped by the user; what was copied stays. */
  stopped: boolean
  /** Its entry in Imports, when it brought anything in. */
  import: number | null
}

/** Geotagged photos in one city. */
/** Someone found in the photos (faces grouped on this computer). */
export interface Person {
  id: number
  /** Null until the user names them. */
  name: string | null
  hidden: boolean
  photos: number
  /** A small square picture of their clearest face. */
  face: string
}

export interface City {
  city: string
  country: string
  /** ISO country code. */
  cc: string
  count: number
  lat: number
  lon: number
  cover: Card | null
}

/** This week in a past year, or a trip away from home. */
/** A scene, mood or subject that recurs in the library ("Golden hour", "Dogs", "Missing someone"). */
export interface PhotoTheme {
  title: string
  count: number
  cover: Card
  /** Its three best matches, the cover first. */
  covers: Card[]
}

/** A month of the library, with its best photos. */
export interface Chapter {
  /** `"2024-11"`. */
  month: string
  count: number
  covers: Card[]
  /** The city most of it was taken in. */
  place: string | null
}

export interface Memory {
  kind: 'this_week' | 'trip'
  title: string
  /** First and last capture time, Unix seconds. */
  start: number
  end: number
  ids: number[]
  coverCard: Card | null
}

export type Sort = { kind: 'newest' } | { kind: 'oldest' } | { kind: 'added' } | { kind: 'shuffle'; seed: number }

/** A saved search shown as an album. */
export interface SmartAlbum {
  id: number
  name: string
  query: string
}

/** A filter read from plain language ("last summer" → Summer 2026), shown as a removable chip. */
export interface Understood {
  what: 'date' | 'kind' | 'camera' | 'rating' | 'flag'
  label: string
  /** The words of the query it came from. */
  text: string
}

export interface SearchResult {
  cards: Card[]
  exact: string[]
  understood?: Understood[]
  /** Nothing matched strongly: these are only the closest there is. */
  closest?: boolean
  elapsedMs: number
}

/** A line of text in a photo; the box is in fractions of the upright image, origin top left. */
export interface TextLine {
  text: string
  x: number
  y: number
  w: number
  h: number
}

export interface Detail {
  card: Card
  text: string
  source: string
  size: number
  copies: string[]
  albums: number[]
  facts?: Facts | null
  /** "Paris, France", from the place in `facts`. */
  place?: string | null
  tags: string[]
  /** The people in it, left to right; unnamed ones have no name. */
  people: { id: number; name: string | null }[]
  /** The user's note; "" when none. */
  note: string
  /** The import that brought it in. */
  imported: { name: string; at: number; kind: ImportBatch['kind'] } | null
}

/** A copy of the library (albums, ratings, tags, notes, people), made once a day. */
export interface Backup {
  path: string
  /** Unix seconds. */
  takenAt: number
  bytes: number
  items: number
  albums: number
}

/** Something that happened to the library as Opal opened, to tell the user once. */
export interface StartupNotice {
  kind: 'restored' | 'recovered' | 'restoreFailed'
  /** When the backup used was made, Unix seconds. */
  takenAt: number
}

export interface DupGroup {
  cards: Card[]
  /** Ids suggested for the Trash; the rest are kept. */
  trash: number[]
}

export interface Album {
  id: number
  name: string
  count: number
  cover: string | null
}

export interface Source {
  id: string
  name: string
  path: string
  online: boolean
  lastScanAt: number | null
  /** New photos only in iCloud Drive, OneDrive or another cloud folder at the last scan: not downloaded. */
  cloudOnly: number
}

export interface IndexStatus {
  running: boolean
  phase: 'idle' | 'scanning' | 'reading' | 'understanding' | 'looking' | 'people' | 'themes' | 'switching'
  done: number
  total: number
  error: string | null
  /** Why indexing is waiting, e.g. "Paused on battery". */
  paused: string | null
}

export interface Overview {
  status: IndexStatus
  images: number
  read: number
  understood: number
  seen: number
  failed: number
  /** Hidden photos: the sidebar lists the Hidden album while there are some. */
  hidden: number
}

export interface ModelStatus {
  ready: boolean
  missingBytes: number
  dir: string
}

export interface DownloadEvent {
  file: string
  done: number
  total: number
  error: string | null
  finished: boolean
}

export interface Failure {
  id: number
  name: string
  path: string
  thumb: string | null
  stage: 'reading' | 'understanding' | 'looking' | 'people' | 'saving'
  reason: string
}

export type IndexSpeed = 'gentle' | 'balanced' | 'full'

export interface Settings {
  indexOnBattery: boolean
  /** Find faces and group them into people. */
  people: boolean
  useGpu: boolean
  indexSpeed: IndexSpeed
  /** Keep ratings, tags, notes and people in XMP sidecar files beside the photos. */
  xmpSidecars: boolean
  stackBursts: boolean
}

export interface ModelInfo {
  /** Short name of the job ("Meaning"). */
  title: string
  /** What the model does, in the user's terms. */
  role: string
  name: string
  repo: string
  bytes: number
  ready: boolean
}

/** A set of search models (Compact, Best) Opal can download and switch between. */
export interface SuggestedFolder {
  name: string
  path: string
  /** A cloud drive's folder: some photos may be online only. */
  cloud: boolean
}

export interface PackInfo {
  id: string
  name: string
  summary: string
  bytes: number
  downloaded: boolean
  /** What choosing it downloads (packs share files). */
  toDownload: number
  /** Being switched to: the active pack searches until this one has seen every photo. */
  switching: boolean
  /** Bytes on disk only this pack uses: what Remove frees. */
  onDisk: number
  active: boolean
  recommended: boolean
  /** Measured trade-offs (eval/indexing-speed.md): share of what Best finds, photos per minute, peak memory. */
  findsPct: number
  photosPerMin: number
  peakGb: number
}

export interface SystemInfo {
  version: string
  models: ModelInfo[]
  packs: PackInfo[]
  /** The folder of the user's own models, while those are in use. */
  customModels: string | null
  /** Free space where models are kept, when it can be told. */
  freeBytes: number | null
  modelsDir: string
  ocr: string
  /** "Core ML" / "DirectML", or null where none is built in. */
  accelerator: string | null
  cores: number
  memoryBytes: number
}

export interface WindowLook {
  /** Windows 11 draws Mica behind the window; otherwise the page paints its own background. */
  mica: boolean
  /** The user's accent colour (Windows), for light and dark surfaces. */
  accent: string | null
  accentDark: string | null
}

/** The native window, for our own title bar controls on Windows. */
export interface NativeWindow {
  minimize(): Promise<void>
  toggleMaximize(): Promise<void>
  close(): Promise<void>
  isMaximized(): Promise<boolean>
  /** Full screen on or off (the slideshow); `isFullscreen` says which it is now. */
  setFullscreen(on: boolean): Promise<void>
  isFullscreen(): Promise<boolean>
  /** Calls back on every resize (maximize, restore, snap); returns an unsubscribe function. */
  onResized(cb: () => void): () => void
  /** Native material (Mica, sidebar) follows the app's theme; null follows the system. */
  setTheme(theme: 'light' | 'dark' | null): Promise<void>
}

export interface Api {
  page(view: View, offset: number, limit: number, sort?: Sort): Promise<Card[]>
  /** Items per month (`"2024-11"`), newest first; the library and folders only. */
  months(view: View): Promise<[string, number][]>
  /** The same months, each with the photos to show it by. */
  chapters(view: View): Promise<Chapter[]>
  /** How many photos come before this one in a view; null when it isn't there. */
  position(view: View, id: number, sort?: Sort): Promise<number | null>
  search(query: string, limit: number): Promise<SearchResult>
  imageDetail(id: number): Promise<Detail>
  textLines(id: number): Promise<TextLine[]>
  /** A path the web view can show for this image: the original, or a JPEG copy made on first use. */
  /** With `whole`, an edited photo comes turned but not cropped (for changing the crop). */
  displayImage(id: number, whole?: boolean, raw?: boolean): Promise<string>
  /** Every shot of the burst `id` is the cover of, in the order they were taken. */
  burstMembers(id: number): Promise<Card[]>
  /** Crops a photo (`[x, y, w, h]` of the turned picture) or shows it whole (`null`); returns its new card. */
  setCrop(id: number, crop: [number, number, number, number] | null): Promise<Card>
  /** Sets light and color (`[light, contrast, color, warmth]`, each −1 to 1); returns the new card. */
  setAdjust(id: number, adjust: [number, number, number, number]): Promise<Card>
  /** Light and color Auto would pick for a photo, from its unedited picture (`[light, contrast, color, warmth]`). */
  autoAdjust(id: number): Promise<[number, number, number, number]>
  /** Opens the item in the system's default app. */
  openDefault(id: number): Promise<void>
  /** Writes a web view error into Opal's log. */
  logClient(message: string): Promise<void>
  similar(id: number, limit: number): Promise<Card[]>
  duplicates(): Promise<DupGroup[]>
  failures(): Promise<Failure[]>
  /** Queues every photo's sidecar files to be written; resolves with how many photos. */
  writeAllSidecars(): Promise<number>
  sidecarStatus(): Promise<{ pending: number; failing: number }>
  setNote(id: number, note: string): Promise<void>
  backups(): Promise<Backup[]>
  backUpNow(): Promise<Backup>
  /** Restarts Opal with the library as it was in `path`. */
  restoreBackup(path: string): Promise<void>
  revealBackups(): Promise<void>
  startupNotice(): Promise<StartupNotice | null>
  retryFailed(ids?: number[]): Promise<void>
  diagnostics(): Promise<string>
  /** The first line of the last crash, if Opal quit unexpectedly since it was last shown. */
  crashNotice(): Promise<string | null>
  /** GitHub builds: the version downloaded and waiting for a restart, else null (always null in store builds). */
  updateReady(): Promise<string | null>
  /** Installs it and starts the new version. */
  installUpdate(): Promise<void>
  onUpdateReady(cb: (version: string) => void): () => void
  forgetCrash(): Promise<void>
  settings(): Promise<Settings>
  setSetting<K extends keyof Settings>(key: K, value: Settings[K]): Promise<void>
  systemInfo(): Promise<SystemInfo>
  windowLook(): Promise<WindowLook>
  /** macOS: SF Symbols by name, as PNG data URLs; names this system lacks are left out. Empty elsewhere. */
  symbols(names: string[]): Promise<Record<string, string>>
  window: NativeWindow
  trashDuplicates(groups: number[][]): Promise<number>
  setFavorite(ids: number[], on: boolean): Promise<void>
  /** Hides photos from everything but the Hidden album (`on`), or shows them again. */
  setHidden(ids: number[], on: boolean): Promise<void>
  setRating(ids: number[], stars: number): Promise<void>
  /** Turns photos a quarter at a time (positive is clockwise); returns their new cards. Videos stay as they are. */
  rotate(ids: number[], quarters: number): Promise<Card[]>
  setFlag(ids: number[], flag: Flag): Promise<void>
  /** Moves capture times by `by` seconds (several keep their order); returns the new cards. Survives a rescan. */
  shiftDates(ids: number[], by: number): Promise<Card[]>
  /** Sets where photos were taken (`null`: no location); returns where each was before, for Undo. */
  setPlaces(items: [number, [number, number] | null][]): Promise<[number, [number, number] | null][]>
  /** Cities whose name starts with `query`, most populous first. */
  findPlaces(query: string): Promise<Spot[]>
  albums(): Promise<Album[]>
  createAlbum(name: string): Promise<number>
  renameAlbum(id: number, name: string): Promise<void>
  deleteAlbum(id: number): Promise<void>
  /** Google Photos albums found in Takeout folders that aren't albums here yet, with their photos in the library. */
  takeoutAlbums(): Promise<{ title: string; count: number }[]>
  /** Makes those albums (by title); returns how many were made. */
  makeTakeoutAlbums(titles: string[]): Promise<number>
  smartAlbums(): Promise<SmartAlbum[]>
  /** Returns, per tag, the photos that didn't have it yet (what Undo takes back). */
  addTags(ids: number[], tags: string[]): Promise<{ tag: string; ids: number[] }[]>
  removeTag(ids: number[], tag: string): Promise<void>
  /** Every tag with how many photos carry it. */
  allTags(): Promise<[string, number][]>
  /** Geotagged photos by city, most photos first. */
  places(): Promise<City[]>
  /** How many videos, screenshots and RAW files the library holds (types it has none of are left out). */
  mediaTypes(): Promise<[MediaType, number][]>
  memories(): Promise<Memory[]>
  /** The library's themes, strongest first; empty until Opal has looked at enough photos. */
  themes(): Promise<PhotoTheme[]>
  /** A theme's photos, best match first. */
  themePhotos(title: string): Promise<Card[]>
  /** Never shows this theme again. */
  hideTheme(title: string): Promise<void>
  unhideTheme(title: string): Promise<void>
  restoreToTheme(title: string, ids: number[]): Promise<void>
  /** Shows every hidden theme again; returns how many. */
  unhideThemes(): Promise<number>
  /** Takes photos out of a theme for good. */
  removeFromTheme(title: string, ids: number[]): Promise<void>
  people(): Promise<Person[]>
  personPhotos(id: number): Promise<Card[]>
  /** Names someone; a name someone else has merges the two. Returns the id of whoever has the name now. */
  /** Who carries the name now; `merged` lists the faces that moved when the name merged two people. */
  namePerson(id: number, name: string): Promise<{ person: number; merged: number[] }>
  /** Undo of Not This Person and of a merge: the person as they were, with these faces. */
  restorePerson(person: number, name: string | null, hidden: boolean, faces: number[]): Promise<void>
  hidePerson(id: number, hidden: boolean): Promise<void>
  /** "Not this person": takes them out of these photos for good. */
  /** Returns the faces taken away (for Undo). */
  removeFromPerson(person: number, ids: number[]): Promise<number[]>
  /** What the Edit menu's Undo and Redo say (Mac); `null` greys one out. */
  setEditLabels(undo: string | null, redo: string | null): Promise<void>
  /** Cards for these images, in order (gone ones left out). */
  cards(ids: number[]): Promise<Card[]>
  createSmartAlbum(name: string, query: string): Promise<number>
  renameSmartAlbum(id: number, name: string): Promise<void>
  deleteSmartAlbum(id: number): Promise<void>
  /** Returns the photos that weren't in the album yet (what Undo takes back). */
  addToAlbum(album: number, ids: number[]): Promise<number[]>
  removeFromAlbum(album: number, ids: number[]): Promise<void>
  sources(): Promise<Source[]>
  addSource(path: string): Promise<void>
  removeSource(id: string): Promise<void>
  overview(): Promise<Overview>
  startIndex(): Promise<void>
  cancelIndex(): Promise<void>
  reveal(path: string): Promise<void>
  /** Opens Google Takeout (Google Photos only) in the browser. */
  openTakeout(): Promise<void>
  modelStatus(): Promise<ModelStatus>
  downloadModels(): Promise<void>
  setModelPack(id: string): Promise<void>
  /** Checks the models in `dir` (loads them: seconds) and switches to them; rejects with what failed. */
  useCustomModels(dir: string): Promise<void>
  /** Returns the bytes freed. */
  removeModelPack(id: string): Promise<number>
  cancelDownload(): Promise<void>
  onModelDownload(cb: (e: DownloadEvent) => void): () => void
  pickFolder(title?: string, from?: string): Promise<string | null>
  /** Folders that likely hold photos and aren't added yet (none in the sandboxed build). */
  suggestedFolders(): Promise<SuggestedFolder[]>
  /** The folder exports go to when none was chosen yet (Pictures). */
  defaultExportDir(): Promise<string>
  exportEstimate(ids: number[], options: ExportOptions): Promise<number>
  exportPhotos(ids: number[], options: ExportOptions, dest: string): Promise<Exported>
  cancelExport(): Promise<void>
  /** The system share picker for these photos (copies, or the files themselves), pointing at `anchor`. */
  share(ids: number[], originals: boolean, anchor: { x: number; y: number; w: number; h: number }): Promise<void>
  onExportProgress(cb: (done: number, total: number) => void): () => void
  onIndexStatus(cb: (s: IndexStatus) => void): () => void
  /** Copies new photos and videos from a folder (camera card, phone) into a library folder, by day. */
  importFolder(from: string): Promise<ImportReport>
  /** Mac: copies the Apple Photos library (originals, from iCloud as needed) into the library folder `source`. */
  importPhotosLibrary(): Promise<ImportReport>
  /** Phones and cameras connected over USB. */
  phones(): Promise<Phone[]>
  /** Copies a connected phone's photos and videos into the library folder `source`, by day. */
  importPhone(id: string, name: string): Promise<ImportReport>
  importTarget(): Promise<ImportTarget>
  /** Makes this folder the import folder (adding it to the library when no library folder holds it). */
  setImportTarget(path: string): Promise<ImportTarget>
  surveyImport(from: ImportFrom): Promise<Survey>
  imports(): Promise<ImportBatch[]>
  renameImport(id: number, name: string): Promise<void>
  /** Moves an import's copies to the Trash; returns how many files. */
  removeImport(id: number): Promise<number>
  /** Stops the running import after the file it is copying. */
  cancelImport(): Promise<void>
  onImportProgress(cb: (done: number, total: number) => void): () => void
  onDrop(cb: (paths: string[] | null, over: boolean) => void): () => void
  /** Native menu commands (macOS menu bar); ids are `MenuId` in lib/shortcuts.ts. */
  onMenu(cb: (id: string) => void): () => void
  src(path: string): string
}

const tauri: Api = {
  page: (view, offset, limit, sort) => invoke('page', { view, sort, offset, limit }),
  months: (view) => invoke('months', { view }),
  chapters: (view) => invoke('chapters', { view }),
  position: (view, id, sort) => invoke('position', { view, sort, id }),
  search: (query, limit) => invoke('search', { query, limit }),
  imageDetail: (id) => invoke('image_detail', { id }),
  textLines: (id) => invoke('text_lines', { id }),
  displayImage: (id, whole, raw) => invoke('display_image', { id, whole: whole ?? false, raw: raw ?? false }),
  burstMembers: (id) => invoke('burst_members', { id }),
  setCrop: (id, crop) => invoke('set_crop', { id, crop }),
  setAdjust: (id, adjust) => invoke('set_adjust', { id, adjust }),
  autoAdjust: (id) => invoke('auto_adjust', { id }),
  openDefault: (id) => invoke('open_default', { id }),
  logClient: (message) => invoke('log_client', { message }),
  crashNotice: () => invoke('crash_notice'),
  // Store builds have no updater commands: the call fails, and that means no update.
  updateReady: () => invoke<string | null>('update_ready').catch(() => null),
  installUpdate: () => invoke('install_update'),
  forgetCrash: () => invoke('forget_crash'),
  similar: (id, limit) => invoke('similar', { id, limit }),
  duplicates: () => invoke('duplicates'),
  failures: () => invoke('failures'),
  writeAllSidecars: () => invoke('write_all_sidecars'),
  sidecarStatus: () => invoke('sidecar_status'),
  setNote: (id, note) => invoke('set_note', { id, note }),
  backups: () => invoke('backups'),
  backUpNow: () => invoke('back_up_now'),
  restoreBackup: (path) => invoke('restore_backup', { path }),
  revealBackups: () => invoke('reveal_backups'),
  startupNotice: () => invoke('startup_notice'),
  retryFailed: (ids) => invoke('retry_failed', { ids }),
  diagnostics: () => invoke('diagnostics'),
  settings: () => invoke('settings'),
  setSetting: (key, value) => invoke('set_setting', { key, value: String(value) }),
  systemInfo: () => invoke('system_info'),
  windowLook: () => invoke('window_look'),
  symbols: (names) => invoke('symbols', { names }),
  window: {
    minimize: async () => (await import('@tauri-apps/api/window')).getCurrentWindow().minimize(),
    toggleMaximize: async () => (await import('@tauri-apps/api/window')).getCurrentWindow().toggleMaximize(),
    close: async () => (await import('@tauri-apps/api/window')).getCurrentWindow().close(),
    isMaximized: async () => (await import('@tauri-apps/api/window')).getCurrentWindow().isMaximized(),
    setFullscreen: async (on) => (await import('@tauri-apps/api/window')).getCurrentWindow().setFullscreen(on),
    isFullscreen: async () => (await import('@tauri-apps/api/window')).getCurrentWindow().isFullscreen(),
    onResized(cb) {
      const off = import('@tauri-apps/api/window').then(({ getCurrentWindow }) => getCurrentWindow().onResized(() => cb()))
      return () => void off.then((f) => f())
    },
    setTheme: async (theme) => (await import('@tauri-apps/api/window')).getCurrentWindow().setTheme(theme),
  },
  trashDuplicates: (groups) => invoke('trash_duplicates', { groups }),
  setFavorite: (ids, on) => invoke('set_favorite', { ids, on }),
  setHidden: (ids, on) => invoke('set_hidden', { ids, on }),
  setRating: (ids, stars) => invoke('set_rating', { ids, stars }),
  rotate: (ids, quarters) => invoke('rotate', { ids, quarters }),
  setFlag: (ids, flag) => invoke('set_flag', { ids, flag }),
  shiftDates: (ids, by) => invoke('shift_dates', { ids, by }),
  setPlaces: (items) => invoke('set_places', { items }),
  findPlaces: (query) => invoke('find_places', { query }),
  albums: () => invoke('albums'),
  createAlbum: (name) => invoke('create_album', { name }),
  renameAlbum: (id, name) => invoke('rename_album', { id, name }),
  deleteAlbum: (id) => invoke('delete_album', { id }),
  takeoutAlbums: () => invoke('takeout_albums'),
  makeTakeoutAlbums: (titles) => invoke('make_takeout_albums', { titles }),
  smartAlbums: () => invoke('smart_albums'),
  addTags: (ids, tags) => invoke('add_tags', { ids, tags }),
  removeTag: (ids, tag) => invoke('remove_tag', { ids, tag }),
  allTags: () => invoke('all_tags'),
  places: () => invoke('places'),
  mediaTypes: () => invoke('media_types'),
  memories: () => invoke('memories'),
  themes: () => invoke('themes'),
  themePhotos: (title) => invoke('theme_photos', { title }),
  hideTheme: (title) => invoke('hide_theme', { title }),
  unhideTheme: (title) => invoke('unhide_theme', { title }),
  restoreToTheme: (title, ids) => invoke('restore_to_theme', { title, ids }),
  unhideThemes: () => invoke('unhide_themes'),
  removeFromTheme: (title, ids) => invoke('remove_from_theme', { title, ids }),
  people: () => invoke('people'),
  personPhotos: (id) => invoke('person_photos', { id }),
  namePerson: (id, name) => invoke('name_person', { id, name }),
  hidePerson: (id, hidden) => invoke('hide_person', { id, hidden }),
  removeFromPerson: (person, ids) => invoke('remove_from_person', { person, ids }),
  restorePerson: (person, name, hidden, faces) => invoke('restore_person', { person, name, hidden, faces }),
  setEditLabels: (undo, redo) => invoke('set_edit_labels', { undo, redo }),
  cards: (ids) => invoke('cards', { ids }),
  createSmartAlbum: (name, query) => invoke('create_smart_album', { name, query }),
  renameSmartAlbum: (id, name) => invoke('rename_smart_album', { id, name }),
  deleteSmartAlbum: (id) => invoke('delete_smart_album', { id }),
  addToAlbum: (album, ids) => invoke('add_to_album', { album, ids }),
  removeFromAlbum: (album, ids) => invoke('remove_from_album', { album, ids }),
  sources: () => invoke('sources'),
  addSource: (path) => invoke('add_source', { path }),
  suggestedFolders: () => invoke('suggested_folders'),
  removeSource: (id) => invoke('remove_source', { id }),
  overview: () => invoke('overview'),
  startIndex: () => invoke('start_index'),
  cancelIndex: () => invoke('cancel_index'),
  reveal: (path) => invoke('reveal', { path }),
  openTakeout: () => invoke('open_takeout'),
  modelStatus: () => invoke('model_status'),
  downloadModels: () => invoke('download_models'),
  setModelPack: (id) => invoke('set_model_pack', { id }),
  useCustomModels: (dir) => invoke('use_custom_models', { dir }),
  removeModelPack: (id) => invoke('remove_model_pack', { id }),
  cancelDownload: () => invoke('cancel_download'),
  onModelDownload(cb) {
    const off = listen<DownloadEvent>('model-download', (e) => cb(e.payload))
    return () => void off.then((f) => f())
  },
  async pickFolder(title = 'Choose a photo folder', from?: string) {
    const { open } = await import('@tauri-apps/plugin-dialog')
    const picked = await open({ directory: true, title, defaultPath: from })
    return typeof picked === 'string' ? picked : null
  },
  async defaultExportDir() {
    const { pictureDir } = await import('@tauri-apps/api/path')
    return pictureDir()
  },
  exportEstimate: (ids, options) => invoke('export_estimate', { ids, options }),
  exportPhotos: (ids, options, dest) => invoke('export_photos', { ids, options, dest }),
  cancelExport: () => invoke('cancel_export'),
  share: (ids, originals, anchor) => invoke('share', { ids, originals, anchor }),
  onExportProgress(cb) {
    const off = listen<[number, number]>('export-progress', (e) => cb(...e.payload))
    return () => void off.then((f) => f())
  },
  importFolder: (from) => invoke('import_folder', { from }),
  importPhotosLibrary: () => invoke('import_photos_library'),
  phones: () => invoke('phones'),
  importPhone: (id, name) => invoke('import_phone', { id, name }),
  importTarget: () => invoke('import_target'),
  setImportTarget: (path) => invoke('set_import_target', { path }),
  surveyImport: (from) => invoke('survey_import', { from }),
  imports: () => invoke('imports'),
  renameImport: (id, name) => invoke('rename_import', { id, name }),
  removeImport: (id) => invoke('remove_import', { id }),
  cancelImport: () => invoke('cancel_import'),
  onImportProgress(cb) {
    const off = listen<[number, number]>('import-progress', (e) => cb(...e.payload))
    return () => void off.then((f) => f())
  },
  onIndexStatus(cb) {
    const off = listen<IndexStatus>('index-status', (e) => cb(e.payload))
    return () => void off.then((f) => f())
  },
  onMenu(cb) {
    const off = listen<string>('menu', (e) => cb(e.payload))
    return () => void off.then((f) => f())
  },
  onUpdateReady(cb) {
    const off = listen<string>('update-ready', (e) => cb(e.payload))
    return () => void off.then((f) => f())
  },
  onDrop(cb) {
    const off = import('@tauri-apps/api/webview').then(({ getCurrentWebview }) =>
      getCurrentWebview().onDragDropEvent((e) => {
        const p = e.payload
        if (p.type === 'over' || p.type === 'enter') cb(null, true)
        else if (p.type === 'drop') cb(p.paths, false)
        else cb(null, false)
      }),
    )
    return () => void off.then((f) => f())
  },
  src: (path) => convertFileSrc(path),
}

const inTauri = '__TAURI_INTERNALS__' in window

/** Outside Tauri (browser design review) a dev-only mock stands in; the website's demo has its own data (docs/website.md). */
export const api: Api = import.meta.env.MODE === 'site' ? (await import('./site/site')).site : inTauri || !import.meta.env.DEV ? tauri : (await import('./dev/mock')).mock

export { isMac }

/** The file to show or copy for `c` at full size. */
export const fullPath = (c: Card): Promise<string> => (c.webSafe === false && !c.video ? api.displayImage(c.id) : Promise.resolve(c.path))

/** Whether the web view can load the original as an image (not RAW, not a video). */
export const showsOriginal = (c: Card) => c.webSafe !== false && !c.video && !c.unreadable
export const revealLabel = isMac ? 'Show in Finder' : 'Show in Explorer'
export const mod = isMac ? '⌘' : 'Ctrl+'
