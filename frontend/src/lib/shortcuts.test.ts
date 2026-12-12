import { describe, expect, it } from 'vitest'
import { KEY_COMMANDS, keyLabel, SHORTCUTS } from './shortcuts'

describe('shortcuts', () => {
  it('gives every shortcut its own keys within its context, and a label', () => {
    const keys = SHORTCUTS.map((s) => `${s.context}:${s.keys}`)
    expect(new Set(keys).size).toBe(keys.length)
    for (const s of SHORTCUTS) expect(s.label.length).toBeGreaterThan(0)
  })

  it('lists the menu commands the app handles', () => {
    const ids = SHORTCUTS.flatMap((s) => (s.menu ? [s.menu] : []))
    expect(ids).toEqual(expect.arrayContaining(['find', 'settings', 'add-folder', 'zoom-in', 'zoom-out', 'shortcuts']))
  })

  it('reaches every library shortcut from the keyboard, as Windows has no menu bar to do it', () => {
    // Handled on their own in App: Mod+K (palette), Mod+B (sidebar, ⌃⌘S on macOS) and Mod+Z (undo, which leaves
    // a text field its own undo).
    const own = ['palette', 'sidebar', 'undo']
    for (const s of SHORTCUTS.filter((x) => x.context === 'Library' && x.menu && x.keys.startsWith('Mod+') && !own.includes(x.menu))) {
      const key = s.keys.replace('Mod+', '')
      const pressed = key.startsWith('Shift+') ? key.slice(6).toUpperCase() : key.toLowerCase()
      expect([s.keys, KEY_COMMANDS[pressed]]).toEqual([s.keys, s.menu])
    }
  })

  it('shows platform keys', () => {
    expect(keyLabel('Mod+F', true)).toBe('⌘F')
    expect(keyLabel('Mod+=', true)).toBe('⌘+')
    expect(keyLabel('Mod+=', false)).toBe('Ctrl++')
    expect(keyLabel('Mod+,', false)).toBe('Ctrl+,')
  })
})
