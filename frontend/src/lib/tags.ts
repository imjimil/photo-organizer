/** Tags typed into a field: commas separate them, a leading # is dropped, blanks and repeats (any case) go. */
export function splitTags(input: string): string[] {
  const seen = new Set<string>()
  return input
    .split(',')
    .map((t) => t.trim().replace(/^#+/, '').trim())
    .filter((t) => t && !seen.has(t.toLowerCase()) && seen.add(t.toLowerCase()))
}

/** The search for one tag: `#beach`, or `#"Road trip"` when it has spaces. */
export function tagQuery(tag: string): string {
  return /\s/.test(tag) ? `#"${tag}"` : `#${tag}`
}
