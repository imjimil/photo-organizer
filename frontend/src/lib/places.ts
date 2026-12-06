import type { City } from '../api'

/** The search for one city's photos; the country code keeps Paris, France apart from Paris, Texas. */
export function placeQuery(c: Pick<City, 'city' | 'cc'>): string {
  return `place:"${c.city}, ${c.cc}"`
}

/** Cities grouped under their country, countries with the most photos first (cities keep their order). */
export function byCountry(cities: City[]): { country: string; count: number; cities: City[] }[] {
  const groups = new Map<string, { country: string; count: number; cities: City[] }>()
  for (const c of cities) {
    const g = groups.get(c.cc) ?? { country: c.country, count: 0, cities: [] }
    g.count += c.count
    g.cities.push(c)
    groups.set(c.cc, g)
  }
  return [...groups.values()].sort((a, b) => b.count - a.count || a.country.localeCompare(b.country))
}
