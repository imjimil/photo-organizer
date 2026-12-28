import { forwardRef, useRef, useState } from 'react'
import { forgetAll, recentSearches } from '../lib/recent'
import { Icon } from './Icon'
import { SearchPanel, type Option, type Suggestions } from './SearchPanel'

interface Props {
  value: string
  busy: boolean
  suggestions: Suggestions
  /** The field was opened: what it suggests is read if it hasn't been. */
  onOpen: () => void
  onChange: (q: string) => void
  onCommit: (q: string) => void
}

/** Search: a glass capsule that widens while in use; while it is empty, a panel shows what it can find here. */
export const SearchField = forwardRef<HTMLInputElement, Props>(function SearchField({ value, busy, suggestions, onOpen, onChange, onCommit }, ref) {
  const box = useRef<HTMLDivElement>(null)
  const [focused, setFocused] = useState(false)
  const [active, setActive] = useState(-1)
  const [recents, setRecents] = useState<string[]>([])
  const options = useRef<Option[]>([])
  const open = focused && !value
  const leave = () => box.current?.querySelector('input')?.blur()

  const step = (by: 1 | -1) =>
    setActive((a) => {
      const n = options.current.length
      const next = a < 0 ? (by > 0 ? 0 : n - 1) : (a + by + n) % n
      document.getElementById(`search-option-${next}`)?.scrollIntoView({ block: 'nearest' })
      return next
    })

  return (
    <div ref={box} className={['search', focused && 'focused', value && 'filled'].filter(Boolean).join(' ')} role="search">
      <div className="search-box">
        <Icon name="search" />
        <input
          ref={ref}
          value={value}
          placeholder={focused ? 'What, who, where, or a feeling' : 'Search'}
          aria-label="Search photos"
          role="combobox"
          aria-expanded={open}
          aria-controls="search-panel"
          aria-activedescendant={open && active >= 0 ? `search-option-${active}` : undefined}
          spellCheck={false}
          autoComplete="off"
          onFocus={() => {
            setRecents(recentSearches().slice(0, 4))
            setFocused(true)
            onOpen()
          }}
          onBlur={() => {
            setFocused(false)
            setActive(-1)
          }}
          onChange={(e) => {
            setActive(-1)
            onChange(e.target.value)
          }}
          onKeyDown={(e) => {
            if (e.nativeEvent.isComposing) return
            if (open && e.key === 'ArrowDown') step(1)
            else if (open && e.key === 'ArrowUp') step(-1)
            else if (e.key === 'Enter') {
              if (open && active >= 0) options.current[active]?.run()
              else onCommit(value)
              setActive(-1)
            } else if (e.key === 'Escape') {
              if (value) onChange('')
              else leave()
            } else return
            e.preventDefault()
          }}
        />
        {busy && <span className="spinner" aria-label="Searching" />}
        {value && !busy && (
          <button className="clear" aria-label="Clear search" onMouseDown={(e) => e.preventDefault()} onClick={() => onChange('')}>
            <Icon name="close" />
          </button>
        )}
      </div>
      {open && (
        <SearchPanel
          s={{
            ...suggestions,
            onPerson: (p) => (leave(), suggestions.onPerson(p)),
            onPlace: (c) => (leave(), suggestions.onPlace(c)),
          }}
          recents={recents}
          active={active}
          onOptions={(o) => {
            options.current = o
          }}
          onText={onChange}
          onRun={(q) => {
            onChange(q)
            onCommit(q)
          }}
          onForget={() => {
            forgetAll()
            setRecents([])
          }}
        />
      )}
    </div>
  )
})
