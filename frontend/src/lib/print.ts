/** How photos go on paper: one or two a page, or a contact sheet (4 × 5). */
export type PrintLayout = 'one' | 'two' | 'contact'

export const PER_PAGE: Record<PrintLayout, number> = { one: 1, two: 2, contact: 20 }

/** The items split into pages for `layout`; the last page holds what's left. */
export function pages<T>(items: T[], layout: PrintLayout): T[][] {
  const n = PER_PAGE[layout]
  const out: T[][] = []
  for (let i = 0; i < items.length; i += n) out.push(items.slice(i, i + n))
  return out
}
