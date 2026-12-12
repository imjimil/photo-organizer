import { describe, expect, it } from 'vitest'
import { aboutSize, exportLabel, DEFAULT_EXPORT, readExportOptions } from './exporting'

describe('exporting', () => {
  it('says the size the way Finder does, rounded as an estimate', () => {
    expect(aboutSize(0)).toBe('Less than 1 MB')
    expect(aboutSize(400_000)).toBe('Less than 1 MB')
    expect(aboutSize(84_400_000)).toBe('About 84 MB')
    expect(aboutSize(1_260_000_000)).toBe('About 1.3 GB')
  })

  it('names what the button exports', () => {
    expect(exportLabel(1, 0)).toBe('Export Photo')
    expect(exportLabel(24, 0)).toBe('Export 24 Photos')
    expect(exportLabel(1, 1)).toBe('Export Video')
    expect(exportLabel(3, 1)).toBe('Export 3 Items')
  })

  it('keeps remembered options that are still valid and fills in the rest', () => {
    expect(readExportOptions('{"format":"png","quality":7,"bogus":1}')).toEqual({ ...DEFAULT_EXPORT, format: 'png' })
    expect(readExportOptions('not json')).toEqual(DEFAULT_EXPORT)
    expect(readExportOptions(null)).toEqual(DEFAULT_EXPORT)
  })
})
