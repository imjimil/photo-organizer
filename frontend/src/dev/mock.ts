// Dev-only stand-in for the Tauri backend so the UI can be reviewed in a browser.
// mock-data.json is generated locally from a real index (gitignored).
import type { Api, Card, IndexStatus } from '../api'

type Row = Omit<Card, 'matched'> & { text: string }
const rows: Row[] = (await import('./mock-data.json')).default as Row[]
const wait = (ms: number) => new Promise((r) => setTimeout(r, ms))
const card = (r: Row, matched: Card['matched'] = []): Card => {
  const { text, ...c } = r
  void text
  return { ...c, matched }
}

let status: IndexStatus = { running: true, phase: 'reading', done: 1204, total: 5000, error: null }
const listeners = new Set<(s: IndexStatus) => void>()
setInterval(() => {
  status = status.done >= status.total ? { ...status, running: false, phase: 'idle' } : { ...status, done: status.done + 37 }
  listeners.forEach((l) => l(status))
}, 1500)

export const mock: Api = {
  async library(offset, limit) {
    await wait(60)
    return rows.slice(offset, offset + limit).map((r) => card(r))
  },
  async search(query, limit) {
    await wait(120)
    const exact = [...query.matchAll(/"([^"]+)"/g)].map((m) => m[1])
    const words = query.replace(/"[^"]*"/g, ' ').toLowerCase().split(/\W+/).filter((w) => w.length > 2)
    const scored = rows
      .map((r) => {
        const t = r.text.toLowerCase()
        const hit = exact.length > 0 && exact.every((p) => t.includes(p.toLowerCase()))
        const n = words.filter((w) => t.includes(w)).length
        return { r, s: (hit ? 10 : 0) + n, hit, n }
      })
      .filter((x) => x.s > 0)
      .sort((a, b) => b.s - a.s)
    return {
      cards: scored.slice(0, limit).map(({ r, hit, n }) => card(r, [...(hit || n ? ['words' as const] : []), 'meaning' as const])),
      exact,
      elapsedMs: 84,
    }
  },
  async imageDetail(id) {
    const r = rows.find((x) => x.id === id)!
    return { card: card(r), text: r.text, source: 'demo_photos', size: 248_000, copies: [] }
  },
  async sources() {
    return [{ id: 's1', name: 'demo_photos', path: '/Users/me/Downloads/demo_photos', online: true, lastScanAt: 1 }]
  },
  addSource: async () => {},
  removeSource: async () => {},
  async overview() {
    return { status, images: rows.length, read: 1204, understood: 1100, seen: 400, failed: 0 }
  },
  startIndex: async () => {},
  cancelIndex: async () => {},
  reveal: async () => {},
  pickFolder: async () => null,
  onIndexStatus(cb) {
    listeners.add(cb)
    return () => listeners.delete(cb)
  },
  src: (path) => `/@fs${path}`,
}
