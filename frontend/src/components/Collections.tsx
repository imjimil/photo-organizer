import { useLayoutEffect, useRef, useState, type CSSProperties, type MouseEvent, type ReactNode } from 'react'
import { api, type City, type ImportBatch, type MediaType, type Memory, type Person, type PhotoTheme } from '../api'
import { IMPORT_ICON, importedOn } from '../lib/importCopy'
import { MEDIA } from '../lib/media'
import { memoryDates } from '../lib/memories'
import type { Pin } from '../lib/pins'
import type { CollectionKind, Loaded } from './CollectionPage'
import { Icon, type IconName } from './Icon'
import { NameRow } from './NameRow'

interface Props {
  memories: Loaded<Memory>
  people: Loaded<Person>
  places: Loaded<City>
  themes: Loaded<PhotoTheme>
  media: [MediaType, number][]
  imports: ImportBatch[]
  tags: [string, number][]
  /** How many groups, once they have been looked for: finding them takes a while, so it isn't done for this. */
  duplicates: number | null
  hidden: number
  failed: number
  pins: Pin[]
  renamingImport: number | null
  onPage: (kind: CollectionKind | 'hidden') => void
  onMemory: (m: Memory) => void
  onPerson: (p: Person) => void
  onPersonMenu: (p: Person, e: MouseEvent) => void
  onPlace: (c: City) => void
  onTheme: (t: PhotoTheme) => void
  onThemeMenu: (e: MouseEvent, t: PhotoTheme) => void
  onMedia: (t: MediaType) => void
  onTag: (t: string) => void
  onImport: (b: ImportBatch) => void
  onImportMenu: (b: ImportBatch, e: MouseEvent) => void
  onRenameImport: (id: number | null, name?: string) => void
  onAttention: () => void
  onPin: (pin: Pin) => void
  /** Right-click: a menu with Show in Sidebar. */
  onPinMenu: (pin: Pin, e: MouseEvent) => void
}

const n = (x: number) => x.toLocaleString()
const some = <T,>(d: Loaded<T>): T[] => (Array.isArray(d) ? d : [])
const blank = (src: string | undefined) => (src ? <img src={src} alt="" draggable={false} loading="lazy" decoding="async" onError={(e) => (e.currentTarget.style.display = 'none')} /> : null)

