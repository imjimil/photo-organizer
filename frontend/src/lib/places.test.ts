import { describe, expect, it } from 'vitest'
import type { City } from '../api'
import { byCountry, placeQuery } from './places'

const city = (name: string, cc: string, country: string, count: number): City => ({ city: name, cc, country, count, lat: 0, lon: 0, cover: null })

describe('places', () => {
  it('names a city with its country code', () => {
    expect(placeQuery({ city: 'Paris', cc: 'US' })).toBe('place:"Paris, US"')
  })
  it('groups cities by country, biggest country first', () => {
    const groups = byCountry([city('Tokyo', 'JP', 'Japan', 5), city('Paris', 'FR', 'France', 4), city('Nice', 'FR', 'France', 3)])
    expect(groups.map((g) => [g.country, g.count, g.cities.map((c) => c.city)])).toEqual([
      ['France', 7, ['Paris', 'Nice']],
      ['Japan', 5, ['Tokyo']],
    ])
  })
})
