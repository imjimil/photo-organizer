import { isMac } from '../lib/platform'
import { symbol } from '../lib/symbols'
import { fluent } from './iconsWin'

/** Opal's own drawings: used where the system's icons are not at hand (browser previews, an older macOS). */
const paths = {
  photos: 'M2.5 3.5h4.5v4.5h-4.5zM9 3.5h4.5v4.5h-4.5zM2.5 10h4.5v2.5h-4.5zM9 10h4.5v2.5h-4.5z',
  heart: 'M8 13.2s-5-3-5-6.7a2.8 2.8 0 0 1 5-1.7 2.8 2.8 0 0 1 5 1.7c0 3.7-5 6.7-5 6.7z',
  tag: 'M2.5 3.5a1 1 0 0 1 1-1h4.6l5.4 5.4-5.6 5.6-5.4-5.4zM5.6 5.6h.01',
  live: 'M8 6a2 2 0 1 1 0 4a2 2 0 1 1 0-4zM8 2.5a5.5 5.5 0 1 1 0 11a5.5 5.5 0 1 1 0-11z',
  sparkle: 'M8 2v3.2M8 10.8V14M2 8h3.2M10.8 8H14M4 4l1.8 1.8M10.2 10.2L12 12M12 4l-1.8 1.8M5.8 10.2L4 12',
  star: 'M8 2.2l1.75 3.6 3.95.55-2.86 2.78.68 3.94L8 11.2l-3.52 1.87.68-3.94L2.3 6.35l3.95-.55z',
  flag: 'M4 14V2.5M4 3h7.5l-1.8 2.75 1.8 2.75H4',
  reject: 'M8 2.5a5.5 5.5 0 1 0 0 11 5.5 5.5 0 0 0 0-11zM4.1 4.1l7.8 7.8',
  clock: 'M8 2.5a5.5 5.5 0 1 0 0 11 5.5 5.5 0 0 0 0-11zM8 5v3.2l2 1.3',
  album: 'M3 5h10v8H3zM4.5 3h7',
  folder: 'M2.5 4.5a1 1 0 0 1 1-1h3l1.5 1.5h4.5a1 1 0 0 1 1 1v6a1 1 0 0 1-1 1h-9a1 1 0 0 1-1-1z',
  plus: 'M8 3.5v9M3.5 8h9',
  close: 'M4.5 4.5l7 7M11.5 4.5l-7 7',
  search: 'M7 3a4 4 0 1 0 0 8 4 4 0 0 0 0-8zM10 10l3.2 3.2',
  info: 'M8 2.5a5.5 5.5 0 1 0 0 11 5.5 5.5 0 0 0 0-11zM8 7.3v3.7M8 5.2v.1',
  more: 'M4 8h.01M8 8h.01M12 8h.01',
  check: 'M4 8.3l2.6 2.5L12 5.4',
  left: 'M10 3.5L5.5 8l4.5 4.5',
  right: 'M6 3.5L10.5 8 6 12.5',
  copy: 'M5.5 5.5h7v7h-7zM3.5 10.5v-7h7',
  quote: 'M4 5h8M4 8h8M4 11h5',
  trash: 'M3.5 4.5h9M6.5 4.5V3h3v1.5M4.5 4.5l.6 8.5h5.8l.6-8.5',
  gear: 'M7.06 3.09L7.11 1.46L8.89 1.46L8.94 3.09L11.26 4.21L12.56 3.23L13.67 4.61L12.42 5.67L13 8.18L14.57 8.59L14.18 10.32L12.58 10.01L10.98 12.02L11.64 13.51L10.04 14.28L9.29 12.83L6.71 12.83L5.96 14.28L4.36 13.51L5.02 12.02L3.42 10.01L1.82 10.32L1.43 8.59L3 8.18L3.58 5.67L2.33 4.61L3.44 3.23L4.74 4.21ZM8 6a2 2 0 1 0 0 4 2 2 0 0 0 0-4z',
  cpu: 'M4.5 4.5h7v7h-7zM6.5 6.5h3v3h-3zM6.5 2.5v2M9.5 2.5v2M6.5 11.5v2M9.5 11.5v2M2.5 6.5h2M2.5 9.5h2M11.5 6.5h2M11.5 9.5h2',
  layers: 'M8 2.5l5.5 3L8 8.5l-5.5-3zM2.5 8l5.5 3 5.5-3M2.5 10.5l5.5 3 5.5-3',
  appearance: 'M8 2.5a5.5 5.5 0 1 0 0 11 5.5 5.5 0 0 0 0-11zM8 2.5v11',
  help: 'M8 2.5a5.5 5.5 0 1 0 0 11 5.5 5.5 0 0 0 0-11zM6.3 6.4a1.75 1.75 0 1 1 2.4 1.6c-.45.2-.7.55-.7 1v.4M8 11.1v.1',
  calendar: 'M3 4h10v9H3zM3 6.8h10M5.5 2.5v3M10.5 2.5v3',
  hidden: 'M2 2l12 12M6.3 4.3A6.6 6.6 0 0 1 8 4c3.5 0 5.5 4 5.5 4a10 10 0 0 1-1.6 2.1M4.2 5.4A9.7 9.7 0 0 0 2.5 8s2 4 5.5 4c.9 0 1.7-.2 2.4-.6M6.6 6.7a2 2 0 0 0 2.8 2.8',
  collections: 'M3 2h3a1 1 0 0 1 1 1v3a1 1 0 0 1-1 1h-3a1 1 0 0 1-1-1v-3a1 1 0 0 1 1-1zM10 2h3a1 1 0 0 1 1 1v3a1 1 0 0 1-1 1h-3a1 1 0 0 1-1-1v-3a1 1 0 0 1 1-1zM3 9h3a1 1 0 0 1 1 1v3a1 1 0 0 1-1 1h-3a1 1 0 0 1-1-1v-3a1 1 0 0 1 1-1zM10 9h3a1 1 0 0 1 1 1v3a1 1 0 0 1-1 1h-3a1 1 0 0 1-1-1v-3a1 1 0 0 1 1-1z',
  themes: 'M3.5 2.5h3a1 1 0 0 1 1 1v9a1 1 0 0 1-1 1h-3a1 1 0 0 1-1-1v-9a1 1 0 0 1 1-1zM9.5 2.5h3a1 1 0 0 1 1 1v3h-5v-3a1 1 0 0 1 1-1zM8.5 9h5v3.5a1 1 0 0 1-1 1h-3a1 1 0 0 1-1-1z',
  text: 'M3.5 4h9M8 4v8.5M6.2 12.5h3.6',
  download: 'M8 2.5v7.5M5 7.2L8 10.2l3-3M3 12.8h10',
  export: 'M9 3h4v4M13 3L7.5 8.5M11 9.5v3a.5.5 0 0 1-.5.5h-7a.5.5 0 0 1-.5-.5v-7a.5.5 0 0 1 .5-.5h3',
  share: 'M8 10V2.5M5.2 5.2L8 2.4l2.8 2.8M5.5 7H4.2a.7.7 0 0 0-.7.7v5.6c0 .4.3.7.7.7h7.6c.4 0 .7-.3.7-.7V7.7a.7.7 0 0 0-.7-.7h-1.3',
  keyboard: 'M2 4.5h12v7H2zM4.5 7h.01M7 7h.01M9.5 7h.01M12 7h.01M5 9.5h6',
  sidebar: 'M3.2 3h9.6A1.7 1.7 0 0 1 14.5 4.7v6.6A1.7 1.7 0 0 1 12.8 13H3.2A1.7 1.7 0 0 1 1.5 11.3V4.7A1.7 1.7 0 0 1 3.2 3zM6.3 3v10M3.4 5.4h1.2M3.4 7.2h1.2',
  menu: 'M2.5 4.5h11M2.5 8h11M2.5 11.5h11',
  camera: 'M2 5.5A1.5 1.5 0 0 1 3.5 4h1.7l1-1.5h3.6l1 1.5h1.7A1.5 1.5 0 0 1 14 5.5v6a1.5 1.5 0 0 1-1.5 1.5h-9A1.5 1.5 0 0 1 2 11.5zM8 6.3a2.3 2.3 0 1 0 0 4.6 2.3 2.3 0 0 0 0-4.6z',
  phone: 'M5.75 1.5h4.5c.7 0 1.25.56 1.25 1.25v10.5c0 .7-.56 1.25-1.25 1.25h-4.5c-.7 0-1.25-.56-1.25-1.25V2.75c0-.7.56-1.25 1.25-1.25zM7 12.5h2',
  play: 'M5 3.2v9.6L12.8 8z',
  pause: 'M5.5 3.5v9M10.5 3.5v9',
  print: 'M4.5 6V2.5h7V6M4.5 11.5h-2v-5.5h11v5.5h-2M4.5 9.5h7v4h-7z',
  compare: 'M2.5 3.5h11v9h-11zM8 3.5v9',
  paw: 'M2.8 6.5a1.2 1.2 0 1 0 2.4 0a1.2 1.2 0 1 0-2.4 0M5.5 4a1.2 1.2 0 1 0 2.4 0a1.2 1.2 0 1 0-2.4 0M8.1 4a1.2 1.2 0 1 0 2.4 0a1.2 1.2 0 1 0-2.4 0M10.8 6.5a1.2 1.2 0 1 0 2.4 0a1.2 1.2 0 1 0-2.4 0M5.5 11.5c0-2 1.2-3.5 2.5-3.5s2.5 1.5 2.5 3.5c0 1.2-1 1.8-2.5 1.8s-2.5-.6-2.5-1.8z',
  cloud: 'M4.5 12h7a2.5 2.5 0 0 0 .2-5A3.8 3.8 0 0 0 4.4 6.6 2.7 2.7 0 0 0 4.5 12z',
  shuffle: 'M2.5 4.5h2.2c1.2 0 2.3.6 3 1.6l1.6 2.3c.7 1 1.8 1.6 3 1.6h1.2M2.5 11.5h2.2c1 0 1.9-.4 2.5-1.2M11.5 3l2 1.5-2 1.5M11.5 8.5l2 1.5-2 1.5M9.3 5.7c.6-.8 1.5-1.2 2.5-1.2h1.2',
  person: 'M8 8a2.75 2.75 0 1 0 0-5.5A2.75 2.75 0 0 0 8 8zM2.75 14c.4-2.9 2.6-4.5 5.25-4.5s4.85 1.6 5.25 4.5',
  pin: 'M8 14s-4.5-4.2-4.5-7.5a4.5 4.5 0 0 1 9 0C12.5 9.8 8 14 8 14zM8 5a1.5 1.5 0 1 0 0 3 1.5 1.5 0 0 0 0-3z',
  sort: 'M2.8 4.5h10.4M4.6 8h6.8M6.4 11.5h3.2',
  zoomIn: 'M7 3a4 4 0 1 0 0 8 4 4 0 0 0 0-8zM10 10l3.2 3.2M7 5.3v3.4M5.3 7h3.4',
  pencil: 'M10.5 3.5l2 2-6.5 6.5H4v-2z',
  reveal: 'M9 3.5h3.5V7M12.5 3.5L7.5 8.5M11 9.5v3H3.5V5h3',
  image: 'M2.5 3.5h11v9h-11zM2.5 10.5l3-3 3 3 2-2 3 3M10.5 6.2v.1',
  minus: 'M4 8h8',
  warning: 'M8 2.5l6 10.5H2zM8 6.5v3M8 11.2v.1',
  crop: 'M4.5 1.5v10h10M1.5 4.5h10v10',
  sliders: 'M2.5 4.5h11M2.5 8h11M2.5 11.5h11M5.5 3v3M10.5 6.5v3M7 10v3',
  turnLeft: 'M3.5 8a4.5 4.5 0 1 0 1.3-3.2M3.5 3v2.5H6',
  turnRight: 'M12.5 8a4.5 4.5 0 1 1-1.3-3.2M12.5 3v2.5H10',
  refresh: 'M12.5 8a4.5 4.5 0 1 1-1.3-3.2M12.5 3v2.5H10',
} as const

export type IconName = keyof typeof paths

/** The platform's own icon: SF Symbols on macOS, Fluent on Windows; Opal's drawings where neither is at hand. */
export function Icon({ name, filled, className }: { name: IconName; filled?: boolean; className?: string }) {
  const cls = (kind: string) => ['icon', kind, filled && 'filled', className].filter(Boolean).join(' ')
  if (isMac) {
    const png = symbol(name, filled)
    if (png) return <span className={cls('sf')} style={{ WebkitMaskImage: `url(${png})`, maskImage: `url(${png})` }} aria-hidden="true" />
  } else {
    const [size, regular, solid] = fluent[name]
    return (
      <svg className={cls('fluent')} viewBox={`0 0 ${size} ${size}`} aria-hidden="true">
        <path d={filled ? solid : regular} />
      </svg>
    )
  }
  return (
    <svg className={cls('')} viewBox="0 0 16 16" aria-hidden="true">
      <path d={paths[name]} />
    </svg>
  )
}
