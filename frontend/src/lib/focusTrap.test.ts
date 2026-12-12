import { describe, expect, it } from 'vitest'
import { trapStep } from './focusTrap'

describe('trapStep', () => {
  it('wraps Tab from the last to the first, and Shift+Tab from the first to the last', () => {
    expect(trapStep(3, 2, false)).toBe(0)
    expect(trapStep(3, 0, true)).toBe(2)
  })
  it('lets the browser move within the dialog', () => {
    expect(trapStep(3, 1, false)).toBeNull()
    expect(trapStep(3, 1, true)).toBeNull()
  })
  it('brings focus back in when it is outside, or holds it when nothing can take it', () => {
    expect(trapStep(3, -1, false)).toBe(0)
    expect(trapStep(3, -1, true)).toBe(2)
    expect(trapStep(0, -1, false)).toBe(-1)
  })
})
