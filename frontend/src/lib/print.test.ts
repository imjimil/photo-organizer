import { describe, expect, it } from 'vitest'
import { pages } from './print'

const items = (n: number) => [...Array(n).keys()]

describe('pages', () => {
  it('puts 20 on a contact sheet page', () => {
    expect(pages(items(45), 'contact').map((p) => p.length)).toEqual([20, 20, 5])
  })
  it('leaves an odd one alone on the last page', () => {
    expect(pages(items(5), 'two')).toEqual([[0, 1], [2, 3], [4]])
    expect(pages(items(3), 'one')).toEqual([[0], [1], [2]])
  })
  it('prints nothing for nothing', () => {
    expect(pages([], 'contact')).toEqual([])
  })
})
