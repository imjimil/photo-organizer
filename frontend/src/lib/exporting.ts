import type { ExportOptions } from '../api'

export const DEFAULT_EXPORT: ExportOptions = { format: 'jpeg', quality: 90, longEdge: null, edits: true, location: true, metadata: true, naming: 'original', title: '', liveVideo: true, raw: false }

export const QUALITIES = [
  [75, 'Medium'],
  [90, 'High'],
  [100, 'Maximum'],
] as const

export const SIZES = [
  [null, 'Full Size'],
  [3840, 'Large'],
  [2048, 'Medium'],
  [1024, 'Small'],
] as const

/** Options saved by an earlier export, each kept only if it is still one the sheet offers. */
export function readExportOptions(saved: string | null): ExportOptions {
  let v: Record<string, unknown> = {}
  try {
    v = JSON.parse(saved ?? '{}') ?? {}
  } catch {
    // a damaged value: start over
  }
  const pick = <K extends keyof ExportOptions>(k: K, ok: (x: unknown) => boolean): ExportOptions[K] => (ok(v[k]) ? (v[k] as ExportOptions[K]) : DEFAULT_EXPORT[k])
  const bool = (x: unknown) => typeof x === 'boolean'
  return {
    format: pick('format', (x) => x === 'original' || x === 'jpeg' || x === 'png'),
    quality: pick('quality', (x) => QUALITIES.some(([q]) => q === x)),
    longEdge: pick('longEdge', (x) => SIZES.some(([s]) => s === x)),
    edits: pick('edits', bool),
    location: pick('location', bool),
    metadata: pick('metadata', bool),
    naming: pick('naming', (x) => x === 'original' || x === 'date' || x === 'title'),
    title: pick('title', (x) => typeof x === 'string'),
    liveVideo: pick('liveVideo', bool),
    raw: pick('raw', bool),
  }
}

/** An estimate in the words a person would use. */
export function aboutSize(bytes: number): string {
  if (bytes < 1_000_000) return 'Less than 1 MB'
  if (bytes < 1_000_000_000) return `About ${Math.round(bytes / 1_000_000)} MB`
  return `About ${(bytes / 1_000_000_000).toFixed(1)} GB`
}

/** The export button: "Export 24 Photos". */
export function exportLabel(items: number, videos: number): string {
  const what = videos === 0 ? ['Photo', 'Photos'] : videos === items ? ['Video', 'Videos'] : ['Item', 'Items']
  return items === 1 ? `Export ${what[0]}` : `Export ${items.toLocaleString()} ${what[1]}`
}

/** The share button's tooltip: it says how to share the files themselves. */
export const shareTip = (mac: boolean) => `Share (hold ${mac ? '⌥' : 'Shift'} to share the original files)`
