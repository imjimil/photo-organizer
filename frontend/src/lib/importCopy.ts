import type { ImportBatch, Survey } from '../api'
import type { IconName } from '../components/Icon'

/** Each kind of import's icon: the sidebar and the info panel. */
export const IMPORT_ICON: Record<ImportBatch['kind'], IconName> = { phone: 'phone', photos: 'photos', card: 'camera', folder: 'folder' }

const size = (b: number) => {
  const gb = b / 1e9
  if (gb >= 10) return `${Math.round(gb)} GB`
  if (gb >= 1) return `${gb.toFixed(1).replace(/\.0$/, '')} GB`
  return `${Math.max(1, Math.round(b / 1e6))} MB`
}

/** The Import sheet's summary: how many, how big, and what an earlier import already brought in. */
export function surveyLine(s: Survey): string {
  const what = s.count === 1 ? '1 photo or video' : `${s.count.toLocaleString('en-US')} photos and videos`
  const head = s.bytes ? `${what} · about ${size(s.bytes)}` : what
  if (!s.already) return head
  if (s.already >= s.count) return `${head}\nAll of them are already in your library.`
  return `${head}\n${s.already.toLocaleString('en-US')} ${s.already === 1 ? 'is' : 'are'} already in your library and will be skipped.`
}

/** Why the import can't fit on the disk, when it can be told: the new part of it against the free space. */
export function roomProblem(s: Survey): string | null {
  if (s.bytes == null || s.free == null || !s.count) return null
  const needed = s.bytes * (1 - (s.already ?? 0) / s.count)
  return needed > s.free ? `This needs about ${size(needed)}, and the disk has ${size(s.free)} free.` : null
}

/** When an import happened, for the sidebar and the info panel: Today, Yesterday, Nov 3, Dec 12, 2025. */
export function importWhen(at: number, now = new Date()): string {
  const d = new Date(at * 1000)
  const day = (x: Date) => new Date(x.getFullYear(), x.getMonth(), x.getDate()).getTime()
  const days = Math.round((day(now) - day(d)) / 86_400_000)
  if (days === 0) return 'Today'
  if (days === 1) return 'Yesterday'
  return d.toLocaleDateString('en-US', d.getFullYear() === now.getFullYear() ? { month: 'short', day: 'numeric' } : { month: 'short', day: 'numeric', year: 'numeric' })
}

/** "Imported today", "Imported on Nov 3". */
export function importedOn(at: number, now = new Date()): string {
  const when = importWhen(at, now)
  return `Imported ${when === 'Today' || when === 'Yesterday' ? when.toLowerCase() : `on ${when}`}`
}
