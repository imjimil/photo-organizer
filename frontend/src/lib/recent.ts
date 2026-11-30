const KEY = 'opal.recent-searches'

export function recentSearches(): string[] {
  try {
    const v = JSON.parse(localStorage.getItem(KEY) ?? '[]')
    return Array.isArray(v) ? v.filter((x) => typeof x === 'string').slice(0, 8) : []
  } catch {
    return []
  }
}

export function remember(q: string) {
  const query = q.trim()
  if (!query) return
  try {
    localStorage.setItem(KEY, JSON.stringify([query, ...recentSearches().filter((x) => x !== query)].slice(0, 8)))
  } catch {
    /* storage unavailable: recents are a convenience */
  }
}

export function forgetAll() {
  try {
    localStorage.removeItem(KEY)
  } catch {
    /* ignore */
  }
}
