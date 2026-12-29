import type { Flag } from '../lib/marks'
// Dev-only stand-in for the Tauri backend so the UI can be reviewed in a browser.
// mock-data.json is generated locally from a real index (gitignored).
// Types only from ../api: it loads this module with top-level await, so a value import would deadlock.
import type { Album, Api, Backup, Card, DownloadEvent, ImportBatch, ImportReport, ImportTarget, IndexStatus, Settings, SmartAlbum, Sort, View } from '../api'
import { isMac } from '../lib/platform'
import { FEELINGS } from '../lib/feelings'

type Row = Omit<Card, 'matched'> & { text: string }
// Optional: absent on a clean checkout (CI), where the mock simply shows an empty library.
// Never in the website's demo: it may be someone's own photos.
const data = import.meta.env.MODE === 'site' ? {} : import.meta.glob<Row[]>('./mock-data.json', { import: 'default' })
const rows: Row[] = data['./mock-data.json'] ? await data['./mock-data.json']() : []
const NOW = Math.floor(Date.now() / 1000)
// `?big` previews a library of 100,000 photos (or `?big=20000`): the sample over and over.
const big = new URLSearchParams(location.search).get('big')
if (big !== null) for (let i = rows.length, n = +big || 100_000, m = rows.length; m && i < n; i++) rows.push({ ...rows[i % m], id: 1_000_000 + i })
// `?shape=one|sparse|day|busy`: one photo, one a month for decades, all on one day, or 1,500 a month.
const shape = new URLSearchParams(location.search).get('shape')
// Capture dates as real libraries have them: mostly a photo or two a day with gaps, now and then a full day.
const PER_DAY = [1, 2, 1, 1, 2, 1, 1, 2, 9, 1, 2, 1, 3, 1, 2, 2, 1, 26, 2, 1, 3, 1, 1, 1]
for (let i = 0, day = 0, n = 0; i < rows.length; n++) {
  const count = PER_DAY[n % PER_DAY.length] * (big !== null ? 3 : 1)
  for (let k = 0; k < count && i < rows.length; k++, i++) rows[i].taken = NOW - day * 86_400 - k * 420
  day += 1 + (n % 4)
}
if (shape) rows.forEach((r, i) => (r.taken = NOW - i * (shape === 'sparse' ? 30.4 * 86_400 : shape === 'busy' ? 1800 : 8)))
/** The website's demo (src/site) shows its own photos as they are, without this preview's stand-in marks, videos and people. */
let plain = false
export function showPlain(own: Row[], favorites: number[], ownAlbums: { name: string; ids: number[] }[]) {
  plain = true
  rows.splice(0, rows.length, ...own)
  for (const x of [favs, ratings, flags, tags, videos, notes]) x.clear()
  favorites.forEach((id) => favs.add(id))
  albums = ownAlbums.map((a, i) => ({ id: i + 1, name: a.name, count: 0, cover: null, ids: a.ids }))
  smart = []
  importBatches = []
  dupes = []
  failed = []
  people.length = 0
  status = { running: false, phase: 'idle', done: 0, total: 0, error: null, paused: null }
}
const wait = (ms: number) => new Promise((r) => setTimeout(r, ms))
const favs = new Set<number>(rows.slice(3, 9).map((r) => r.id))
const ratings = new Map<number, number>(rows.slice(0, 12).map((r, i) => [r.id, (i % 5) + 1]))
const flags = new Map<number, Flag>([
  [rows[1]?.id, 'pick'],
  [rows[4]?.id, 'reject'],
])
const tags = new Map<number, string[]>([[rows[0]?.id, ['grief', 'poetry']], [rows[2]?.id, ['poetry']]])
let smart: SmartAlbum[] = [{ id: 1, name: 'Five stars', query: '5 stars' }]
let albums: (Album & { ids: number[] })[] = [
  { id: 1, name: 'Grief', count: 0, cover: null, ids: rows.slice(10, 22).map((r) => r.id) },
  { id: 2, name: 'Courage', count: 0, cover: null, ids: rows.slice(40, 48).map((r) => r.id) },
  { id: 3, name: 'Love letters', count: 0, cover: null, ids: rows.slice(60, 75).map((r) => r.id) },
]
// Imports: one from the phone, one from Photos, each with some of the demo photos.
let importBatches: (ImportBatch & { ids: number[] })[] = [
  { id: 2, kind: 'phone', name: 'Jamie’s iPhone', at: NOW - 3600, count: 24, path: '/Users/me/Pictures/Opal/2026/2026-12-12/IMG_0001.HEIC', removable: 24, ids: rows.slice(0, 24).map((r) => r.id) },
  { id: 1, kind: 'photos', name: 'Photos Library', at: NOW - 86400 * 9, count: 40, path: '/Users/me/Pictures/Opal/2025/2025-07-14/IMG_2231.JPG', removable: null, ids: rows.slice(24, 64).map((r) => r.id) },
]
if (shape === 'one') rows.length = Math.min(1, rows.length)
let importTo: ImportTarget = { path: '/Users/me/Pictures/Opal', label: 'Pictures ▸ Opal', chosen: !location.search.includes('firstimport'), online: true }
const turns = new Map<number, number>()
const crops = new Map<number, [number, number, number, number] | null>()
const adjusts = new Map<number, [number, number, number, number]>()
const places = new Map<number, [number, number] | null>()
const hidden = new Set<number>()
// Three of the demo rows stand in for videos (the sidebar counts 3), so the viewer's video path can be previewed.
const videos = new Set([rows[3]?.id, rows[7]?.id, rows[9]?.id])
const card = (r: Row, matched: Card['matched'] = []): Card => {
  const { text, ...c } = r
  void text
  if ((turns.get(r.id) ?? 0) % 2) Object.assign(c, { width: c.height, height: c.width, fullWidth: c.fullHeight, fullHeight: c.fullWidth })
  const crop = crops.get(r.id) ?? null
  if (crop) Object.assign(c, { width: Math.round(c.fullWidth * crop[2]), height: Math.round(c.fullHeight * crop[3]), fullWidth: Math.round(c.fullWidth * crop[2]), fullHeight: Math.round(c.fullHeight * crop[3]) })
  const adjust = adjusts.get(r.id)
  return { ...c, crop, ...(adjust && adjust.some((v) => v !== 0) && { adjust }), favorite: favs.has(r.id), rating: ratings.get(r.id) ?? 0, flag: flags.get(r.id) ?? 'none', ...(videos.has(r.id) && { video: true, duration: 7061 }), ...(!plain && r.id === rows[2]?.id && { raw: '/demo/DSC_0042.NEF' }), ...(!plain && r.id === rows[4]?.id && { burst: 4 }), live: !plain && r.id === rows[1]?.id ? '/demo/IMG_0001.MOV' : null, matched }
}

