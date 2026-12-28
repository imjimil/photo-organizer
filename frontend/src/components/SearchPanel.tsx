import { useEffect, useRef, useState, type ReactNode } from 'react'
import { api, type City, type Person } from '../api'
import { feelings, FEELINGS, keepFeelings, keptFeelings, type Feeling } from '../lib/feelings'
import { Icon } from './Icon'

export interface Suggestions {
  people: Person[]
  places: City[]
  /** The search models are on this computer, so feelings can be tried on this library. */
  ready: boolean
  /** Nothing is being indexed: what has no answer now won't have one in a minute. */
  settled: boolean
  onPerson: (p: Person) => void
  onPlace: (c: City) => void
}

export interface Option {
  key: string
  run: () => void
}

const TIPS = [
  { insert: '"', label: '"exact words"', note: 'These words, in this order' },
  { insert: '+', label: '+word', note: 'Must contain this word' },
  { insert: 'in:', label: 'in:folder', note: 'Only this folder' },
]

/** A different few each day. */
const today = () => {
  const from = Math.floor(Date.now() / 86_400_000) % FEELINGS.length
  return [...FEELINGS.slice(from), ...FEELINGS.slice(0, from)]
}

function useFeelings(ready: boolean, settled: boolean) {
  const [state, setState] = useState(keptFeelings)
  const sure = useRef(settled)
  useEffect(() => {
    sure.current = settled
  }, [settled])
  useEffect(() => {
    if (!ready || keptFeelings().done) return
    let live = true
    void (async () => {
      const found: Feeling[] = []
      for await (const f of feelings((q) => api.search(q, 12), today(), 3, () => live)) {
        if (!live) return // typing closes the panel: the search it starts goes first
        found.push(f)
        setState({ found: [...found], done: false })
      }
      if (!live) return
      if (sure.current || found.length === 3) keepFeelings(found)
      setState({ found, done: true })
    })()
    return () => {
      live = false
    }
  }, [ready])
  return state
}

/** What search can do, with this library's own photos: shown while the field is open and empty. */
export function SearchPanel({ s, recents, active, onOptions, onText, onRun, onForget }: {
  s: Suggestions
  recents: string[]
  active: number
  /** Everything the arrow keys go through, in order. */
  onOptions: (o: Option[]) => void
  onText: (q: string) => void
  /** Runs a finished search, and remembers it. */
  onRun: (q: string) => void
  onForget: () => void
}) {
  const { found, done } = useFeelings(s.ready, s.settled)
  const people = s.people.filter((p) => !p.hidden && p.name !== null).sort((a, b) => b.photos - a.photos).slice(0, 6)
  const places = [...s.places].sort((a, b) => b.count - a.count).slice(0, 5)

  const options: Option[] = [
    ...found.map((f) => ({ key: `f${f.query}`, run: () => onRun(f.query) })),
    ...people.map((p) => ({ key: `p${p.id}`, run: () => s.onPerson(p) })),
    ...places.map((c) => ({ key: `c${c.cc} ${c.city}`, run: () => s.onPlace(c) })),
    ...recents.map((r) => ({ key: `r${r}`, run: () => onRun(r) })),
    ...TIPS.map((t) => ({ key: `t${t.insert}`, run: () => onText(t.insert) })),
  ]
  useEffect(() => onOptions(options))
  const option = (key: string, className: string, children: ReactNode, title?: string) => {
    const i = options.findIndex((o) => o.key === key)
    return (
      <button key={key} id={`search-option-${i}`} className={className} role="option" aria-selected={i === active} tabIndex={-1} title={title} onClick={options[i].run}>
        {children}
      </button>
    )
  }

  return (
    <div className="popover search-panel" role="listbox" id="search-panel" aria-label="Suggestions" onMouseDown={(e) => e.preventDefault()}>
      {s.ready && (found.length > 0 || !done) && (
        <section>
          <h3>Search by feeling</h3>
          {found.map((f) =>
            option(
              `f${f.query}`,
              'feel',
              <>
                <span className="feel-photos">{f.cards.map((c) => <img key={c.id} src={api.src(c.thumb)} alt="" draggable={false} />)}</span>
                <span className="feel-words">{f.query}</span>
              </>,
            ),
          )}
          {/* Holds the place of what is still being looked for, so nothing below moves as it comes. */}
          {!done && Array.from({ length: 3 - found.length }, (_, i) => <div key={i} className="feel waiting" aria-hidden="true"><span className="feel-photos" /></div>)}
        </section>
      )}
      {people.length > 0 && (
        <section>
          <h3>People</h3>
          <div className="panel-faces">
            {people.map((p) =>
              option(
                `p${p.id}`,
                'panel-face',
                <>
                  <span className="face">{p.face && <img src={api.src(p.face)} alt="" draggable={false} onError={(e) => (e.currentTarget.style.display = 'none')} />}</span>
                  <span className="who">{p.name}</span>
                </>,
              ),
            )}
          </div>
        </section>
      )}
      {places.length > 0 && (
        <section>
          <h3>Places</h3>
          <div className="panel-places">{places.map((c) => option(`c${c.cc} ${c.city}`, 'panel-place', c.city, c.country))}</div>
        </section>
      )}
      {recents.length > 0 && (
        <section>
          <h3>
            Recent
            <button tabIndex={-1} onClick={onForget}>
              Clear
            </button>
          </h3>
          {recents.map((r) =>
            option(
              `r${r}`,
              'panel-recent',
              <>
                <Icon name="clock" />
                <span>{r}</span>
              </>,
            ),
          )}
        </section>
      )}
      <section className="panel-tips">
        {TIPS.map((t) => option(`t${t.insert}`, 'panel-tip', t.label, t.note))}
      </section>
    </div>
  )
}
