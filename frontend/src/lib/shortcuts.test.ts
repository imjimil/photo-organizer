import { describe, expect, it } from 'vitest'
import { keyLabel, SHORTCUTS } from './shortcuts'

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

  it('shows platform keys', () => {
    expect(keyLabel('Mod+F', true)).toBe('⌘F')
    expect(keyLabel('Mod+=', true)).toBe('⌘+')
    expect(keyLabel('Mod+=', false)).toBe('Ctrl++')
    expect(keyLabel('Mod+,', false)).toBe('Ctrl+,')
  })
})
