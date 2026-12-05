/** How well `label` matches `q` (both lower case): 0 prefix, 1 a word starts with it, 2 contains it, 3 letters in order; null otherwise. */
function score(label: string, q: string): number | null {
  if (label.startsWith(q)) return 0
  if (label.split(/[^\p{L}\p{N}]+/u).some((w) => w.startsWith(q))) return 1
  if (label.includes(q)) return 2
  let i = 0
  for (const ch of label) if (ch === q[i]) i++
  return i === q.length ? 3 : null
}

/** Entries matching `query`, best first; ties keep their given order. */
export function rank<T extends { label: string }>(items: T[], query: string): T[] {
  const q = query.trim().toLowerCase()
  if (!q) return items
  return items
    .map((item, i) => ({ item, i, s: score(item.label.toLowerCase(), q) }))
    .filter((x): x is { item: T; i: number; s: number } => x.s !== null)
    .sort((a, b) => a.s - b.s || a.i - b.i)
    .map((x) => x.item)
}

/** `query` without the words of `text` (as the engine joined them, single-spaced), spacing tidied. */
export function withoutWords(query: string, text: string): string {
  const pattern = text
    .split(/\s+/)
    .map((w) => w.replace(/[.*+?^${}()|[\]\\]/g, '\\$&'))
    .join('\\s+')
  return query.replace(new RegExp(`(^|\\s)${pattern}(?=\\s|$)`), ' ').replace(/\s+/g, ' ').trim()
}
