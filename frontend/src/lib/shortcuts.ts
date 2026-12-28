/** Native menu commands (macOS menu bar) the app reacts to; see `src-tauri/src/menu.rs`. */
export type MenuId =
  | 'find'
  | 'add-folder'
  | 'import'
  | 'rescan'
  | 'settings'
  | 'zoom-in'
  | 'zoom-out'
  | 'info'
  | 'rotate-left'
  | 'rotate-right'
  | 'adjust-date'
  | 'adjust-place'
  | 'hide'
  | 'view-all'
  | 'view-favorites'
  | 'view-recent'
  | 'view-duplicates'
  | 'view-places'
  | 'view-memories'
  | 'view-people'
  | 'view-themes'
  | 'view-collections'
  | 'shortcuts'
  | 'welcome'
  | 'sidebar'
  | 'palette'
  | 'undo'
  | 'export'
  | 'print'
  | 'import-photos'
  | 'google-photos'
  | 'redo'

export interface Shortcut {
  /** Platform-neutral keys; `Mod` is ⌘ on macOS and Ctrl elsewhere. */
  keys: string
  /** Different keys on macOS, where the platform has its own convention. */
  macKeys?: string
  label: string
  context: 'Library' | 'Viewer'
  menu?: MenuId
}

/** Every keyboard shortcut, in the order the Keyboard Shortcuts sheet lists them. */
export const SHORTCUTS: Shortcut[] = [
  { context: 'Library', keys: 'Mod+K', label: 'Command Palette', menu: 'palette' },
  { context: 'Library', keys: 'Mod+Z', label: 'Undo', menu: 'undo' },
  { context: 'Library', keys: 'Ctrl+Y', macKeys: '⇧⌘Z', label: 'Redo', menu: 'redo' },
  { context: 'Library', keys: 'Mod+F', label: 'Search', menu: 'find' },
  { context: 'Library', keys: 'Mod+O', label: 'Add Folder…', menu: 'add-folder' },
  { context: 'Library', keys: 'Mod+Shift+I', label: 'Import…', menu: 'import' },
  { context: 'Library', keys: 'Mod+Shift+E', label: 'Export…', menu: 'export' },
  { context: 'Library', keys: 'Mod+P', label: 'Print…', menu: 'print' },
  { context: 'Library', keys: 'Mod+R', label: 'Rescan Folders', menu: 'rescan' },
  { context: 'Library', keys: 'Mod+1', label: 'Library', menu: 'view-all' },
  { context: 'Library', keys: 'Mod+2', label: 'Favorites', menu: 'view-favorites' },
  { context: 'Library', keys: 'Mod+3', label: 'Recently Added', menu: 'view-recent' },
  { context: 'Library', keys: 'Mod+4', label: 'Duplicates', menu: 'view-duplicates' },
  { context: 'Library', keys: 'Mod+5', label: 'Places', menu: 'view-places' },
  { context: 'Library', keys: 'Mod+6', label: 'Memories', menu: 'view-memories' },
  { context: 'Library', keys: 'Mod+7', label: 'People', menu: 'view-people' },
  { context: 'Library', keys: 'Mod+8', label: 'Themes', menu: 'view-themes' },
  { context: 'Library', keys: 'Mod+9', label: 'Collections', menu: 'view-collections' },
  { context: 'Library', keys: 'Mod+=', label: 'Larger Thumbnails', menu: 'zoom-in' },
  { context: 'Library', keys: 'Mod+-', label: 'Smaller Thumbnails', menu: 'zoom-out' },
  { context: 'Library', keys: 'Mod+A', label: 'Select All (or drag across photos)' },
  { context: 'Library', keys: 'Alt+C', macKeys: '⌥C', label: 'Compare 2 to 4 selected photos' },
  { context: 'Library', keys: 'Space', label: 'Open the focused photo (with 2 or more selected: slideshow)' },
  { context: 'Library', keys: '1 – 5', label: 'Rate the selection (the same number again clears)' },
  { context: 'Library', keys: 'P X U', label: 'Pick, reject, or clear the flag' },
  { context: 'Library', keys: 'Esc', label: 'Clear selection, or go back' },
  { context: 'Library', keys: 'Mod+B', macKeys: '⌃⌘S', label: 'Show or hide the sidebar', menu: 'sidebar' },
  { context: 'Library', keys: 'Mod+,', label: 'Settings', menu: 'settings' },
  { context: 'Library', keys: 'Mod+/', label: 'Keyboard Shortcuts', menu: 'shortcuts' },
  { context: 'Viewer', keys: '← →', label: 'Previous or next photo' },
  { context: 'Viewer', keys: 'Mod+C', label: 'Copy Text' },
  { context: 'Viewer', keys: 'F', label: 'Favorite' },
  { context: 'Viewer', keys: 'E', label: 'Adjust light and color (hold M to compare)' },
  { context: 'Viewer', keys: 'C', label: 'Crop' },
  { context: 'Viewer', keys: 'R', label: 'Show RAW or JPEG' },
  { context: 'Viewer', keys: '1 – 5', label: 'Rate (the same number again clears)' },
  { context: 'Viewer', keys: 'P X U', label: 'Pick, reject, or clear the flag' },
  { context: 'Viewer', keys: 'Mod+I', label: 'Show Details', menu: 'info' },
  { context: 'Library', keys: 'Mod+[', label: 'Rotate Left', menu: 'rotate-left' },
  { context: 'Library', keys: 'Mod+]', label: 'Rotate Right', menu: 'rotate-right' },
  { context: 'Library', keys: 'Mod+L', label: 'Hide, or in Hidden unhide', menu: 'hide' },
  { context: 'Viewer', keys: '+ −', label: 'Zoom in or out (or pinch, or double-click)' },
  { context: 'Viewer', keys: '0', label: 'Fit to window' },
  { context: 'Viewer', keys: 'Esc', label: 'Zoom out, or close' },
]

/** Display form: `Mod+F` → `⌘F` on macOS, `Ctrl+F` elsewhere. */
export function keyLabel(keys: string, mac = typeof navigator !== 'undefined' && navigator.userAgent.includes('Mac')): string {
  return mac ? keys.replace('Mod+', '⌘').replace('=', '+') : keys.replace('Mod+', 'Ctrl+').replace('Ctrl+=', 'Ctrl++')
}

/** ⌘/Ctrl + key → command; the macOS menu shows the same accelerators, and on Windows (no menu bar) this is the only way in. */
export const KEY_COMMANDS: Record<string, MenuId> = {
  f: 'find',
  o: 'add-folder',
  r: 'rescan',
  p: 'print',
  ',': 'settings',
  '=': 'zoom-in',
  '+': 'zoom-in',
  '-': 'zoom-out',
  '1': 'view-all',
  '2': 'view-favorites',
  '3': 'view-recent',
  '4': 'view-duplicates',
  '5': 'view-places',
  '6': 'view-memories',
  '7': 'view-people',
  '8': 'view-themes',
  '9': 'view-collections',
  I: 'import', // Mod+Shift+I: Shift makes the key a capital
  E: 'export',
  '/': 'shortcuts',
  '[': 'rotate-left',
  ']': 'rotate-right',
  l: 'hide',
}