let status: IndexStatus = { running: true, phase: location.search.includes('switching') ? 'switching' : 'looking', done: location.search.includes('takeout') ? 241 : 152, total: 244, error: null, paused: null }
const listeners = new Set<(s: IndexStatus) => void>()
setInterval(() => {
  status = status.done >= status.total ? { ...status, running: false, phase: 'idle' } : { ...status, done: status.done + 3 }
  listeners.forEach((l) => l(status))
}, 1500)

// `?setup=1` previews the first-run model download.
const MODEL_BYTES = 6_369_027_516
let modelsReady = !new URLSearchParams(location.search).has('setup')
const downloadListeners = new Set<(e: DownloadEvent) => void>()
const pack = 'best'
/** The pack being switched to; `?switching` starts with one under way. */
let nextPack: string | null = location.search.includes('switching') ? 'compact' : null
let downloadTimer: number | undefined

let dupes: { ids: number[]; trash: number[] }[] = [
  { ids: [rows[2]?.id, rows[30]?.id], trash: [rows[30]?.id] },
  { ids: [rows[5]?.id, rows[50]?.id, rows[90]?.id], trash: [rows[50]?.id, rows[90]?.id] },
  { ids: [rows[12]?.id, rows[13]?.id], trash: [rows[13]?.id] },
].filter((g) => g.ids.every((id) => id !== undefined))

let failed = rows.slice(100, 103).map((r, i) => ({
  id: r.id,
  name: r.name,
  path: r.path,
  thumb: r.thumb,
  stage: (['reading', 'looking', 'looking'] as const)[i],
  reason: ['The file is not a valid image', 'Image is too small (1 × 1)', 'Unsupported color format'][i],
}))
const settings: Settings = { indexOnBattery: true, people: true, useGpu: false, indexSpeed: 'balanced', xmpSidecars: false, stackBursts: true }
/** Who is in which photo: person p is in every row whose index is a multiple of `every`. */
const people = [
  { id: 1, name: 'Maya' as string | null, hidden: false, every: 3 },
  { id: 2, name: 'Sam Lee' as string | null, hidden: false, every: 5 },
  { id: 3, name: null as string | null, hidden: false, every: 7 },
  { id: 4, name: null as string | null, hidden: false, every: 11 },
  { id: 5, name: null as string | null, hidden: true, every: 13 },
]
const notIn = new Set<string>()
/** People merged away by naming, kept so Undo can bring them back. */
const gonePeople = new Map<number, (typeof people)[number]>()
const hiddenThemes = new Set<string>()
/** Themes over the mock photos: fixed slices, so the browser preview shows the view with real pictures. */
const themeList = () =>
  (
    [
      ['Golden hour', 4, 18],
      ['Missing someone', 30, 12],
      ['Cozy moments', 52, 9],
      ['City lights', 70, 15],
      ['Love', 90, 24],
      ['Snowy days', 120, 7],
      ['Coffee moments', 135, 11],
      ['Nostalgia', 150, 16],
    ] as const
  )
    .map(([title, from, n]) => ({ title, ids: rows.slice(from, from + n).map((r) => r.id).filter((id) => !notIn.has(`theme ${title} ${id}`)) }))
    .filter((t) => t.ids.length > 0)
