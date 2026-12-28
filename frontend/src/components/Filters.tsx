import { useEffect, useState } from 'react'
import { api, type City, type MediaType, type Person, type Source, type Understood } from '../api'
import { filtersIn, withFilter, type FilterKind } from '../lib/filters'
import { MEDIA } from '../lib/media'
import { withoutWords } from '../lib/palette'
import { personQuery } from '../lib/people'
import { placeQuery } from '../lib/places'
import type { Month } from '../lib/timeline'
import { Icon } from './Icon'
import type { MenuEntry } from './Menu'

interface Props {
  query: string
  onQuery: (q: string) => void
  understood: Understood[]
  people: Person[]
  places: City[]
  media: [MediaType, number][]
  sources: Source[]
  onMenu: (m: { x: number; y: number; entries: MenuEntry[] }) => void
  /** Absent when there is nothing new to save. */
  onSave?: () => void
}

type Choice = { label: string; filter: string }

const EN = new Intl.DateTimeFormat('en', { month: 'long' })
const HERE = new Intl.DateTimeFormat(undefined, { month: 'long' })
const dayOf = (month: string) => new Date(+month.slice(0, 4), +month.slice(5) - 1, 1)

/** What Opal understood, then filters for what this library has: date, people, place, kind, folder. */
export function Filters({ query, onQuery, understood, people, places, media, sources, onMenu, onSave }: Props) {
  const [months, setMonths] = useState<Month[]>([])
  useEffect(() => {
    let live = true
    api.months({ kind: 'all' }).then((m) => live && setMonths(m), () => {})
    return () => {
      live = false
    }
  }, [])
  const { filters } = filtersIn(query)

  const years = [...new Set(months.map(([m]) => m.slice(0, 4)))]
  const dates = years.map((y) => ({
    year: y,
    // The search reads English month names; people read their own.
    months: months.filter(([m]) => m.startsWith(y)).map(([m]) => ({ label: `${HERE.format(dayOf(m))} ${y}`, filter: `${EN.format(dayOf(m))} ${y}` })),
  }))
  const named = people.filter((p) => p.name !== null && !p.hidden).sort((a, b) => b.photos - a.photos)
  const lists: { kind: FilterKind; title: string; any: string; choices: Choice[] }[] = [
    { kind: 'date', title: 'Date', any: 'Any Date', choices: dates.flatMap((d) => [{ label: d.year, filter: `from ${d.year}` }, ...d.months]) },
    { kind: 'person', title: 'People', any: 'Anyone', choices: named.slice(0, 40).map((p) => ({ label: p.name!, filter: personQuery(p.name!) })) },
    { kind: 'place', title: 'Place', any: 'Anywhere', choices: [...places].sort((a, b) => b.count - a.count).slice(0, 40).map((c) => ({ label: c.city, filter: placeQuery(c) })) },
    {
      kind: 'kind',
      title: 'Kind',
      any: 'Any Kind',
      choices: [...media.map(([t]) => ({ label: MEDIA[t].label, filter: MEDIA[t].query })), { label: 'With Words', filter: 'has:text' }, { label: 'Images Only', filter: 'type:visual' }],
    },
    { kind: 'folder', title: 'Folder', any: 'Any Folder', choices: sources.length > 1 ? sources.map((s) => ({ label: s.name, filter: `in:"${s.name}"` })) : [] },
  ]
  const same = (a: string | undefined, b: string) => a?.toLowerCase() === b.toLowerCase()

  return (
    <div className="filters" role="group" aria-label="Filter results">
      {understood
        .filter((u) => !Object.values(filters).some((f) => same(f, u.text)))
        .map((u) => (
          <span key={u.text} className="chip understood" title={`Understood “${u.text}”`}>
            <Icon
              name={u.what === 'date' ? 'calendar' : u.what === 'camera' ? 'camera' : u.what === 'rating' ? 'star' : u.what === 'flag' ? (u.label === 'Picks' ? 'flag' : 'reject') : u.label === 'Videos' ? 'play' : 'image'}
              filled={u.label === 'Videos' || u.what === 'rating'}
            />
            {u.label}
            <button aria-label={`Remove ${u.label}`} onClick={() => onQuery(withoutWords(query, u.text))}>
              <Icon name="close" />
            </button>
          </span>
        ))}
      {lists
        .filter((l) => l.choices.length > 0 || filters[l.kind])
        .map((l) => {
          const now = filters[l.kind]
          const set = (filter: string | null) => () => onQuery(withFilter(query, l.kind, filter))
          const entry = (c: Choice): MenuEntry => ({ label: c.label, icon: same(now, c.filter) ? 'check' : undefined, run: set(c.filter) })
          return (
            <button
              key={l.kind}
              className="chip pick"
              aria-haspopup="menu"
              aria-pressed={!!now}
              aria-label={`${l.title}: ${l.choices.find((c) => same(now, c.filter))?.label ?? now ?? l.any}`}
              onClick={(e) => {
                const r = e.currentTarget.getBoundingClientRect()
                onMenu({
                  x: r.left,
                  y: r.bottom + 6,
                  entries: [
                    { label: l.any, icon: now ? undefined : 'check', run: set(null) },
                    'separator',
                    ...(l.kind === 'date' ? dates.map((d): MenuEntry => ({ label: d.year, icon: now?.endsWith(d.year) ? 'check' : undefined, submenu: [entry({ label: `All of ${d.year}`, filter: `from ${d.year}` }), 'separator', ...d.months.map(entry)] })) : l.choices.map(entry)),
                  ],
                })
              }}
            >
              {now ? (l.choices.find((c) => same(now, c.filter))?.label ?? now) : l.title}
              <Icon name="right" />
            </button>
          )
        })}
      {onSave && (
        <button className="chip save-smart" onClick={onSave} title="Keep this search in the sidebar; it updates as photos change">
          <Icon name="sparkle" />
          Save as Smart Album
        </button>
      )}
    </div>
  )
}
