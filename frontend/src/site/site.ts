// The live demo on Opal's website (docs/website.md): the app itself over a few sample photos, with what the engine
// found in them. Built with `npm run build:site`; never part of the app.
import type { Api, Card, Memory, TextLine } from '../api'
import { mock, showPlain } from '../dev/mock'
import { answer, type Answer, type SitePhoto } from './answers'
import { drive } from './drive'

interface Data {
  photos: (SitePhoto & { name: string; size: number; at: [number, number] | null; similar: number[]; lines: TextLine[]; thumb: [number, number]; favorite: boolean })[]
  chapters: { month: string; count: number; place: string | null; covers: number[] }[]
  memories: (Omit<Memory, 'coverCard'> & { cover: number })[]
  themes: { title: string; ids: number[] }[]
  places: { city: string; country: string; cc: string; count: number; lat: number; lon: number; cover: number }[]
  kinds: Awaited<ReturnType<Api['mediaTypes']>>
  pets: number[]
  albums: { name: string; ids: number[] }[]
  searches: Record<string, Answer>
}

const data = (await (await fetch('data.json')).json()) as Data
const byId = new Map(data.photos.map((p) => [p.id, p]))
showPlain(
  data.photos.map((p) => ({
    id: p.id, name: p.name, folder: '', path: `photos/${p.id}.jpg`, thumb: `thumbs/${p.id}.jpg`, text: p.text, taken: p.taken, mtime: p.taken,
    width: p.thumb[0], height: p.thumb[1], fullWidth: p.width, fullHeight: p.height, webSafe: true, favorite: p.favorite, rating: 0, flag: 'none',
  })) as Parameters<typeof showPlain>[0],
  data.photos.filter((p) => p.favorite).map((p) => p.id),
  data.albums,
)
// Every visit starts the same, whatever the last one left.
for (const k of Object.keys(localStorage)) if (k.startsWith('opal.')) localStorage.removeItem(k)
localStorage.setItem('opal.welcomed', 'true')
localStorage.setItem('opal.theme', '"light"')
localStorage.setItem('opal.details', 'true')
localStorage.setItem('opal.zoom', '2.5')
const warmed = new Map<number, HTMLImageElement>() // kept, so the browser keeps them ready to draw
drive((query) =>
  answer(query, data.photos, data.searches, data.pets).hits.slice(0, 16).forEach(([id]) => {
    if (warmed.has(id)) return
    const img = new Image()
    img.src = `thumbs/${id}.jpg`
    warmed.set(id, img)
    void img.decode().catch(() => {})
  }),
)

const soon = (ms: number) => new Promise((r) => setTimeout(r, ms))
const card = async (id: number) => (await mock.cards([id]))[0]

export const site: Api = {
  ...mock,
  async search(query, limit) {
    await soon(90)
    const { hits, ...a } = answer(query, data.photos, data.searches, data.pets)
    const cards = await mock.cards(hits.slice(0, limit).map((h) => h[0]))
    return { ...a, elapsedMs: 90, cards: cards.map((c, i): Card => ({ ...c, weak: !hits[i][1], matched: hits[i][2] })) }
  },
  chapters: async (view) => (view.kind === 'all' || view.kind === 'folder' ? Promise.all(data.chapters.map(async (c) => ({ ...c, covers: await mock.cards(c.covers) }))) : []),
  similar: async (id, limit) => mock.cards(byId.get(id)!.similar.slice(0, limit)),
  async imageDetail(id) {
    const p = byId.get(id)!
    const facts = p.at && { make: null, model: null, lens: null, fNumber: null, exposure: null, iso: null, focalMm: null, lat: p.at[0], lon: p.at[1], orientation: 1 }
    const place = data.places.find((x) => `${x.city}, ${x.cc}` === p.city)
    return { ...(await mock.imageDetail(id)), source: 'Pictures', size: p.size, facts, place: place ? `${place.city}, ${place.country}` : null }
  },
  textLines: async (id) => byId.get(id)!.lines,
  memories: async () => Promise.all(data.memories.map(async (m) => ({ ...m, coverCard: await card(m.cover) }))),
  themes: async () => Promise.all(data.themes.map(async (t) => ({ title: t.title, count: t.ids.length, cover: await card(t.ids[0]), covers: await mock.cards(t.ids.slice(0, 3)) }))),
  themePhotos: async (title) => mock.cards(data.themes.find((t) => t.title === title)?.ids ?? []),
  people: async () => [],
  places: async () => Promise.all(data.places.map(async (p) => ({ ...p, cover: await card(p.cover) }))),
  mediaTypes: async () => data.kinds,
  sources: async () => [{ id: 's1', name: 'Pictures', path: '/Users/you/Pictures', online: true, lastScanAt: 1, cloudOnly: 0 }],
  overview: async () => ({ ...(await mock.overview()), read: data.photos.length, understood: data.photos.length, seen: data.photos.length }),
  updateReady: async () => null,
  phones: async () => [],
  openTakeout: async () => {},
  src: (path) => path,
}
