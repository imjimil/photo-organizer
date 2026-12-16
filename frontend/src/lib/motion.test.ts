import { expect, test } from 'vitest'
import { toMs } from './motion'

test('reads durations in ms and in seconds, as WebKit serializes them', () => {
  expect(toMs('440ms')).toBe(440)
  expect(toMs(' 440ms')).toBe(440)
  expect(toMs('.44s')).toBe(440)
  expect(toMs('0.58s')).toBe(580)
  expect(toMs('160')).toBe(160)
  expect(toMs('')).toBeNull()
  expect(toMs('ease-out')).toBeNull()
})