let importStop = false
const importListeners = new Set<(done: number, total: number) => void>()
let exportStop = false
const exportListeners = new Set<(done: number, total: number) => void>()
const personIn = (p: (typeof people)[number], i: number) => i % p.every === 0 && !notIn.has(`${p.id} ${rows[i]?.id}`)
const peopleIn = (id: number) => {
  const i = rows.findIndex((r) => r.id === id)
  return people.filter((p) => !p.hidden && personIn(p, i)).map((p) => ({ id: p.id, name: p.name }))
}

const notes = new Map<number, string>([[2, 'The bench by the lake, the morning after the storm.']])
const DAY = 86_400
const backupAt = (daysAgo: number, at: number) => Math.floor(Date.now() / 1000) - daysAgo * DAY - at
let backups: Backup[] = [0, 1, 2, 3, 4, 5, 6, 13, 20].map((d, i) => ({
  path: `/mock/backups/opal-${d}.db`,
  takenAt: backupAt(d, 3 * 3600 + 840),
  bytes: 412_000_000 - i * 1_800_000,
  items: 12_408 - i * 37,
  albums: 23 - Math.floor(i / 3),
}))
/** Sidecars waiting to be written; drains while the mock "writes". */
let sidecarsPending = 0

async function fakeImport(name: string, kind: ImportBatch['kind']): Promise<ImportReport> {
  importStop = false
  const add = (copied: number) => {
    const id = Math.max(0, ...importBatches.map((b) => b.id)) + 1
    importBatches = [{ id, kind, name, at: Math.floor(Date.now() / 1000), count: copied, path: null, removable: copied, ids: rows.slice(64, 64 + copied).map((r) => r.id) }, ...importBatches]
    return id
  }
  for (let done = 0; done <= 40; done++) {
    if (importStop) return { copied: done, already: 0, failed: [], stopped: true, import: done ? add(done) : null }
    importListeners.forEach((f) => f(done, 40))
    await wait(50)
  }
  return { copied: 37, already: 3, failed: [], stopped: false, import: add(37) }
}

const listed = (view: View, sort?: Sort) => {
  const shownRows = rows.filter((r) => !hidden.has(r.id))
  let list = shownRows
  if (sort?.kind === 'oldest') list = [...shownRows].reverse()
  if (sort?.kind === 'shuffle') list = [...rows].sort((a, b) => Math.sin(a.id * 12.9898 + sort.seed) - Math.sin(b.id * 12.9898 + sort.seed)) // any stable per-seed order
  if (view.kind === 'favorites') list = shownRows.filter((r) => favs.has(r.id))
  if (view.kind === 'album') list = shownRows.filter((r) => albums.find((a) => a.id === view.id)?.ids.includes(r.id))
  if (view.kind === 'import') list = shownRows.filter((r) => importBatches.find((b) => b.id === view.id)?.ids.includes(r.id))
  if (view.kind === 'recent') list = shownRows.slice(0, 60)
  if (view.kind === 'hidden') list = rows.filter((r) => hidden.has(r.id))
  return list
}
/** For checks in the browser: `n` new photos arrive, newest first. */
export const arrive = (n: number) => rows.unshift(...Array.from({ length: n }, (_, i) => ({ ...rows[i % 50], id: 5_000_000 + rows.length + i, taken: NOW + (n - i) * 60 })))

