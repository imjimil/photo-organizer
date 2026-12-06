import { describe, expect, it } from 'vitest'
import { splitTags, tagQuery } from './tags'

describe('splitTags', () => {
  it('splits on commas, drops #, blanks and repeats in any case', () => {
    expect(splitTags(' #beach, Family,,beach , #')).toEqual(['beach', 'Family'])
    expect(splitTags('')).toEqual([])
  })
})

describe('tagQuery', () => {
  it('quotes tags with spaces', () => {
    expect(tagQuery('beach')).toBe('#beach')
    expect(tagQuery('Road trip')).toBe('#"Road trip"')
  })
})
