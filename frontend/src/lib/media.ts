import type { MediaType } from '../api'
import type { IconName } from '../components/Icon'

/** Each media type's sidebar row: its name, icon and the search that shows it. */
export const MEDIA: Record<MediaType, { label: string; icon: IconName; query: string }> = {
  video: { label: 'Videos', icon: 'play', query: 'videos' },
  screenshot: { label: 'Screenshots', icon: 'image', query: 'screenshots' },
  raw: { label: 'RAW', icon: 'camera', query: 'raw' },
  pet: { label: 'Pets', icon: 'paw', query: 'pets' },
}
