import { describe, expect, it } from 'vitest'
import { filtersIn, withFilter } from './filters'

describe('filters at the end of a search', () => {
  it('are told apart from the words', () => {
    expect(filtersIn('dog on the beach person:"Maya" from 2024 videos')).toEqual({ words: 'dog on the beach', filters: { person: 'person:"Maya"', date: 'from 2024', kind: 'videos' } })
    expect(filtersIn('snow January 2021 has:text in:"Old laptop" place:"Paris, FR"')).toEqual({ words: 'snow', filters: { place: 'place:"Paris, FR"', folder: 'in:"Old laptop"', kind: 'has:text', date: 'January 2021' } })
    expect(filtersIn('raw emotion')).toEqual({ words: 'raw emotion', filters: {} })
    expect(filtersIn('')).toEqual({ words: '', filters: {} })
  })
  it('one replaces another of its kind and leaves the rest', () => {
    expect(withFilter('sunset from 2024', 'date', 'from 2023')).toBe('sunset from 2023')
    expect(withFilter('sunset person:"Maya" videos', 'kind', 'screenshots')).toBe('sunset person:"Maya" screenshots')
    expect(withFilter('sunset', 'person', 'person:"Sam Lee"')).toBe('sunset person:"Sam Lee"')
    expect(withFilter('sunset person:"Maya" from 2024', 'person', null)).toBe('sunset from 2024')
    expect(withFilter('videos', 'kind', null)).toBe('')
  })
})
