import { useMemo, useState } from 'react'
import { api, type Card, type DupGroup } from '../api'
import { Sheet } from './Sheet'

interface Props {
  groups: DupGroup[]
  /** Moves the given files to the Trash, one list per group. */
  onTrash: (groups: number[][]) => Promise<void>
}

const ROW = 132
const files = (n: number) => `${n.toLocaleString()} ${n === 1 ? 'file' : 'files'}`

/** Groups of copies of the same quote. Each file toggles between Keep and Trash; one always stays. */
export function Duplicates({ groups, onTrash }: Props) {
  // Per-group set of ids marked for the Trash; starts from the engine's suggestion.
  const [marked, setMarked] = useState<Map<number, Set<number>>>(() => new Map())
  const [confirm, setConfirm] = useState<number[][] | null>(null)
  const [busy, setBusy] = useState(false)

  const trashOf = (g: DupGroup) => marked.get(g.cards[0].id) ?? new Set(g.trash)
  const toggle = (g: DupGroup, c: Card) => {
    const next = new Set(trashOf(g))
    if (next.has(c.id)) next.delete(c.id)
    else if (next.size < g.cards.length - 1) next.add(c.id)
    else return // the last kept copy cannot be trashed
    setMarked(new Map(marked).set(g.cards[0].id, next))
  }
  const all = useMemo(() => groups.map((g) => [...(marked.get(g.cards[0].id) ?? new Set(g.trash))]).filter((ids) => ids.length > 0), [groups, marked])
  const total = all.reduce((n, ids) => n + ids.length, 0)

  const run = async () => {
    if (!confirm) return
    setBusy(true)
    try {
      await onTrash(confirm)
      setConfirm(null)
    } finally {
      setBusy(false)
    }
  }

  return (
    <div className="dupes">
      <div className="dupes-summary">
        <p>
          {groups.length.toLocaleString()} {groups.length === 1 ? 'quote has' : 'quotes have'} more than one copy. Click a copy to keep it or move it to the
          Trash.
        </p>
        <button className="btn" disabled={total === 0} onClick={() => setConfirm(all)}>
          Clean Up All…
        </button>
      </div>
      {groups.map((g) => {
        const trash = trashOf(g)
        return (
          <section className="dupe-group" key={g.cards[0].id} aria-label={`${g.cards.length} copies`}>
            <div className="dupe-files">
              {g.cards.map((c) => {
                const out = trash.has(c.id)
                return (
                  <button
                    key={c.id}
                    className={out ? 'dupe out' : 'dupe'}
                    style={{ width: Math.round((ROW * c.width) / c.height) }}
                    onClick={() => toggle(g, c)}
                    aria-pressed={!out}
                    title={c.path}
                  >
                    <img src={api.src(c.thumb)} alt="" draggable={false} loading="lazy" style={{ height: ROW }} />
                    <span className="dupe-badge">{out ? 'Trash' : 'Keep'}</span>
                    <span className="dupe-name">{c.folder ? `${c.folder}/${c.name}` : c.name}</span>
                    <span className="dupe-meta">
                      {c.fullWidth} × {c.fullHeight}
                    </span>
                  </button>
                )
              })}
            </div>
            <button className="btn" disabled={trash.size === 0} onClick={() => setConfirm([[...trash]])}>
              Move {files(trash.size)} to Trash…
            </button>
          </section>
        )
      })}
      {confirm && (
        <Sheet
          title={`Move ${files(confirm.flat().length)} to the Trash?`}
          onClose={() => !busy && setConfirm(null)}
          footer={
            <>
              <button className="btn" onClick={() => setConfirm(null)} disabled={busy}>
                Cancel
              </button>
              <button className="btn primary" onClick={() => void run()} disabled={busy}>
                Move to Trash
              </button>
            </>
          }
        >
          <section>
            <p className="muted">One copy of each quote stays in your library. You can restore the others from the Trash.</p>
          </section>
        </Sheet>
      )}
    </div>
  )
}
