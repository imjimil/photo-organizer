import { isMac } from '../lib/platform'
import { useState } from 'react'
import { api, type Person } from '../api'

/**
 * Everyone found in the photos, as round faces with their names (or "Add Name"). Clicking a face opens their
 * photos; clicking the name names them in place. Hidden people wait folded at the end.
 */
export function People({
  people,
  onOpen,
  onName,
  onMenu,
}: {
  people: Person[]
  onOpen: (p: Person) => void
  onName: (p: Person, name: string) => void
  onMenu: (p: Person, e: React.MouseEvent) => void
}) {
  const [naming, setNaming] = useState<number | null>(null)
  const [showHidden, setShowHidden] = useState(false)
  const shown = people.filter((p) => !p.hidden)
  const hidden = people.filter((p) => p.hidden)

  const tile = (p: Person) => (
    <div key={p.id} className={p.hidden ? 'person hidden' : 'person'} onContextMenu={(e) => (e.preventDefault(), onMenu(p, e))}>
      <button className="person-face" onClick={() => onOpen(p)} aria-label={`${p.name ?? 'Unnamed person'}, ${p.photos} photos`}>
        <img src={api.src(p.face)} alt="" draggable={false} loading="lazy" onError={(e) => (e.currentTarget.style.display = 'none')} />
      </button>
      {naming === p.id ? (
        <input
          className="person-name-input"
          autoFocus
          defaultValue={p.name ?? ''}
          placeholder="Name"
          aria-label="Name"
          maxLength={80}
          onFocus={(e) => e.currentTarget.select()}
          onKeyDown={(e) => {
            if (e.key === 'Enter') e.currentTarget.blur()
            if (e.key === 'Escape') {
              e.currentTarget.value = p.name ?? ''
              e.currentTarget.blur()
            }
          }}
          onBlur={(e) => {
            setNaming(null)
            const name = e.currentTarget.value.trim()
            if (name && name !== p.name) onName(p, name)
          }}
        />
      ) : (
        <button className={p.name ? 'person-name' : 'person-name unnamed'} onClick={() => setNaming(p.id)}>
          {p.name ?? 'Add Name'}
        </button>
      )}
      <span className="person-count">{p.photos.toLocaleString()}</span>
    </div>
  )

  return (
    <div className="people">
      <div className="people-grid">{shown.map(tile)}</div>
      {hidden.length > 0 && (
        <>
          <button className="people-hidden-toggle" aria-expanded={showHidden} onClick={() => setShowHidden((v) => !v)}>
            {showHidden ? 'Hide' : 'Show'} {hidden.length.toLocaleString()} hidden {hidden.length === 1 ? 'person' : 'people'}
          </button>
          {showHidden && <div className="people-grid">{hidden.map(tile)}</div>}
        </>
      )}
      <p className="places-credit">Faces are found and grouped on this {isMac ? 'Mac' : 'PC'}; nothing is sent anywhere. Name someone to find them by name in search.</p>
    </div>
  )
}
