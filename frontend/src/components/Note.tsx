import { useEffect, useLayoutEffect, useRef, useState } from 'react'
import { api } from '../api'
import { createNoteSaver } from '../lib/note'

/** How long "Saved" stays after a save lands. */
const SAVED_MS = 900

/**
 * A photo's note in the info panel: a quiet field that grows with what's typed and saves itself (after a
 * pause, and when it loses focus or the viewer moves on). Key it by photo so each photo gets its own.
 */
export function Note({ id, initial, onError, onEdited }: { id: number; initial: string; onError: (message: string) => void; onEdited?: (id: number, before: string, after: string) => void }) {
  const [text, setText] = useState(initial)
  // The text when the field took focus: one editing session is one Undo.
  const before = useRef<string | null>(null)
  const [saved, setSaved] = useState(0)
  const ref = useRef<HTMLTextAreaElement>(null)
  const errorRef = useRef(onError)
  useEffect(() => {
    errorRef.current = onError
  })
  const saver = useRef<ReturnType<typeof createNoteSaver> | null>(null)
  useEffect(() => {
    const s = createNoteSaver(
      initial,
      (t) =>
        api.setNote(id, t).catch((e) => {
          errorRef.current(String(e))
          throw e
        }),
      () => setSaved((n) => n + 1),
    )
    saver.current = s
    // Leaving the photo saves what's typed.
    return () => void s.flush()
  }, [id, initial])
  useEffect(() => {
    if (!saved) return
    const t = setTimeout(() => setSaved(0), SAVED_MS)
    return () => clearTimeout(t)
  }, [saved])
  // Grow with the text; the stylesheet caps it at eight lines, then it scrolls.
  useLayoutEffect(() => {
    const el = ref.current
    if (!el) return
    el.style.height = 'auto'
    el.style.height = `${el.scrollHeight}px`
  }, [text])

  return (
    <div className="note">
      <textarea
        ref={ref}
        rows={1}
        value={text}
        placeholder="Add a note"
        aria-label="Note"
        spellCheck
        onChange={(e) => {
          setText(e.target.value)
          saver.current?.change(e.target.value)
        }}
        onFocus={() => (before.current = text)}
        onBlur={() => {
          const from = before.current
          before.current = null
          void saver.current?.flush().then(() => {
            if (from !== null && from.trim() !== text.trim()) onEdited?.(id, from, text)
          })
        }}
        onKeyDown={(e) => {
          // Escape, or ⌘↩ / Ctrl+↩, ends the note (it is saved) instead of closing the viewer.
          if (e.key === 'Escape' || (e.key === 'Enter' && (e.metaKey || e.ctrlKey))) {
            e.preventDefault()
            e.stopPropagation()
            e.currentTarget.blur()
          }
        }}
      />
      <span className={saved ? 'note-saved on' : 'note-saved'} aria-live="polite">
        {saved ? 'Saved' : ''}
      </span>
    </div>
  )
}
