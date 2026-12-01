const paths = {
  photos: 'M2.5 3.5h4.5v4.5h-4.5zM9 3.5h4.5v4.5h-4.5zM2.5 10h4.5v2.5h-4.5zM9 10h4.5v2.5h-4.5z',
  heart: 'M8 13.2s-5-3-5-6.7a2.8 2.8 0 0 1 5-1.7 2.8 2.8 0 0 1 5 1.7c0 3.7-5 6.7-5 6.7z',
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
  text: 'M3.5 4h9M8 4v8.5M6.2 12.5h3.6',
  download: 'M8 2.5v7.5M5 7.2L8 10.2l3-3M3 12.8h10',
  keyboard: 'M2 4.5h12v7H2zM4.5 7h.01M7 7h.01M9.5 7h.01M12 7h.01M5 9.5h6',
  sidebar: 'M3.2 3h9.6A1.7 1.7 0 0 1 14.5 4.7v6.6A1.7 1.7 0 0 1 12.8 13H3.2A1.7 1.7 0 0 1 1.5 11.3V4.7A1.7 1.7 0 0 1 3.2 3zM6.3 3v10M3.4 5.4h1.2M3.4 7.2h1.2',
  menu: 'M2.5 4.5h11M2.5 8h11M2.5 11.5h11',
  sort: 'M2.8 4.5h10.4M4.6 8h6.8M6.4 11.5h3.2',
  zoomIn: 'M7 3a4 4 0 1 0 0 8 4 4 0 0 0 0-8zM10 10l3.2 3.2M7 5.3v3.4M5.3 7h3.4',
  pencil: 'M10.5 3.5l2 2-6.5 6.5H4v-2z',
  reveal: 'M9 3.5h3.5V7M12.5 3.5L7.5 8.5M11 9.5v3H3.5V5h3',
  image: 'M2.5 3.5h11v9h-11zM2.5 10.5l3-3 3 3 2-2 3 3M10.5 6.2v.1',
  minus: 'M4 8h8',
  refresh: 'M12.5 8a4.5 4.5 0 1 1-1.3-3.2M12.5 3v2.5H10',
} as const

export type IconName = keyof typeof paths

export function Icon({ name, filled, className }: { name: IconName; filled?: boolean; className?: string }) {
  return (
    <svg className={['icon', filled && 'filled', className].filter(Boolean).join(' ')} viewBox="0 0 16 16" aria-hidden="true">
      <path d={paths[name]} />
    </svg>
  )
}
