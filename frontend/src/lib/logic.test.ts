import { describe, expect, it } from 'vitest'
import { byDateDesc, dayKey, dateOf } from './dates'
import { layoutSections } from './layout'
import { rangeSelect, selectionAfterRefresh, toggle } from './selection'
import { clampZoom } from './zoom'

const card = (id: number, name: string, mtime = 1_700_000_000) => ({ id, name, width: 400, height: 500, mtime })

describe('dates', () => {
  it('prefers a date in the file name over the file time', () => {
    expect(dayKey(dateOf(card(1, '2026-08-26_7677981004396629255_01.jpg')))).toBe('2026-08-26')
    expect(dayKey(dateOf(card(1, 'Screenshot 2025-01-03 at 10.11.12.png')))).toBe('2025-01-03')
    expect(dayKey(dateOf(card(1, 'IMG_20240229_101010.jpg')))).toBe('2024-02-29')
    expect(dateOf(card(1, 'quote.png', 1_700_000_000)).getTime()).toBe(1_700_000_000_000)
  })
})

describe('ordering', () => {
  it('sorts by displayed date so each day is one section', () => {
    const out = byDateDesc([card(1, '2026-08-20_a.jpg'), card(2, '2026-08-26_b.jpg'), card(3, '2026-08-20_c.jpg')])
    expect(out.map((c) => c.id)).toEqual([2, 1, 3])
  })
})

describe('layout', () => {
  const cards = [card(1, '2026-08-26_a.jpg'), card(2, '2026-08-26_b.jpg'), card(3, '2026-08-20_c.jpg')]
  it('groups by day with a header per day', () => {
    const l = layoutSections(cards, 1000, 176, 'day')
    expect(l.items.filter((i) => i.kind === 'header').map((i) => i.kind === 'header' && i.ids)).toEqual([[1, 2], [3]])
    const tiles = l.items.filter((i) => i.kind === 'tile')
    expect(tiles).toHaveLength(3)
    expect(new Set(tiles.map((t) => t.top)).size).toBe(1) // two quiet days share a row
  })
  it('has no headers when ungrouped', () => {
    expect(layoutSections(cards, 1000, 176, 'none').items.every((i) => i.kind === 'tile')).toBe(true)
  })
})

describe('selection', () => {
  const ids = [1, 2, 3, 4, 5]
  it('toggles and selects ranges', () => {
    expect([...toggle(new Set([1]), 2)]).toEqual([1, 2])
    expect([...toggle(new Set([1, 2]), 2)]).toEqual([1])
    expect([...rangeSelect(new Set([1]), ids, 2, 4)].sort()).toEqual([1, 2, 3, 4])
  })
  it('keeps only ids still shown after a refresh', () => {
    expect([...selectionAfterRefresh(new Set([1, 9]), [1, 2])]).toEqual([1])
  })
  it('clamps zoom', () => {
    expect(clampZoom(-1)).toBe(0)
    expect(clampZoom(9)).toBe(4)
  })
})
