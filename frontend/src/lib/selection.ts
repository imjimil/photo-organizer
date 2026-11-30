export const toggle = (sel: Set<number>, id: number) => {
  const next = new Set(sel)
  if (next.has(id)) next.delete(id)
  else next.add(id)
  return next
}

/** Shift-click: adds everything between the anchor and the target (in display order). */
export function rangeSelect(sel: Set<number>, order: number[], anchor: number, target: number) {
  const a = order.indexOf(anchor)
  const b = order.indexOf(target)
  if (a < 0 || b < 0) return toggle(sel, target)
  const next = new Set(sel)
  for (let i = Math.min(a, b); i <= Math.max(a, b); i++) next.add(order[i])
  return next
}

export const selectionAfterRefresh = (sel: Set<number>, ids: number[]) => {
  const shown = new Set(ids)
  return new Set([...sel].filter((id) => shown.has(id)))
}
