import { api } from '../api'
import type { IconName } from '../components/Icon'
import { inTauri, isMac } from './platform'

/** The Mac's own glyph for each icon (SF Symbols, drawn by macOS: see `src-tauri/src/symbols.rs`). */
const SF: Record<IconName, string> = {
  photos: 'photo.on.rectangle',
  heart: 'heart',
  tag: 'tag',
  live: 'livephoto',
  sparkle: 'sparkles',
  star: 'star',
  flag: 'flag',
  reject: 'nosign',
  clock: 'clock',
  album: 'rectangle.stack',
  folder: 'folder',
  plus: 'plus',
  close: 'xmark',
  search: 'magnifyingglass',
  info: 'info.circle',
  more: 'ellipsis',
  check: 'checkmark',
  left: 'chevron.left',
  right: 'chevron.right',
  copy: 'doc.on.doc',
  quote: 'text.alignleft',
  trash: 'trash',
  gear: 'gearshape',
  cpu: 'cpu',
  layers: 'square.3.layers.3d',
  appearance: 'circle.lefthalf.filled',
  help: 'questionmark.circle',
  calendar: 'calendar',
  hidden: 'eye.slash',
  themes: 'rectangle.3.group',
  collections: 'square.grid.2x2',
  text: 'textformat',
  download: 'arrow.down.circle',
  export: 'arrow.up.forward.square',
  share: 'square.and.arrow.up',
  keyboard: 'keyboard',
  sidebar: 'sidebar.left',
  menu: 'line.3.horizontal',
  camera: 'camera',
  phone: 'iphone',
  play: 'play',
  pause: 'pause',
  print: 'printer',
  compare: 'rectangle.split.2x1',
  shuffle: 'shuffle',
  paw: 'pawprint',
  cloud: 'icloud',
  person: 'person',
  pin: 'mappin.and.ellipse',
  sort: 'arrow.up.arrow.down',
  zoomIn: 'plus.magnifyingglass',
  pencil: 'pencil',
  reveal: 'arrow.up.forward.square',
  image: 'photo',
  minus: 'minus',
  warning: 'exclamationmark.triangle',
  crop: 'crop',
  sliders: 'slider.horizontal.3',
  turnLeft: 'rotate.left',
  turnRight: 'rotate.right',
  refresh: 'arrow.clockwise',
}
/** Icons ever drawn filled; their `.fill` symbols are fetched too. */
const FILLED: IconName[] = ['heart', 'star', 'flag', 'play']

let symbols: Record<string, string> = {}
const KEY = 'opal.symbols'

/**
 * Loads the Mac's symbols before the first render. They are cached between launches, so only the first launch (or
 * a new icon list) waits the ~0.1 s macOS takes to draw them; the cache is refreshed in the background for the next.
 */
export async function loadSymbols() {
  if (!isMac || !inTauri) return
  const names = [...Object.values(SF), ...FILLED.map((n) => `${SF[n]}.fill`)]
  const id = names.join()
  const fetch = () =>
    api.symbols(names).then((map) => {
      try {
        localStorage.setItem(KEY, JSON.stringify({ id, map }))
      } catch {
        // storage full: drawn again next launch
      }
      return map
    })
  try {
    const cached = JSON.parse(localStorage.getItem(KEY) ?? 'null')
    if (cached?.id === id) {
      symbols = cached.map
      void fetch().catch(() => {})
      return
    }
  } catch {
    // unreadable cache: draw them again
  }
  symbols = await fetch().catch(() => ({}))
}

/** The loaded symbol for an icon, as a data URL; the filled form when asked for and macOS has one. */
export function symbol(name: IconName, filled?: boolean): string | undefined {
  return (filled && symbols[`${SF[name]}.fill`]) || symbols[SF[name]]
}
