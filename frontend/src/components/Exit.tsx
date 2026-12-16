import { useEffect, useState, type ReactNode } from 'react'
import { cssMs } from '../lib/motion'

/** Keeps what it last showed on screen for a moment after it goes (children turn falsy), with `.leaving`
 *  around it, so sheets, menus and the palette animate out instead of vanishing. Leaving can't be clicked. */
export function Exit({ children }: { children: ReactNode }) {
  const [last, setLast] = useState<ReactNode>(null)
  // Adjusting state while rendering, as React's docs do for "storing information from previous renders".
  if (children && last !== children) setLast(children)
  const leaving = !children && last !== null
  useEffect(() => {
    if (!leaving) return
    const t = setTimeout(() => setLast(null), cssMs('--t-exit', 160))
    return () => clearTimeout(t)
  }, [leaving])
  if (children) return <div className="exit">{children}</div>
  return leaving ? (
    <div className="exit leaving" aria-hidden="true" inert>
      {last}
    </div>
  ) : null
}
