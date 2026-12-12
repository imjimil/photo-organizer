/** How long typing must pause before a note saves. */
export const NOTE_IDLE_MS = 600

/**
 * Saves a note as it is typed: after a pause, and at once on `flush` (the field loses focus, the viewer moves
 * on). Text equal to what was last saved (trimmed) is never sent again. `save` rejects to say it failed.
 */
export function createNoteSaver(initial: string, save: (text: string) => Promise<void>, onSaved?: () => void, idleMs = NOTE_IDLE_MS) {
  let saved = initial.trim()
  let pending: string | null = null
  let timer: ReturnType<typeof setTimeout> | undefined
  const flush = async () => {
    clearTimeout(timer)
    const text = pending
    pending = null
    if (text === null || text.trim() === saved) return
    const before = saved
    saved = text.trim()
    try {
      await save(text)
    } catch {
      saved = before // not saved: the next change or flush tries again (the caller shows the error)
      if (pending === null) pending = text
      return
    }
    onSaved?.()
  }
  return {
    change(text: string) {
      pending = text
      clearTimeout(timer)
      timer = setTimeout(() => void flush(), idleMs)
    },
    flush,
  }
}
