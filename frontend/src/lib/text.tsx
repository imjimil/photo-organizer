import type { ReactNode } from 'react'

const esc = (s: string) => s.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')
const STOP = new Set(['the', 'and', 'for', 'with', 'that', 'this', 'you', 'your', 'are', 'was', 'but', 'not', 'from', 'after', 'about', 'when'])

/** Terms worth highlighting: quoted phrases, +words and plain words (operators and stop words dropped). */
export function termsOf(query: string, exact: string[]): string[] {
  const plain = query
    .replace(/["“”][^"“”]*["“”]?/g, ' ')
    .split(/\s+/)
    .filter((w) => w && !/^[-+]?\w+:/.test(w) && !w.startsWith('-'))
    .map((w) => w.replace(/^\+/, '').replace(/[^\p{L}\p{N}']/gu, ''))
    .filter((w) => !STOP.has(w.toLowerCase()))
  return [...exact, ...plain].filter((t) => t.length >= 3)
}

/** Marks terms in text; phrases match across line breaks. */
export function highlight(text: string, terms: string[]): ReactNode {
  const parts = terms.map((t) => t.trim().split(/\s+/).map(esc).join('\\s+')).filter(Boolean)
  if (!parts.length) return text
  const re = new RegExp(`(${parts.sort((a, b) => b.length - a.length).join('|')})`, 'gi')
  return text.split(re).map((p, i) => (i % 2 ? <mark key={i}>{p}</mark> : p))
}
