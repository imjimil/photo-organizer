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
  gear: 'M8 6a2 2 0 1 0 0 4 2 2 0 0 0 0-4zM8 2v1.5M8 12.5V14M2 8h1.5M12.5 8H14M3.8 3.8l1 1M11.2 11.2l1 1M3.8 12.2l1-1M11.2 4.8l1-1',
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
