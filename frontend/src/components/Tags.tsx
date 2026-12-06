import { useId, useState } from 'react'
import { splitTags } from '../lib/tags'
import { Icon } from './Icon'

/** A photo's tags as removable chips, and a field that adds more (Enter or comma), suggesting known tags. */
export function Tags({ tags, known, onAdd, onRemove, onOpen }: { tags: string[]; known: string[]; onAdd: (tags: string[]) => void; onRemove: (tag: string) => void; onOpen: (tag: string) => void }) {
  const [draft, setDraft] = useState('')
  const list = useId()
  const commit = (text = draft) => {
    const add = splitTags(text).filter((t) => !tags.some((have) => have.toLowerCase() === t.toLowerCase()))
    setDraft('')
    if (add.length) onAdd(add)
  }
  return (
    <div className="tags" role="group" aria-label="Tags">
      <Icon name="tag" />
      {tags.map((t) => (
        <span key={t} className="tag-chip">
          <button className="tag-name" onClick={() => onOpen(t)} title={`Show photos tagged “${t}”`}>
            {t}
          </button>
          <button className="tag-remove" aria-label={`Remove tag ${t}`} onClick={() => onRemove(t)}>
            <Icon name="close" />
          </button>
        </span>
      ))}
      <input
        className="tag-input"
        value={draft}
        list={list}
        placeholder={tags.length ? 'Add' : 'Add a tag'}
        aria-label="Add a tag"
        onChange={(e) => (e.target.value.endsWith(',') ? commit(e.target.value) : setDraft(e.target.value))}
        onKeyDown={(e) => {
          if (e.key === 'Enter') commit()
          if (e.key === 'Escape') (e.target as HTMLInputElement).blur()
          e.stopPropagation() // typing a tag must not rate, flag or page the viewer
        }}
        onBlur={() => commit()}
      />
      <datalist id={list}>
        {known
          .filter((k) => !tags.includes(k))
          .map((k) => (
            <option key={k} value={k} />
          ))}
      </datalist>
    </div>
  )
}
