import { filtersIn } from '../lib/filters'
import type { Matched, SearchResult, Understood } from '../api'

/** What the real engine answered (crates/opal-core/examples/site_demo.rs): photo id, strong match, why. */
export type Hit = [number, boolean, Matched[]]
export interface Answer {
  hits: Hit[]
  exact: string[]
  understood: Understood[]
}
export interface SitePhoto {
  id: number
  taken: number
  /** "Paris, FR", as the place filter says it. */
  city: string | null
  text: string
  width: number
  height: number
}

const plain = (q: string) => q.toLowerCase().replace(/[’']/g, '').replace(/[^\p{L}\p{N}"]+/gu, ' ').trim()

function filterOf(photos: Map<number, SitePhoto>, kind: string, filter: string, pets: number[]): (id: number) => boolean {
  const said = /"([^"]*)"/.exec(filter)?.[1].toLowerCase()
  if (kind === 'place') return (id) => photos.get(id)!.city?.toLowerCase() === said
  if (kind === 'date') {
    const [first, year] = filter.toLowerCase().split(' ')
    return (id) => {
      const d = new Date(photos.get(id)!.taken * 1000)
      return d.getFullYear() === +year && (first === 'from' || d.toLocaleString('en', { month: 'long' }).toLowerCase() === first)
    }
  }
  if (filter === 'pets') return (id) => pets.includes(id)
  if (filter === 'has:text') return (id) => photos.get(id)!.text.trim() !== ''
  if (filter === 'type:visual') return (id) => photos.get(id)!.text.trim() === ''
  return () => kind === 'folder' // the demo has one folder, and no videos, screenshots or RAW
}

/** The website demo's search: answers the engine gave beforehand, and for other sentences those to its words. */
export function answer(query: string, photos: SitePhoto[], answers: Record<string, Answer>, pets: number[]): Answer & Pick<SearchResult, 'closest'> {
  const { words, filters } = filtersIn(query)
  const byId = new Map(photos.map((p) => [p.id, p]))
  const known = new Map(Object.entries(answers).map(([q, a]) => [plain(q), a]))
  const asked = plain(words)
  const quoted = [...words.matchAll(/"([^"]+)"/g)].map((m) => m[1])

  let found: Answer = { hits: [], exact: [], understood: [] }
  if (!asked) found.hits = photos.map((p) => [p.id, true, []])
  else if (known.has(asked)) found = known.get(asked)!
  else if (quoted.length) {
    found = { hits: photos.filter((p) => quoted.every((w) => p.text.replace(/\s+/g, ' ').toLowerCase().includes(w.toLowerCase()))).map((p) => [p.id, true, ['words']]), exact: quoted, understood: [] }
  } else {
    // Half-typed: the sentence it is on the way to. Otherwise each word's own best photos, those of several words first.
    const ahead = asked.length > 3 ? [...known.keys()].find((q) => q.startsWith(asked)) : undefined
    if (ahead) found = known.get(ahead)!
    else {
      const score = new Map<number, { s: number; hit: Hit }>()
      for (const word of new Set(asked.split(' ')))
        known.get(word)?.hits.slice(0, 30).forEach((hit, i) => {
          const was = score.get(hit[0])
          score.set(hit[0], { s: (was?.s ?? 0) + (hit[1] ? 2 : 1) / (i + 8), hit: was?.hit[1] ? was.hit : hit })
        })
      found = { hits: [...score.values()].sort((a, b) => b.s - a.s).map((x) => x.hit), exact: [], understood: [] }
    }
  }
  const tests = Object.entries(filters).map(([kind, f]) => filterOf(byId, kind, f.toLowerCase(), pets))
  const hits = found.hits.filter(([id]) => tests.every((t) => t(id)))
  return { ...found, hits, closest: hits.length > 0 && hits.every((h) => !h[1]) }
}
