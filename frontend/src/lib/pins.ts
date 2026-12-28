/** A collection kept in the sidebar. */
export type Pin = 'people' | 'places' | 'memories' | 'themes' | 'duplicates' | 'hidden' | `media:${string}` | `tag:${string}` | `import:${number}`

const KEY = 'opal.pins'
const isPin = (p: unknown): p is Pin => typeof p === 'string' && /^(people|places|memories|themes|duplicates|hidden|(media|tag):.+|import:\d+)$/.test(p)

export function readPins(from: Pick<Storage, 'getItem'>): Pin[] {
  try {
    const v: unknown = JSON.parse(from.getItem(KEY) ?? '[]')
    return Array.isArray(v) ? v.filter(isPin) : []
  } catch {
    return []
  }
}

export function savePins(to: Pick<Storage, 'setItem'>, pins: Pin[]) {
  try {
    to.setItem(KEY, JSON.stringify(pins))
  } catch {
    /* per-device preference only */
  }
}

export const togglePin = (pins: Pin[], pin: Pin): Pin[] => (pins.includes(pin) ? pins.filter((p) => p !== pin) : [...pins, pin])
