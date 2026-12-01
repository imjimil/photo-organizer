import { describe, expect, it } from 'vitest'
import { reflow } from './reflow'

describe('reflow', () => {
  it('joins lines the OCR wrapped mid-sentence', () => {
    const t = 'Aphrodite laughs, head tossed back with stars\nin her hair, “We are immortal. We are ageless.\nWe will never die.”'
    expect(reflow(t)).toEqual([{ text: 'Aphrodite laughs, head tossed back with stars in her hair, “We are immortal. We are ageless.\nWe will never die.”', by: false }])
  })

  it('keeps line breaks after sentence ends and before capitals', () => {
    const t = 'How do you kill a God?\nAphrodite laughs, head tossed back.'
    expect(reflow(t)).toEqual([{ text: 'How do you kill a God?\nAphrodite laughs, head tossed back.', by: false }])
  })

  it('keeps verse: short lines are never joined', () => {
    const t = 'Words are bridges.\nand they are traps,\njails, wells'
    expect(reflow(t)[0].text).toBe('Words are bridges.\nand they are traps,\njails, wells')
  })

  it('does not join a short line that only looks unfinished', () => {
    // "that" ran to the edge, so "now" continues it; "now" itself is short, so the next break is the author's.
    const t = 'I have as much freedom as I take, and nothing more than that\nnow\nthe end of it'
    expect(reflow(t)[0].text).toBe('I have as much freedom as I take, and nothing more than that now\nthe end of it')
  })

  it('splits paragraphs on blank lines', () => {
    expect(reflow('First part.\n\nSecond part.').map((p) => p.text)).toEqual(['First part.', 'Second part.'])
  })

  it('marks attribution lines', () => {
    expect(reflow('Words are bridges.\n— Octavio Paz')).toEqual([
      { text: 'Words are bridges.', by: false },
      { text: 'Octavio Paz', by: true },
    ])
    expect(reflow('- Mark Twain, The Diaries of Adam and Eve')[0]).toEqual({ text: 'Mark Twain, The Diaries of Adam and Eve', by: true })
  })

  it('rejoins words hyphenated across a wrap', () => {
    expect(reflow('there was always a sense of being misunder-\nstood by everyone around her')[0].text).toBe('there was always a sense of being misunderstood by everyone around her')
  })

  it('returns nothing for empty text', () => {
    expect(reflow('  \n \n')).toEqual([])
  })
})
