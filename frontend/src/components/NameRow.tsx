import { useState } from 'react'
import { Icon, type IconName } from './Icon'

/** A row being named in place: Enter or leaving keeps the name, Esc doesn't. */
export function NameRow({ initial, icon = 'album', placeholder = 'Album name', onDone }: { initial: string; icon?: IconName; placeholder?: string; onDone: (name?: string) => void }) {
  const [v, setV] = useState(initial)
  return (
    <div className="side-row" aria-current="true">
      <Icon name={icon} />
      <input
        autoFocus
        value={v}
        placeholder={placeholder}
        onFocus={(e) => e.target.select()}
        onChange={(e) => setV(e.target.value)}
        onBlur={() => onDone(v.trim() || undefined)}
        onKeyDown={(e) => {
          if (e.key === 'Enter') onDone(v.trim() || undefined)
          if (e.key === 'Escape') onDone(undefined)
        }}
      />
    </div>
  )
}
