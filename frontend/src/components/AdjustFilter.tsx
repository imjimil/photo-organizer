import { useMemo } from 'react'
import { filterValues, type Adjust } from '../lib/adjust'

/** An SVG filter (`filter: url(#id)`) that previews `adjust` exactly as Opal saves it, in sRGB. */
export function AdjustFilter({ id, adjust }: { id: string; adjust: Adjust }) {
  const key = adjust.join(' ')
  // eslint-disable-next-line react-hooks/exhaustive-deps -- `key` is `adjust`, by value
  const f = useMemo(() => filterValues(adjust), [key])
  return (
    <svg className="adjust-defs" aria-hidden="true" width="0" height="0">
      <filter id={id} colorInterpolationFilters="sRGB">
        <feComponentTransfer>
          <feFuncR type="table" tableValues={f.tables[0]} />
          <feFuncG type="table" tableValues={f.tables[1]} />
          <feFuncB type="table" tableValues={f.tables[2]} />
        </feComponentTransfer>
        <feColorMatrix type="matrix" values={f.matrix} />
      </filter>
    </svg>
  )
}
