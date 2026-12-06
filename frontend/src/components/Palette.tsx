import { useLayoutEffect, useRef, useState } from 'react'
import { rank } from '../lib/palette'
import { Icon, type IconName } from './Icon'

export interface Command {
  label: string
  /** Where it lives, shown on the right ("Go to", "View"…). */
  group: string
  icon?: IconName
  /** Display form of its shortcut, if any. */
  keys?: string
  run: () => void
}

interface Props {
  /** Built once when the palette opens. */
  commands: () => Command[]
  onSearch: (query: string) => void
  onClose: () => void
}

/** ⌘K / Ctrl+K: every view, album, folder, layout and action from one field; anything else searches the library. */
export function Palette({ commands: build, onSearch, onClose }: Props) {
  const [commands] = useState(build)
  const [query, setQuery] = useState('')
  const [active, setActive] = useState(0)
  const list = useRef<HTMLDivElement>(null)
  const q = query.trim()
  const shown: Command[] = [
    ...rank(commands, q),
    ...(q ? [{ label: `Search photos for “${q}”`, group: 'Search', icon: 'search' as const, run: () => onSearch(q) }] : []),
  ]
  const at = Math.min(active, shown.length - 1)

  useLayoutEffect(() => {
    list.current?.querySelector('[aria-selected="true"]')?.scrollIntoView({ block: 'nearest' })
  }, [at, query])

  const run = (c: Command | undefined) => {
    if (!c) return
    onClose()
    c.run()
  }

  return (
    <div className="palette-scrim" onPointerDown={(e) => e.target === e.currentTarget && onClose()}>
      <div className="palette" role="dialog" aria-label="Command palette">
        <div className="palette-field">
          <Icon name="search" />
          <input
            autoFocus
            value={query}
            placeholder="Go to, change the view, or search"
            aria-label="Command"
            aria-controls="palette-list"
            aria-activedescendant={shown.length ? `palette-${at}` : undefined}
            onChange={(e) => {
              setQuery(e.target.value)
              setActive(0)
            }}
            onKeyDown={(e) => {
              if (e.key === 'ArrowDown') setActive((a) => Math.min(shown.length - 1, a + 1))
              else if (e.key === 'ArrowUp') setActive((a) => Math.max(0, a - 1))
              else if (e.key === 'Enter') run(shown[at])
              else if (e.key === 'Escape') onClose()
              else return
              e.preventDefault()
              e.stopPropagation()
            }}
          />
        </div>
        <div className="palette-list" id="palette-list" role="listbox" ref={list}>
          {shown.map((c, i) => (
            <div
              key={`${c.group}/${c.label}`}
              id={`palette-${i}`}
              role="option"
              aria-selected={i === at}
              className="palette-row"
              onPointerMove={() => setActive(i)}
              onClick={() => run(c)}
            >
              {c.icon ? <Icon name={c.icon} /> : <span className="icon" />}
              <span className="palette-label">{c.label}</span>
              <span className="palette-meta">{c.keys ?? (i === 0 || shown[i - 1].group !== c.group ? c.group : '')}</span>
            </div>
          ))}
          {!shown.length && <div className="palette-empty">Type to search your photos</div>}
        </div>
      </div>
    </div>
  )
}
