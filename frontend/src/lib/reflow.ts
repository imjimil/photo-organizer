export interface Para {
  /** Paragraph text; remaining `\n` are deliberate breaks (verse, dialogue). */
  text: string
  /** An attribution line ("— Author"), shown apart from the quote. */
  by: boolean
}

const ENDS = /[.!?…:;"”’)\]]$/
const BY = /^[—–~-]\s*(?=\S)/
/** A line at least this share of the paragraph's longest line was probably wrapped by the layout, not the author. */
const FULL = 0.5
/** Paragraphs whose longest line is shorter than this are verse; their breaks are all kept. */
const VERSE = 28

/**
 * Turns OCR lines back into the paragraphs the author wrote: a line is joined to the next only when it ran to
 * the edge without ending a sentence and the next one continues in lower case. Verse keeps its breaks.
 */
export function reflow(text: string): Para[] {
  const out: Para[] = []
  for (const block of text.split(/\n\s*\n/)) {
    const lines = block
      .split('\n')
      .map((l) => l.trim())
      .filter(Boolean)
    if (!lines.length) continue
    const longest = Math.max(...lines.map((l) => l.length))
    let cur: string | null = null
    const flush = () => {
      if (cur !== null) out.push({ text: cur, by: false })
      cur = null
    }
    for (let i = 0; i < lines.length; i++) {
      const line = lines[i]
      if (BY.test(line)) {
        flush()
        out.push({ text: line.replace(BY, ''), by: true })
        continue
      }
      if (cur === null) {
        cur = line
        continue
      }
      const prev = lines[i - 1]
      const wrapped = longest >= VERSE && prev.length >= longest * FULL && !ENDS.test(prev) && /^[\p{Ll}\d(“"‘']/u.test(line)
      if (wrapped && prev.endsWith('-') && /^\p{Ll}/u.test(line)) cur = cur.slice(0, -1) + line
      else cur += (wrapped ? ' ' : '\n') + line
    }
    flush()
  }
  return out
}
