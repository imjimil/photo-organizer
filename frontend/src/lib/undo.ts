/** One thing that can be undone: `label` names the action for the menu ("Undo Rating"). */
export interface UndoEntry {
  label: string
  undo(): Promise<void>
  redo(): Promise<void>
}

/** Undo and redo, newest first, at most `limit` deep. Presses run one at a time, in order. */
export function createUndo(limit = 100) {
  let done: UndoEntry[] = []
  let undone: UndoEntry[] = []
  const listeners = new Set<() => void>()
  const changed = () => listeners.forEach((fn) => fn())
  let queue: Promise<unknown> = Promise.resolve()

  /** Moves the newest entry of `from` to `to`, running `step` on it; a failed entry is dropped. */
  const move = (from: () => UndoEntry[], to: () => UndoEntry[], step: (e: UndoEntry) => Promise<void>) => {
    const run = queue.then(async () => {
      const e = from().pop()
      if (!e) return null
      try {
        await step(e)
      } catch (err) {
        changed()
        throw err
      }
      to().push(e)
      changed()
      return e.label
    })
    queue = run.catch(() => {})
    return run
  }

  return {
    push(e: UndoEntry) {
      done.push(e)
      if (done.length > limit) done = done.slice(-limit)
      undone = []
      changed()
    },
    undo: (): Promise<string | null> => move(() => done, () => undone, (e) => e.undo()),
    redo: (): Promise<string | null> => move(() => undone, () => done, (e) => e.redo()),
    clear() {
      done = []
      undone = []
      changed()
    },
    peek: () => ({ undo: done.at(-1)?.label, redo: undone.at(-1)?.label }),
    subscribe(fn: () => void) {
      listeners.add(fn)
      return () => void listeners.delete(fn)
    },
  }
}

export type Undo = ReturnType<typeof createUndo>

/** Photos grouped by the value each had before a change, in first-seen order: one call per group puts every photo
 *  back as it was, even when a mixed selection was changed to one value. */
export function groupIds<T>(pairs: [number, T][]): [T, number[]][] {
  const groups = new Map<string, [T, number[]]>()
  for (const [id, v] of pairs) {
    const key = JSON.stringify(v ?? null)
    const g = groups.get(key)
    if (g) g[1].push(id)
    else groups.set(key, [v, [id]])
  }
  return [...groups.values()]
}
