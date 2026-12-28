import { describe, expect, it } from 'vitest'
import { readPins, savePins, togglePin } from './pins'

const box = () => {
  const m = new Map<string, string>()
  return { getItem: (k: string) => m.get(k) ?? null, setItem: (k: string, v: string) => void m.set(k, v) }
}

describe('pins', () => {
  it('come back after a restart in the order they were pinned', () => {
    const s = box()
    let pins = readPins(s)
    expect(pins).toEqual([])
    for (const p of ['people', 'tag:beach', 'media:video'] as const) pins = togglePin(pins, p)
    savePins(s, pins)
    expect(readPins(s)).toEqual(['people', 'tag:beach', 'media:video'])
    expect(togglePin(pins, 'tag:beach')).toEqual(['people', 'media:video'])
  })
  it('survive a damaged store', () => {
    const s = box()
    for (const bad of ['{', '{"a":1}', 'null', '["people",3,null,"nonsense"]']) {
      s.setItem('opal.pins', bad)
      expect(readPins(s)).toEqual(bad.startsWith('[') ? ['people'] : [])
    }
  })
})
