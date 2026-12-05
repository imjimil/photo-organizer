import { describe, expect, it } from 'vitest'
import { dateOf } from './dates'
import { cameraLine, durationLabel, exposureLine, placeLine } from './facts'

describe('capture time', () => {
  it('uses when the photo was taken over the file name and file time', () => {
    expect(dateOf({ name: 'IMG_20240229_101010.jpg', mtime: 1, taken: 1_296_705_906 }).getTime()).toBe(1_296_705_906_000)
    expect(dateOf({ name: 'quote.png', mtime: 1_700_000_000, taken: null }).getTime()).toBe(1_700_000_000_000)
  })
})

describe('photo facts', () => {
  const f = { make: 'FUJIFILM', model: 'X100V', lens: '23mm F2', fNumber: 1.8, exposure: '1/250', iso: 160, focalMm: 23, lat: -33.8599, lon: 151.2085, orientation: 6 }

  it('names the camera once, even when the model repeats the make', () => {
    expect(cameraLine(f)).toBe('FUJIFILM X100V')
    expect(cameraLine({ ...f, make: 'Apple', model: 'iPhone 15 Pro' })).toBe('Apple iPhone 15 Pro')
    expect(cameraLine({ ...f, make: 'Canon', model: 'Canon EOS R5' })).toBe('Canon EOS R5')
    expect(cameraLine({ ...f, make: null, model: null })).toBeNull()
  })

  it('writes exposure the way photographers read it', () => {
    expect(exposureLine(f)).toBe('ƒ/1.8 · 1/250 s · ISO 160 · 23 mm')
    expect(exposureLine({ ...f, fNumber: null, iso: null })).toBe('1/250 s · 23 mm')
    expect(exposureLine({ ...f, fNumber: null, exposure: null, iso: null, focalMm: null })).toBeNull()
  })

  it('writes coordinates with hemispheres', () => {
    expect(placeLine(f)).toBe('33.8599° S, 151.2085° E')
    expect(placeLine({ ...f, lat: null, lon: null })).toBeNull()
  })
})

describe('video length', () => {
  it('reads like a player clock', () => {
    expect(durationLabel(1000)).toBe('0:01')
    expect(durationLabel(75_400)).toBe('1:15')
    expect(durationLabel(3_725_000)).toBe('1:02:05')
    expect(durationLabel(400)).toBe('0:01')
    expect(durationLabel(null)).toBe('')
  })
})