export const mock: Api = {
  onMenu() {
    return () => {}
  },
  async failures() {
    await wait(80)
    return failed
  },
  async writeAllSidecars() {
    await wait(120)
    sidecarsPending = 12_408
    const tick = setInterval(() => {
      sidecarsPending = Math.max(0, sidecarsPending - 1_100)
      if (!sidecarsPending) clearInterval(tick)
    }, 400)
    return sidecarsPending
  },
  async sidecarStatus() {
    return { pending: sidecarsPending, failing: 0 }
  },
  async setNote(id, note) {
    if (note.trim()) notes.set(id, note.trim())
    else notes.delete(id)
  },
  async backups() {
    await wait(60)
    return backups
  },
  async backUpNow() {
    await wait(900)
    const made = { ...backups[0], takenAt: Math.floor(Date.now() / 1000) }
    backups = [made, ...backups.slice(1)]
    return made
  },
  async restoreBackup() {
    await wait(400)
    location.search = '?restored'
  },
  async revealBackups() {},
  async startupNotice() {
    const q = new URLSearchParams(location.search)
    return q.has('restored') ? { kind: 'restored', takenAt: backups[2].takenAt } : q.has('recovered') ? { kind: 'recovered', takenAt: backups[1].takenAt } : null
  },
  async retryFailed(ids) {
    failed = ids ? failed.filter((f) => !ids.includes(f.id)) : []
  },
  // `?crashed` previews the notice after Opal quit unexpectedly.
  // `?update` previews the sidebar's Update ready.
  updateReady: async () => (location.search.includes('update') ? '0.3.4' : null),
  installUpdate: async () => location.reload(),
  onUpdateReady: () => () => {},
  async crashNotice() {
    return location.search.includes('crashed') ? 'Opal 0.3.0 panicked: index out of bounds' : null
  },
  async forgetCrash() {},
  async diagnostics() {
    return 'Opal 0.1.0 (mock)'
  },
  async settings() {
    return { ...settings }
  },
  async setSetting(key, value) {
    settings[key] = value
  },
  async symbols() {
    return {}
  },
  async windowLook() {
    return { mica: true, accent: '#005fb8', accentDark: '#60cdff' }
  },
  window: {
    minimize: async () => {},
    toggleMaximize: async () => {},
    close: async () => {},
    isMaximized: async () => false,
    setFullscreen: async () => {},
    isFullscreen: async () => false,
    onResized: () => () => {},
    setTheme: async () => {},
  },
  async systemInfo() {
    await wait(60)
    return {
      version: '0.1.0',
      models: [
        { title: 'Meaning', role: 'Finds photos by what their words mean', name: 'EmbeddingGemma 300M', repo: 'onnx-community/embeddinggemma-300m-ONNX', bytes: 329_782_000, ready: true },
        { title: 'Visual search', role: 'Finds images by what they show', name: 'SigLIP 2 So400m', repo: 'onnx-community/siglip2-so400m-patch16-384-ONNX', bytes: 1_179_191_000, ready: true },
      ],
      packs: [
        { id: 'compact', name: 'Compact', summary: 'For 8 GB of memory, and about three times faster to index. Finds a little less by feeling.', bytes: 1_866_187_000, toDownload: location.search.includes('switching') ? 0 : 1_536_808_000, findsPct: 93, photosPerMin: 280, peakGb: 3.8 },
        { id: 'best', name: 'Best', summary: 'Finds the most, especially photos by feeling. Needs 16 GB of memory to run well.', bytes: 1_508_603_000, toDownload: 0, findsPct: 100, photosPerMin: 100, peakGb: 4.6 },
      ].map((k) => ({ ...k, downloaded: k.toDownload === 0, onDisk: k.toDownload === 0 && pack !== k.id ? k.bytes - 330_000_000 : 0, active: pack === k.id, recommended: k.id === 'best', switching: nextPack === k.id })),
      freeBytes: 84_000_000_000,
      customModels: null,
      modelsDir: '/Users/me/Library/Application Support/com.opal.app/models',
      ocr: isMac ? 'Apple Vision' : 'Windows OCR',
      accelerator: isMac ? 'Core ML' : 'DirectML',
      cores: 10,
      memoryBytes: 16 * 2 ** 30,
    }
  },
  async duplicates() {
    await wait(120)
    return dupes.map((g) => ({ cards: g.ids.map((id) => card(rows.find((r) => r.id === id)!)), trash: g.trash }))
  },
  async trashDuplicates(groups) {
    const gone = new Set(groups.flat())
    dupes = dupes.map((g) => ({ ids: g.ids.filter((id) => !gone.has(id)), trash: [] })).filter((g) => g.ids.length > 1)
    return gone.size
  },
  async similar(id, limit) {
    await wait(60)
    const i = rows.findIndex((r) => r.id === id)
    return rows.filter((_, j) => j !== i && (j * 7 + i) % 5 === 0).slice(0, limit).map((r) => card(r))
  },
  async modelStatus() {
    return { ready: modelsReady, missingBytes: modelsReady ? 0 : MODEL_BYTES, dir: '~/Library/Application Support/com.opal.gallery/models' }
  },
  async downloadModels() {
    let done = 0
    downloadTimer = window.setInterval(() => {
      done = Math.min(MODEL_BYTES, done + 180_000_000)
      const finished = done >= MODEL_BYTES
      downloadListeners.forEach((l) => l({ file: 'onnx/text_model.onnx_data', done, total: MODEL_BYTES, error: null, finished: false }))
      if (finished) {
        window.clearInterval(downloadTimer)
        modelsReady = true
        downloadListeners.forEach((l) => l({ file: '', done: 0, total: 0, error: null, finished: true }))
      }
    }, 300)
  },
  async setModelPack(id) {
    if (id === pack) nextPack = null
    else nextPack = id
  },
  async useCustomModels() {
    await wait(1500)
    throw 'The image model did not match “red” first; it chose “blue”.'
  },
  async removeModelPack() {
    return 0
  },
  async cancelDownload() {
    window.clearInterval(downloadTimer)
    downloadListeners.forEach((l) => l({ file: '', done: 0, total: 0, error: 'cancelled', finished: true }))
  },
  onModelDownload(cb) {
    downloadListeners.add(cb)
    return () => downloadListeners.delete(cb)
  },

  async months(view) {
    if (view.kind !== 'all' && view.kind !== 'folder') return []
    const counts = new Map<string, number>()
    for (const r of rows) {
      const d = new Date(r.taken! * 1000)
      const m = `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, '0')}`
      counts.set(m, (counts.get(m) ?? 0) + 1)
    }
    return [...counts]
  },
  async chapters(view) {
    if (view.kind !== 'all' && view.kind !== 'folder') return []
    await wait(60)
    const months = new Map<string, typeof rows>()
    for (const r of rows) {
      const d = new Date(r.taken! * 1000)
      const m = `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, '0')}`
      if (!months.has(m)) months.set(m, [])
      months.get(m)!.push(r)
    }
    const places = ['Lisbon', 'Ericeira', null, 'Fanø', 'Trieste', null]
    return [...months].map(([month, list], i) => {
      const step = Math.max(1, Math.floor(list.length / 7))
      const best = [...list.filter((r) => favs.has(r.id)), ...list.filter((_, k) => k % step === 0)]
      return { month, count: list.length, covers: [...new Set(best)].slice(0, 7).map((r) => card(r)), place: places[i % places.length] }
    })
  },
  async page(view, offset, limit, sort) {
    await wait(40)
    return listed(view, sort).slice(offset, offset + limit).map((r) => card(r))
  },
  async position(view, id, sort) {
    await wait(20)
    const at = listed(view, sort).findIndex((r) => r.id === id)
    return at < 0 ? null : at
  },
  async search(query, limit) {
    await wait(220)
    const named = /^person:"([^"]+)"$/.exec(query.trim())?.[1]
    const who = named && people.find((p) => p.name?.toLowerCase() === named.toLowerCase())
    if (query.trim().toLowerCase() === 'videos') return { cards: rows.filter((r) => videos.has(r.id)).map((r) => card(r)), exact: [], understood: [{ what: 'kind' as const, label: 'Videos', text: 'videos' }], elapsedMs: 3 }
    if (who) return { cards: rows.filter((_, i) => personIn(who, i)).slice(0, limit).map((r) => card(r)), exact: [], understood: [], elapsedMs: 3 }
    // A few feelings, and places, so the search panel and Collections can be previewed.
    const at = FEELINGS.indexOf(query.trim())
    if (at >= 0) return { cards: at % 3 === 2 ? [] : rows.slice(20 + at * 23, 60 + at * 23).map((r) => ({ ...card(r, ['look']), weak: false })), exact: [], understood: [], elapsedMs: 80 }
    if (/^place:"[^"]+"$/.test(query.trim())) return { cards: rows.slice(query.length * 3, query.length * 3 + 31).map((r) => card(r)), exact: [], understood: [], elapsedMs: 3 }
    const exact = [...query.matchAll(/"([^"]+)"/g)].map((m) => m[1])
    const words = query
      .replace(/"[^"]*"/g, ' ')
      .replace(/\b\w+:\S*/g, ' ')
      .toLowerCase()
      .split(/\W+/)
      .filter((w) => w.length > 2)
    const scored = rows
      .map((r) => {
        const t = r.text.toLowerCase()
        const hit = exact.length > 0 && exact.every((p) => t.includes(p.toLowerCase()))
        const n = words.filter((w) => t.includes(w)).length
        return { r, s: (hit ? 10 : 0) + n, hit, n }
      })
      .filter((x) => x.s > 0 && (!query.includes('has:text') || x.r.text.trim()))
      .sort((a, b) => b.s - a.s)
    const cards = scored.slice(0, limit).map(({ r, hit, n }, i) => ({ ...card(r, [...(hit || n > 1 ? (['words'] as const) : []), 'meaning', ...(i % 3 ? [] : (['look'] as const))]), weak: !hit && (n < words.length || i >= Math.ceil(scored.length / 3)) }))
    return {
      cards,
      closest: cards.length > 0 && cards.every((c) => c.weak),
      exact,
      // A taste of the engine's plain-language reading, for previewing the chips.
      understood: [
        ...(/last summer/i.test(query) ? [{ what: 'date' as const, label: 'Summer 2026', text: 'last summer' }] : []),
        ...(/\bscreenshots\b/i.test(query) ? [{ what: 'kind' as const, label: 'Screenshots', text: 'screenshots' }] : []),
      ],
      elapsedMs: 84,
    }
  },
  async openDefault() {},
  async logClient(message: string) {
    console.warn(message)
  },
  async burstMembers(id) {
    const at = rows.findIndex((r) => r.id === id)
    // The demo burst: its cover and three shots that are copies of the next rows under other ids.
    const cover = card(rows[at])
    return [cover, ...rows.slice(at + 1, at + 4).map((r, i) => ({ ...card(r), id: 9000 + i, burst: 4, taken: cover.taken, mtime: cover.mtime }))]
  },
  async displayImage(id) {
    return rows.find((x) => x.id === id)?.path ?? ''
  },
  async imageDetail(id) {
    const r = rows.find((x) => x.id === id)!
    return { card: card(r), text: r.text, source: 'demo_photos', size: 248_000, copies: [], albums: albums.filter((a) => a.ids.includes(id)).map((a) => a.id), tags: tags.get(id) ?? [], ...(places.get(id) && { facts: { make: null, model: null, lens: null, fNumber: null, exposure: null, iso: null, focalMm: null, lat: places.get(id)![0], lon: places.get(id)![1], orientation: 1 } }), people: peopleIn(id), note: notes.get(id) ?? '', imported: importBatches.find((b) => b.ids.includes(id)) ?? null }
  },
  async textLines(id) {
    // Mock lines stacked down the middle, enough to preview selecting text.
    const lines = (rows.find((x) => x.id === id)?.text ?? '').split(/(?<=[.!?,])\s+/).filter(Boolean).slice(0, 8)
    return lines.map((text, i) => ({ text, x: 0.08, y: 0.18 + i * 0.09, w: 0.84, h: 0.06 }))
  },
  async setHidden(ids, on) {
    ids.forEach((id) => (on ? hidden.add(id) : hidden.delete(id)))
  },
  async setFavorite(ids, on) {
    ids.forEach((id) => (on ? favs.add(id) : favs.delete(id)))
  },
  async setRating(ids, stars) {
    ids.forEach((id) => ratings.set(id, stars))
  },
  async autoAdjust(id) {
    // A stand-in that differs a little per photo, so Auto visibly does something in the preview.
    return [0.12, 0.18, 0.1, ((id % 5) - 2) / 20]
  },
  async setAdjust(id, adjust) {
    adjusts.set(id, adjust)
    return card(rows.find((r) => r.id === id)!)
  },
  async setCrop(id, crop) {
    crops.set(id, crop)
    return card(rows.find((r) => r.id === id)!)
  },
  async rotate(ids, quarters) {
    ids.forEach((id) => turns.set(id, (((turns.get(id) ?? 0) + quarters) % 4 + 4) % 4))
    return ids.map((id) => card(rows.find((r) => r.id === id)!))
  },
  async shiftDates(ids, by) {
    return ids.map((id) => {
      const r = rows.find((x) => x.id === id)!
      r.taken = (r.taken ?? r.mtime) + by
      return card(r)
    })
  },
  async setPlaces(items) {
    return items.map(([id, at]) => {
      const was = places.get(id) ?? null
      places.set(id, at)
      return [id, was]
    })
  },
  async findPlaces(query) {
    const q = query.trim().toLowerCase()
    const cities = [
      { city: 'Paris', country: 'France', lat: 48.8534, lon: 2.3488 },
      { city: 'Tokyo', country: 'Japan', lat: 35.6895, lon: 139.6917 },
      { city: 'Toronto', country: 'Canada', lat: 43.7001, lon: -79.4163 },
      { city: 'Lisbon', country: 'Portugal', lat: 38.7167, lon: -9.1333 },
    ]
    return q ? cities.filter((c) => c.city.toLowerCase().startsWith(q)) : []
  },
  async setFlag(ids, flag) {
    ids.forEach((id) => flags.set(id, flag))
  },
  async albums() {
    return albums.map((a) => {
      const first = rows.find((r) => r.id === a.ids[0])
      return { id: a.id, name: a.name, count: a.ids.length, cover: first?.thumb ?? null }
    })
  },
  async createAlbum(name) {
    const id = Math.max(0, ...albums.map((a) => a.id)) + 1
    albums.push({ id, name, count: 0, cover: null, ids: [] })
    return id
  },
  async renameAlbum(id, name) {
    albums = albums.map((a) => (a.id === id ? { ...a, name } : a))
  },
  async takeoutAlbums() {
    // ?takeout: a scan found Google Photos albums (for the prompt that offers to make them).
    return location.search.includes('takeout') ? [{ title: 'Paris trip', count: 31 }, { title: 'Grandma’s 90th', count: 58 }] : []
  },
  async makeTakeoutAlbums(titles) {
    return titles.length
  },
  async deleteAlbum(id) {
    albums = albums.filter((a) => a.id !== id)
  },
  async addTags(ids, add) {
    const added = add.map((tag) => ({ tag, ids: ids.filter((id) => !(tags.get(id) ?? []).some((t) => t.toLowerCase() === tag.toLowerCase())) }))
    ids.forEach((id) => tags.set(id, [...new Set([...(tags.get(id) ?? []), ...add])].sort()))
    return added.filter((a) => a.ids.length)
  },
  async removeTag(ids, tag) {
    ids.forEach((id) => tags.set(id, (tags.get(id) ?? []).filter((t) => t.toLowerCase() !== tag.toLowerCase())))
  },
  async allTags() {
    const n = new Map<string, number>()
    for (const list of tags.values()) list.forEach((t) => n.set(t, (n.get(t) ?? 0) + 1))
    return [...n.entries()].sort((a, b) => a[0].localeCompare(b[0]))
  },
  async memories() {
    await wait(80)
    const day = (s: string) => Date.parse(`${s}T12:00:00`) / 1000
    const at = (kind: 'this_week' | 'trip', title: string, start: string, end: string, from: number, n: number) => {
      const ids = rows.slice(from, from + n).map((r) => r.id)
      return { kind, title, start: day(start), end: day(end), ids, coverCard: rows[from] ? card(rows[from]) : null }
    }
    return [at('this_week', 'This week in 2025', '2025-12-03', '2025-12-07', 30, 14), at('this_week', 'This week in 2023', '2023-12-05', '2023-12-05', 50, 3), at('trip', 'Japan', '2025-04-01', '2025-04-09', 60, 40), at('trip', 'Lisbon', '2024-09-12', '2024-09-15', 110, 22), at('trip', 'France, Italy & Spain', '2023-06-20', '2023-07-08', 140, 61)]
  },
  async themes() {
    await wait(80)
    return themeList()
      .filter((t) => !hiddenThemes.has(t.title))
      .map((t) => {
        const covers = t.ids.slice(0, 3).map((id) => card(rows.find((r) => r.id === id)!))
        return { title: t.title, count: t.ids.length, cover: covers[0], covers }
      })
      .filter((t) => t.count > 0)
  },
  async themePhotos(title) {
    await wait(60)
    const ids = themeList().find((t) => t.title === title)?.ids ?? []
    return ids.map((id) => card(rows.find((r) => r.id === id)!))
  },
  async hideTheme(title) {
    hiddenThemes.add(title)
  },
  async unhideTheme(title) {
    hiddenThemes.delete(title)
  },
  async restoreToTheme(title, ids) {
    ids.forEach((i) => notIn.delete(`theme ${title} ${i}`))
  },
  async unhideThemes() {
    const n = hiddenThemes.size
    hiddenThemes.clear()
    return n
  },
  async removeFromTheme(title, ids) {
    ids.forEach((i) => notIn.add(`theme ${title} ${i}`))
  },
  async cards(ids) {
    return ids.map((id) => rows.find((r) => r.id === id)).filter((r) => r !== undefined).map((r) => card(r))
  },
  async mediaTypes() {
    return [['video', 3], ['screenshot', 41], ['pet', 12]]
  },
  async importFolder(from) {
    return fakeImport(from.split('/').pop() || 'Card', 'card')
  },
  async importPhotosLibrary() {
    return fakeImport('Photos Library', 'photos')
  },
  async importTarget() {
    return importTo
  },
  async setImportTarget(path) {
    importTo = { path, label: path.replace(/^\/Users\/me\//, '').split('/').join(' ▸ '), chosen: true, online: true }
    return importTo
  },
  async surveyImport(from) {
    await wait(700)
    if (from.kind === 'photos') return { count: 12_480, bytes: null, already: 12_100, free: 210e9 }
    if (from.kind === 'phone') return { count: 214, bytes: 1.2e9, already: 12, free: 210e9 }
    return { count: 86, bytes: 640e6, already: null, free: 210e9 }
  },
  async imports() {
    return importBatches.map(({ ids, ...b }) => ({ ...b, count: ids.length, removable: b.removable === null ? null : ids.length }))
  },
  async renameImport(id, name) {
    importBatches = importBatches.map((b) => (b.id === id ? { ...b, name } : b))
  },
  async removeImport(id) {
    const n = importBatches.find((b) => b.id === id)?.ids.length ?? 0
    importBatches = importBatches.filter((b) => b.id !== id)
    return n
  },
  async phones() {
    return [{ id: 'iphone', name: 'Jamie’s iPhone' }]
  },
  async importPhone(_id, name) {
    return fakeImport(name, 'phone')
  },
  async cancelImport() {
    importStop = true
  },
  async defaultExportDir() {
    return '/Users/me/Pictures'
  },
  async exportEstimate(ids, o) {
    const each = o.format === 'original' ? 3_400_000 : o.format === 'png' ? 24_000_000 : [0.15, 0.32, 1][[75, 90, 100].indexOf(o.quality)] * 12_000_000
    return Math.round(ids.length * each * (o.longEdge ? Math.min(1, (o.longEdge / 4032) ** 2) : 1))
  },
  async exportPhotos(ids) {
    exportStop = false
    for (let done = 0; done <= ids.length; done++) {
      if (exportStop) return { written: done, first: '/Users/me/Pictures/IMG_0001.jpg', failed: [], stopped: true }
      exportListeners.forEach((f) => f(done, ids.length))
      await wait(120)
    }
    return { written: ids.length, first: '/Users/me/Pictures/IMG_0001.jpg', failed: [], stopped: false }
  },
  async cancelExport() {
    exportStop = true
  },
  async share(ids, originals) {
    console.info('share', ids, originals ? 'originals' : 'copies')
  },
  onExportProgress(f) {
    exportListeners.add(f)
    return () => exportListeners.delete(f)
  },
  onImportProgress(f) {
    importListeners.add(f)
    return () => importListeners.delete(f)
  },
  async people() {
    await wait(60)
    return people.map((p) => ({
      id: p.id,
      name: p.name,
      hidden: p.hidden,
      photos: rows.filter((_, i) => personIn(p, i)).length,
      face: rows[p.every * 2] ? card(rows[p.every * 2]).thumb : '',
    }))
  },
  async personPhotos(id) {
    const p = people.find((x) => x.id === id)!
    return rows.filter((_, i) => personIn(p, i)).map((r) => card(r))
  },
  async namePerson(id, name) {
    const other = people.find((p) => p.id !== id && p.name?.toLowerCase() === name.toLowerCase())
    if (other) {
      const from = people.find((p) => p.id === id)!
      gonePeople.set(id, from)
      people.splice(people.indexOf(from), 1)
      return { person: other.id, merged: [id] } // the mock's "faces" are whole people
    }
    people.find((p) => p.id === id)!.name = name || null
    return { person: id, merged: [] }
  },
  async restorePerson(person, name, hidden, faces) {
    const back = gonePeople.get(person)
    if (back && !people.includes(back)) people.push(back)
    const p = people.find((x) => x.id === person)
    if (p) Object.assign(p, { name, hidden })
    faces.forEach((f) => notIn.delete(`${person} ${f}`)) // the mock's faces are the photos Not This Person took
  },
  async setEditLabels() {},
  async hidePerson(id, hidden) {
    people.find((p) => p.id === id)!.hidden = hidden
  },
  async removeFromPerson(person, ids) {
    ids.forEach((i) => notIn.add(`${person} ${i}`))
    return ids
  },
  async places() {
    await wait(80)
    const at = (city: string, country: string, cc: string, count: number, lat: number, lon: number, i: number) => ({ city, country, cc, count, lat, lon, cover: rows[i] ? card(rows[i]) : null })
    return [
      at('Paris', 'France', 'FR', 48, 48.86, 2.34, 3),
      at('Lisbon', 'Portugal', 'PT', 31, 38.72, -9.14, 7),
      at('New York City', 'United States', 'US', 22, 40.71, -74.0, 11),
      at('Nice', 'France', 'FR', 12, 43.7, 7.27, 15),
      at('Kyoto', 'Japan', 'JP', 9, 35.01, 135.77, 19),
      at('San Francisco', 'United States', 'US', 4, 37.77, -122.42, 23),
    ]
  },
  async smartAlbums() {
    return [...smart].sort((a, b) => a.name.localeCompare(b.name))
  },
  async createSmartAlbum(name, query) {
    const id = Math.max(0, ...smart.map((a) => a.id)) + 1
    smart.push({ id, name, query })
    return id
  },
  async renameSmartAlbum(id, name) {
    smart = smart.map((a) => (a.id === id ? { ...a, name } : a))
  },
  async deleteSmartAlbum(id) {
    smart = smart.filter((a) => a.id !== id)
  },
  async addToAlbum(album, ids) {
    const a = albums.find((x) => x.id === album)!
    const added = ids.filter((i) => !a.ids.includes(i))
    a.ids = [...new Set([...ids, ...a.ids])]
    return added
  },
  async removeFromAlbum(album, ids) {
    const a = albums.find((x) => x.id === album)!
    a.ids = a.ids.filter((i) => !ids.includes(i))
  },
  async sources() {
    // `?first` previews first run: no folders yet.
    if (new URLSearchParams(location.search).has('first')) return []
    return [
      { id: 's1', name: 'demo_photos', path: '/Users/me/Downloads/demo_photos', online: true, lastScanAt: 1, cloudOnly: 0 },
      { id: 's3', name: 'iCloud Photos', path: '/Users/me/Library/Mobile Documents/com~apple~CloudDocs/Photos', online: true, lastScanAt: 1, cloudOnly: 312 },
      { id: 's2', name: 'Instagram saves', path: '/Volumes/Archive/Instagram saves', online: false, lastScanAt: 1, cloudOnly: 0 },
    ]
  },
  addSource: async () => {},
  removeSource: async () => {},
  async overview() {
    return { status, images: rows.length - hidden.size, read: 244, understood: 241, seen: status.done, failed: failed.length, hidden: hidden.size }
  },
  startIndex: async () => {},
  cancelIndex: async () => {},
  reveal: async () => {},
  openTakeout: async () => void window.open('https://takeout.google.com/settings/takeout/custom/photos'),
  suggestedFolders: async () => [
    { name: 'Pictures', path: '/Users/me/Pictures', cloud: false },
    { name: 'iCloud Drive', path: '/Users/me/Library/Mobile Documents/com~apple~CloudDocs', cloud: true },
    { name: 'Dropbox', path: '/Users/me/Library/CloudStorage/Dropbox', cloud: true },
  ],
  pickFolder: async (title) => (title?.includes('models') ? '/Users/me/my-models' : title?.startsWith('Import') ? '/Volumes/EOS_DIGITAL' : null),
  onIndexStatus(cb) {
    listeners.add(cb)
    return () => listeners.delete(cb)
  },
  onDrop: () => () => {},
  src: (path) => `/@fs${path}`,
}