/** Everything Opal gathers from the library, a shelf each. See DESIGN.md, Collections. */
export function Collections(p: Props) {
  const ref = useRef<HTMLDivElement>(null)
  const [width, setWidth] = useState(0)
  useLayoutEffect(() => {
    setWidth(ref.current!.clientWidth)
    const ro = new ResizeObserver(([e]) => setWidth(Math.round(e.contentRect.width)))
    ro.observe(ref.current!)
    return () => ro.disconnect()
  }, [])
  /** How many columns at least `min` wide fit. */
  const fit = (min: number, gap: number) => Math.max(1, Math.floor((width + gap) / (min + gap)))

  const pinButton = (pin: Pin, label: string) => {
    const on = p.pins.includes(pin)
    const text = on ? `Remove ${label} from the sidebar` : `Show ${label} in the sidebar`
    return (
      <button className="pin-toggle" aria-pressed={on} aria-label={text} title={on ? 'Remove from Sidebar' : 'Show in Sidebar'} onClick={() => p.onPin(pin)}>
        <Icon name="sidebar" />
      </button>
    )
  }
  const shelf = (kind: CollectionKind, title: string, columns: string, items: ReactNode[]) =>
    items.length > 0 && (
      <section className="shelf">
        <header onContextMenu={(e) => (e.preventDefault(), p.onPinMenu(kind as Pin, e))}>
          <button className="shelf-title" onClick={() => p.onPage(kind)}>
            <h2>{title}</h2>
            <Icon name="right" />
          </button>
          {pinButton(kind as Pin, title)}
        </header>
        <div className="line" style={{ gridTemplateColumns: columns } as CSSProperties}>
          {items}
        </div>
      </section>
    )
  const even = (count: number) => `repeat(${count}, minmax(0, 1fr))`

  const memories = some(p.memories).slice(0, Math.min(3, fit(250, 12)))
  const people = some(p.people).filter((x) => !x.hidden)
  const faces = Math.max(3, fit(92, 22))
  const tiles = Math.max(2, fit(190, 12))
  const places = [...some(p.places)].sort((a, b) => b.count - a.count).slice(0, tiles)
  const themes = some(p.themes).slice(0, tiles)

  const row = (key: string, icon: IconName, label: string, count: string, onOpen: () => void, more: { pin?: Pin; title?: string; onMenu?: (e: MouseEvent) => void } = {}) => (
    <div key={key} className="coll-row" onContextMenu={(e) => (e.preventDefault(), more.onMenu ? more.onMenu(e) : more.pin && p.onPinMenu(more.pin, e))}>
      <button className="side-row" title={more.title} onClick={onOpen}>
        <Icon name={icon} />
        <span className="label">{label}</span>
        <span className="count">{count}</span>
      </button>
      {more.pin && pinButton(more.pin, label)}
    </div>
  )

  const lists: { title: string; rows: ReactNode[] }[] = [
    { title: 'Media types', rows: p.media.map(([t, c]) => row(t, MEDIA[t].icon, MEDIA[t].label, n(c), () => p.onMedia(t), { pin: `media:${t}` })) },
    {
      title: 'Imports',
      rows: p.imports.map((b) =>
        p.renamingImport === b.id ? (
          <NameRow key={b.id} initial={b.name} icon={IMPORT_ICON[b.kind]} placeholder="Import name" onDone={(name) => p.onRenameImport(b.id, name)} />
        ) : (
          row(String(b.id), IMPORT_ICON[b.kind], b.name, n(b.count), () => p.onImport(b), { pin: `import:${b.id}`, title: importedOn(b.at), onMenu: (e) => p.onImportMenu(b, e) })
        ),
      ),
    },
    { title: 'Tags', rows: p.tags.map(([t, c]) => row(t, 'tag', t, n(c), () => p.onTag(t), { pin: `tag:${t}` })) },
    {
      title: 'Utilities',
      rows: [
        row('duplicates', 'copy', 'Duplicates', p.duplicates === null ? '' : n(p.duplicates), () => p.onPage('duplicates'), { pin: 'duplicates' }),
        ...(p.hidden > 0 ? [row('hidden', 'hidden', 'Hidden', n(p.hidden), () => p.onPage('hidden'), { pin: 'hidden' })] : []),
        ...(p.failed > 0 ? [row('failed', 'warning', 'Couldn’t be read', n(p.failed), p.onAttention)] : []),
      ],
    },
  ]

  const waiting = p.memories === null || p.people === null || p.places === null || p.themes === null
  const nothing = !waiting && !memories.length && !people.length && !places.length && !themes.length
  return (
    <div ref={ref} className="collections">
      {width > 0 && (
        <>
          {nothing && <p className="shelf-none">Memories, people, places and themes gather here as Opal gets to know your photos.</p>}
          {shelf(
            'memories',
            'Memories',
            memories.length === 3 ? '1.7fr 1fr 1fr' : memories.length === 2 ? '1.7fr 1fr' : '1fr',
            memories.map((m) => (
              <button key={`${m.kind} ${m.start}`} className="shelf-tile tall" onClick={() => p.onMemory(m)}>
                {blank(m.coverCard ? api.src(m.coverCard.thumb) : undefined)}
                <span className="shelf-text">
                  <strong>{m.title}</strong>
                  <span>{memoryDates(m)}</span>
                </span>
              </button>
            )),
          )}
          {shelf(
            'people',
            'People',
            `repeat(${faces}, minmax(0, 1fr))`,
            people.slice(0, faces).map((x) => (
              <button key={x.id} className="shelf-face" onClick={() => p.onPerson(x)} onContextMenu={(e) => (e.preventDefault(), p.onPersonMenu(x, e))} aria-label={`${x.name ?? 'Unnamed person'}, ${x.photos} photos`}>
                <span className="face">{blank(x.face ? api.src(x.face) : undefined)}</span>
                <span className={x.name ? 'who' : 'who unnamed'}>{x.name ?? 'Unnamed'}</span>
              </button>
            )),
          )}
          {shelf(
            'places',
            'Places',
            even(places.length < 3 ? tiles : places.length),
            places.map((c) => (
              <button key={`${c.cc} ${c.city}`} className="shelf-tile" onClick={() => p.onPlace(c)}>
                {blank(c.cover ? api.src(c.cover.thumb) : undefined)}
                <span className="shelf-text one">
                  <strong>{c.city}</strong>
                  <span>{n(c.count)}</span>
                </span>
              </button>
            )),
          )}
          {shelf(
            'themes',
            'Themes',
            even(themes.length < 3 ? tiles : themes.length),
            themes.map((t) => (
              <button key={t.title} className="shelf-theme" onClick={() => p.onTheme(t)} onContextMenu={(e) => (e.preventDefault(), p.onThemeMenu(e, t))}>
                <span className="mosaic">{t.covers.map((c) => <img key={c.id} src={api.src(c.thumb)} alt="" draggable={false} loading="lazy" decoding="async" />)}</span>
                <span className="under">
                  <strong>{t.title}</strong> <span>{n(t.count)}</span>
                </span>
              </button>
            )),
          )}
          <div className="lists">
            {lists.map((l) => l.rows.length > 0 && <Rows key={l.title} title={l.title} rows={l.rows} open={l.title === 'Imports' && p.renamingImport !== null} />)}
          </div>
        </>
      )}
    </div>
  )
}

/** A titled list of at most five rows, the rest a click away. */
function Rows({ title, rows, open }: { title: string; rows: ReactNode[]; open: boolean }) {
  const [all, setAll] = useState(false)
  const shown = all || open || rows.length <= 6 ? rows : rows.slice(0, 5)
  return (
    <section>
      <h2>{title}</h2>
      {shown}
      {shown.length < rows.length && (
        <button className="lists-more" onClick={() => setAll(true)}>
          Show all {n(rows.length)}
        </button>
      )}
    </section>
  )
}
