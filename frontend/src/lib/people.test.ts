import { describe, expect, it } from 'vitest'
import { namedLike, personQuery } from './people'

describe('people', () => {
  it('searches a name as one person, quotes and all', () => {
    expect(personQuery('Sam Lee')).toBe('person:"Sam Lee"')
    expect(personQuery('Ana "Nan" Silva')).toBe('person:"Ana Nan Silva"')
  })

  it('finds someone else already called a name, in any case and spacing', () => {
    const people = [
      { id: 1, name: 'Maya' },
      { id: 2, name: null },
      { id: 3, name: 'Sam Lee' },
    ]
    expect(namedLike(people, 2, '  sam  lee ')?.id).toBe(3)
    expect(namedLike(people, 1, 'MAYA')).toBeUndefined()
    expect(namedLike(people, 2, 'Ola')).toBeUndefined()
  })
})
