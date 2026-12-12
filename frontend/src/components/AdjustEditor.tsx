import { useEffect, useLayoutEffect, useRef, useState, type CSSProperties } from 'react'
import { api, type Card } from '../api'
import { isNone, LOOKS, NONE, sameAdjust, type Adjust } from '../lib/adjust'
import { AdjustFilter } from './AdjustFilter'

const SLIDERS: [string, string][] = [
  ['Light', 'Brighter or darker'],
  ['Contrast', 'Deeper shadows and brighter highlights, or softer'],
  ['Color', 'More or less colorful; all the way down is black and white'],
  ['Warmth', 'Warmer (more yellow) or cooler (more blue)'],
]

/** A slider's value as it reads: "+12", "−8", "0". */
const signed = (v: number) => (v > 0 ? `+${v}` : v < 0 ? `−${-v}` : '0')

/**
 * Light and color over the viewer: the photo as cropped, previewed live, with Auto, ready-made looks (each a
 * small preview of this photo) and four sliders. Double-click a
 * slider (or its value) to put it back; hold Compare (or M) to see the photo as it was. Enter or Done keeps the
 * change, Escape or Cancel leaves the photo as it was.
 */
export function AdjustEditor({ card, onDone, onCancel }: { card: Card; onDone: (adjust: Adjust) => void; onCancel: () => void }) {
  const [src, setSrc] = useState<string | null>(null)
  const [a, setA] = useState<Adjust>(card.adjust ?? NONE)
  const [original, setOriginal] = useState(false)
  const [box, setBox] = useState<{ w: number; h: number } | null>(null)
  const [auto, setAuto] = useState<Adjust | null>(null)
  const [autoFailed, setAutoFailed] = useState(false)
  const frame = useRef<HTMLDivElement>(null)
  const [x, y, w, h] = card.crop ?? [0, 0, 1, 1]

  useEffect(() => {
    let live = true
    api.displayImage(card.id, true).then((p) => live && setSrc(api.src(p)), () => live && setSrc(api.src(card.thumb)))
    return () => {
      live = false
    }
  }, [card.id, card.thumb])

  // The cropped picture's box: as large as fits the frame. The card's size is already the cropped size.
  useLayoutEffect(() => {
    const fit = () => {
      const f = frame.current?.getBoundingClientRect()
      if (!f) return
      const s = Math.min(f.width / card.fullWidth, f.height / card.fullHeight)
      setBox({ w: card.fullWidth * s, h: card.fullHeight * s })
    }
    fit()
    window.addEventListener('resize', fit)
    return () => window.removeEventListener('resize', fit)
  }, [card.fullWidth, card.fullHeight])

  useEffect(() => {
    const down = (e: KeyboardEvent) => {
      if (e.metaKey || e.ctrlKey || e.target instanceof HTMLInputElement && e.target.type !== 'range') return
      e.stopImmediatePropagation()
      if (e.key === 'Enter') onDone(a)
      else if (e.key === 'Escape') onCancel()
      else if (e.key === 'm') setOriginal(true)
      else return
      e.preventDefault()
    }
    const up = (e: KeyboardEvent) => e.key === 'm' && setOriginal(false)
    window.addEventListener('keydown', down, true)
    window.addEventListener('keyup', up, true)
    return () => {
      window.removeEventListener('keydown', down, true)
      window.removeEventListener('keyup', up, true)
    }
  })

  const set = (i: number, v: number) => setA((cur) => cur.map((x, j) => (j === i ? v : x)) as Adjust)
  const runAuto = () => {
    if (auto) return setA(auto)
    api.autoAdjust(card.id).then(
      (v) => (setAuto(v), setA(v)),
      () => setAutoFailed(true),
    )
  }
  const autoOn = auto !== null && sameAdjust(a, auto)

  return (
    <div className="adjust-editor" role="dialog" aria-label="Adjust light and color">
      <AdjustFilter id="opal-adjust-preview" adjust={a} />
      {LOOKS.map(([name, look]) => (
        <AdjustFilter key={name} id={`opal-look-${name}`} adjust={look} />
      ))}
      <div className="adjust-frame" ref={frame}>
        {box && src && (
          <div className="adjust-view" style={{ width: box.w, height: box.h }}>
            <img
              src={src}
              alt=""
              draggable={false}
              style={{
                width: `${100 / w}%`,
                height: `${100 / h}%`,
                left: `${(-x / w) * 100}%`,
                top: `${(-y / h) * 100}%`,
                filter: original || isNone(a) ? undefined : 'url(#opal-adjust-preview)',
              }}
            />
          </div>
        )}
      </div>
      <div className="adjust-panel glass">
        <button className="adjust-auto" aria-pressed={autoOn} disabled={autoFailed} title={autoFailed ? 'Auto couldn’t read this photo' : 'Balance light and color for this photo'} onClick={runAuto}>
          Auto
        </button>
        <div className="adjust-looks" role="radiogroup" aria-label="Looks">
          {LOOKS.map(([name, look]) => (
            <button key={name} role="radio" aria-checked={sameAdjust(a, look)} className="adjust-look" onClick={() => setA(look)}>
              <span className="adjust-look-pic">{src && <img src={src} alt="" draggable={false} style={{ filter: isNone(look) ? undefined : `url(#opal-look-${name})` }} />}</span>
              <span className="adjust-look-name">{name}</span>
            </button>
          ))}
        </div>
        <div className="adjust-sliders">
          {SLIDERS.map(([label, hint], i) => {
            const v = Math.round(a[i] * 100)
            return (
              <label key={label} className="adjust-row" title={hint} onDoubleClick={() => set(i, 0)}>
                <span className="adjust-label">{label}</span>
                <span className={v ? 'adjust-value changed' : 'adjust-value'}>{signed(v)}</span>
                <input
                  type="range"
                  min={-100}
                  max={100}
                  step={1}
                  value={v}
                  aria-label={label}
                  aria-valuetext={signed(v)}
                  style={{ '--at': `${(v + 100) / 2}%` } as CSSProperties}
                  onChange={(e) => set(i, Number(e.currentTarget.value) / 100)}
                />
              </label>
            )
          })}
        </div>
        <button
          className="adjust-compare"
          aria-pressed={original}
          onPointerDown={() => setOriginal(true)}
          onPointerUp={() => setOriginal(false)}
          onPointerLeave={() => setOriginal(false)}
        >
          Hold to Compare
        </button>
        <div className="adjust-actions">
          <button onClick={() => setA(NONE)} disabled={isNone(a)}>
            Reset
          </button>
          <button onClick={onCancel}>Cancel</button>
          <button className="primary" onClick={() => onDone(a)}>
            Done
          </button>
        </div>
      </div>
    </div>
  )
}
