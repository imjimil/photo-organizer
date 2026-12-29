import { isMac } from '../lib/platform'
import type { MouseEvent, ReactNode } from 'react'
import type { City, DupGroup, Memory, Person, PhotoTheme } from '../api'
import { Duplicates } from './Duplicates'
import { Memories } from './Memories'
import { People } from './People'
import { Places } from './Places'
import { Themes } from './Themes'

/** What a page shows: a list, null while it is read, or why it couldn't be. */
export type Loaded<T> = T[] | string | null

export type CollectionKind = 'memories' | 'themes' | 'people' | 'places' | 'duplicates'

interface Props {
  kind: CollectionKind
  memories: Loaded<Memory>
  themes: Loaded<PhotoTheme>
  people: Loaded<Person>
  places: Loaded<City>
  duplicates: Loaded<DupGroup>
  indexing: boolean
  /** The search models are not on this computer yet. */
  noModels: boolean
  onMemory: (m: Memory) => void
  onTheme: (t: PhotoTheme) => void
  onThemeMenu: (e: MouseEvent, t: PhotoTheme) => void
  onPerson: (p: Person) => void
  onNamePerson: (p: Person, name: string) => void
  onPersonMenu: (p: Person, e: MouseEvent) => void
  onPlace: (c: City) => void
  onTrash: (groups: number[][]) => Promise<void>
}

function page<T>(data: Loaded<T>, waiting: string, failed: string, none: string, why: ReactNode, show: (list: T[]) => ReactNode) {
  if (Array.isArray(data) && data.length > 0) return show(data)
  return (
    <div className="nothing">
      {data === null ? (
        <p>{waiting}</p>
      ) : (
        <>
          <h2>{typeof data === 'string' ? failed : none}</h2>
          <p>{typeof data === 'string' ? data : why}</p>
        </>
      )}
    </div>
  )
}

/** Memories, Themes, People, Places and Duplicates: the page, or what to say while there is nothing on it. */
export function CollectionPage(p: Props) {
  switch (p.kind) {
    case 'memories':
      return page(p.memories, 'Looking back…', 'Couldn’t gather memories', 'No memories yet', 'Photos from this week in past years, and trips away from home, gather here. Opal reads when and where each photo was taken.', (list) => (
        <Memories memories={list} onOpen={p.onMemory} />
      ))
    case 'themes':
      return page(
        p.themes,
        'Gathering themes…',
        'Couldn’t gather themes',
        'No themes yet',
        p.noModels
          ? 'Themes appear once Opal has looked at your photos. That needs the one-time model download.'
          : p.indexing
            ? 'Opal is still looking through your photos. Themes appear when it finishes.'
            : 'A theme is a scene, mood or subject that recurs in at least six photos, like golden hour, your dog, or quotes about home. Add more photos and they gather here.',
        (list) => <Themes themes={list} onOpen={p.onTheme} onMenu={p.onThemeMenu} />,
      )
    case 'people':
      return page(
        p.people,
        'Finding people…',
        'Couldn’t gather people',
        'No people yet',
        p.indexing
          ? 'Faces are grouped into people as your photos are looked at. Someone shows up once they are in three or more photos.'
          : `Someone shows up here once they are in three or more photos. Faces are found and grouped on this ${isMac ? 'Mac' : 'PC'} (People can be turned off in Settings).`,
        (list) => <People people={list} onOpen={p.onPerson} onName={p.onNamePerson} onMenu={p.onPersonMenu} />,
      )
    case 'places':
      return page(p.places, 'Finding places…', 'Couldn’t read places', 'No places yet', 'Photos with a location (most phone photos have one) show up here on a map, by country and city.', (list) => (
        <Places cities={list} onOpen={p.onPlace} />
      ))
    case 'duplicates':
      return page(
        p.duplicates,
        'Looking for duplicates…',
        'Couldn’t check for duplicates',
        'No duplicates',
        `Everything in your library appears once.${p.indexing ? ' Items still being indexed are checked when they finish.' : ''}`,
        (list) => <Duplicates key={list.map((g) => g.cards.map((c) => c.id).join()).join()} groups={list} onTrash={p.onTrash} />,
      )
  }
}
