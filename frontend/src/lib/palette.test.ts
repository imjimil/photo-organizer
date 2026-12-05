import { describe, expect, it } from 'vitest'
import { rank } from './palette'

const items = ['Library', 'Favorites', 'Recently Added', 'Duplicates', 'Square Grid', 'Justified Grid', 'Details List', 'Group by Months', 'Settings', 'Album: Family trip'].map((label) => ({ label }))
const labels = (q: string) => rank(items, q).map((i) => i.label)

describe('rank', () => {
  it('keeps the given order for an empty query', () => {
    expect(labels('')).toEqual(items.map((i) => i.label))
  })

  it('puts a prefix match first, then word starts, then letters in order', () => {
    expect(labels('fav')[0]).toBe('Favorites')
    expect(labels('grid')).toEqual(['Square Grid', 'Justified Grid'])
    expect(labels('sq')[0]).toBe('Square Grid')
    expect(labels('fam')[0]).toBe('Album: Family trip')
    expect(labels('dlst')).toEqual(['Details List'])
  })

  it('ignores case and returns nothing when the letters are not there', () => {
    expect(labels('SETT')).toEqual(['Settings'])
    expect(labels('zzz')).toEqual([])
  })
})
