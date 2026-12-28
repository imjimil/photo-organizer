import { useLayoutEffect, useRef } from 'react'
import { cssMs, easing } from '../lib/motion'

/** A few choices, one of them on; the mark slides to the one picked. */
export function Segmented<T>({ label, value, choices, onChange }: { label: string; value: T; choices: readonly (readonly [T, string])[]; onChange: (v: T) => void }) {
  const ref = useRef<HTMLDivElement>(null)
  const mark = useRef<HTMLSpanElement>(null)
  useLayoutEffect(() => {
    const el = mark.current!
    const on = ref.current!.querySelector<HTMLElement>('[aria-pressed="true"]')
    el.hidden = !on
    if (!on) return
    // From where the mark is seen now, so a second click halfway just changes its course.
    const from = el.style.width ? el.getBoundingClientRect().left : null
    el.style.left = `${on.offsetLeft}px`
    el.style.width = `${on.offsetWidth}px`
    el.getAnimations().forEach((a) => a.cancel())
    const by = from === null ? 0 : from - el.getBoundingClientRect().left
    if (Math.abs(by) > 1) el.animate([{ transform: `translateX(${by}px)` }, { transform: 'none' }], { duration: cssMs('--t-snappy', 430), easing: easing('--spring-snappy') })
  }, [value])
  return (
    <div ref={ref} className="segmented" role="group" aria-label={label}>
      <span ref={mark} className="segmented-mark" aria-hidden="true" />
      {choices.map(([v, text]) => (
        <button key={text} aria-pressed={v === value} onClick={() => onChange(v)}>
          {text}
        </button>
      ))}
    </div>
  )
}
