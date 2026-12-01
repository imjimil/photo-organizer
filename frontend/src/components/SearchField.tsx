import { forwardRef, useState } from 'react'
import { mod } from '../api'
import { forgetAll, recentSearches } from '../lib/recent'
import { Icon } from './Icon'

interface Props {
  value: string
  busy: boolean
  onChange: (q: string) => void
  onCommit: (q: string) => void
}

const TIPS = [
  { insert: '"', label: '"exact words"', note: 'Match these words in order' },
  { insert: '+', label: '+word', note: 'Must contain this word' },
  { insert: 'visual: ', label: 'visual: rainy window', note: 'Search by how it looks' },
  { insert: 'in:', label: 'in:folder', note: 'Only this folder' },
]

/** Toolbar search: a glass capsule that widens while in use; shows recent searches and query tips while empty. */
export const SearchField = forwardRef<HTMLInputElement, Props>(function SearchField({ value, busy, onChange, onCommit }, ref) {
  const [focused, setFocused] = useState(false)
  const [active, setActive] = useState(-1)
  const [recents, setRecents] = useState<string[]>([])
  const open = focused && !value
  const options: { kind: 'recent' | 'tip'; text: string }[] = open
    ? [...recents.map((r) => ({ kind: 'recent' as const, text: r })), ...TIPS.map((t) => ({ kind: 'tip' as const, text: t.insert }))]
    : []

  const pick = (o: { kind: 'recent' | 'tip'; text: string }) => {
    if (o.kind === 'recent') {
      onChange(o.text)
      onCommit(o.text)
    } else onChange(o.text)
    setActive(-1)
  }

  return (
    <div className={['search', focused && 'focused', value && 'filled'].filter(Boolean).join(' ')} role="search">
      <div className="search-box">
        <Icon name="search" />
        <input
          ref={ref}
          value={value}
          placeholder="Search quotes"
          aria-label="Search quotes"
          spellCheck={false}
          autoComplete="off"
          onFocus={() => {
            setRecents(recentSearches())
            setFocused(true)
          }}
          onBlur={() => {
            setFocused(false)
            setActive(-1)
          }}
          onChange={(e) => onChange(e.target.value)}
          onKeyDown={(e) => {
            if (e.key === 'ArrowDown' && options.length) setActive((a) => (a + 1) % options.length)
            else if (e.key === 'ArrowUp' && options.length) setActive((a) => (a - 1 + options.length) % options.length)
            else if (e.key === 'Enter') {
              if (active >= 0 && options[active]) pick(options[active])
              else onCommit(value)
            } else if (e.key === 'Escape') {
              if (value) onChange('')
              else (e.target as HTMLInputElement).blur()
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
        <div className="popover" role="listbox" onMouseDown={(e) => e.preventDefault()}>
          {recents.length > 0 && (
            <>
              <div className="pop-title" style={{ display: 'flex' }}>
                Recent
                <button
                  style={{ marginLeft: 'auto', color: 'var(--accent)', fontWeight: 500 }}
                  onClick={() => {
                    forgetAll()
                    setRecents([])
                  }}
                >
                  Clear
                </button>
              </div>
              {recents.map((r, i) => (
                <button key={r} className="pop-item" role="option" aria-selected={active === i} onClick={() => pick({ kind: 'recent', text: r })}>
                  <Icon name="clock" />
                  <span>{r}</span>
                </button>
              ))}
            </>
          )}
          <div className="pop-title">Try</div>
          {TIPS.map((t, i) => (
            <button key={t.label} className="pop-item" role="option" aria-selected={active === recents.length + i} onClick={() => pick({ kind: 'tip', text: t.insert })}>
              <Icon name="search" />
              <code>{t.label}</code>
              <span className="note">{t.note}</span>
            </button>
          ))}
          <div className="pop-title" style={{ fontWeight: 400 }}>
            Describe a feeling or a moment, like “a morning run after losing someone”. {mod}F searches from anywhere.
          </div>
        </div>
      )}
    </div>
  )
})
