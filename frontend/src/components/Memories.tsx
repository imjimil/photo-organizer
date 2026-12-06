import { api, type Memory } from '../api'
import { memoryDates } from '../lib/memories'

/** Memories as big cover tiles: title and dates over the photo. */
export function Memories({ memories, onOpen }: { memories: Memory[]; onOpen: (m: Memory) => void }) {
  return (
    <div className="memories">
      {memories.map((m) => (
        <button key={`${m.kind} ${m.start}`} className="memory" onClick={() => onOpen(m)}>
          {m.coverCard ? <img src={api.src(m.coverCard.thumb)} alt="" draggable={false} loading="lazy" /> : <span className="memory-blank" />}
          <span className="memory-text">
            <span className="memory-title">{m.title}</span>
            <span className="memory-dates">
              {memoryDates(m)} · {m.ids.length.toLocaleString()} {m.ids.length === 1 ? 'item' : 'items'}
            </span>
          </span>
        </button>
      ))}
    </div>
  )
}
