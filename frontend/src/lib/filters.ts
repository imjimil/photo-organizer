/** The filters over search results. Each is words the search itself understands, kept at the end of the query. */
export type FilterKind = 'date' | 'person' | 'place' | 'kind' | 'folder'

const MONTHS = 'january|february|march|april|may|june|july|august|september|october|november|december'
const AT_END: [FilterKind, RegExp][] = [
  ['person', /(?:^|\s)person:"[^"]*"$/i],
  ['place', /(?:^|\s)place:"[^"]*"$/i],
  ['folder', /(?:^|\s)in:(?:"[^"]*"|\S+)$/i],
  ['kind', /(?:^|\s)(?:videos|screenshots|raw|pets|has:text|type:visual)$/i],
  ['date', new RegExp(`(?:^|\\s)(?:from|(?:${MONTHS})) (?:19|20)\\d\\d$`, 'i')],
]

/** What a search says, and the filters after it. */
export function filtersIn(query: string): { words: string; filters: Partial<Record<FilterKind, string>> } {
  let words = query.trim()
  const filters: Partial<Record<FilterKind, string>> = {}
  for (;;) {
    const at = AT_END.find(([kind, re]) => !filters[kind] && re.test(words))
    if (!at) return { words, filters }
    const [kind, re] = at
    filters[kind] = re.exec(words)![0].trim()
    words = words.replace(re, '').trim()
  }
}

const ORDER: FilterKind[] = ['person', 'place', 'date', 'kind', 'folder']

/** `query` with this filter instead of the one of its kind; null takes it off. */
export function withFilter(query: string, kind: FilterKind, filter: string | null): string {
  const { words, filters } = filtersIn(query)
  const next = { ...filters, [kind]: filter }
  return [words, ...ORDER.map((k) => next[k])].filter(Boolean).join(' ')
}
