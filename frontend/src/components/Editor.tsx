import { useEffect, useLayoutEffect, useRef, useState, type CSSProperties } from 'react'
import { api, type Card } from '../api'
import { isNone, LOOKS, NONE, sameAdjust, type Adjust } from '../lib/adjust'
import { drag, withAspect, type Handle, type Rect } from '../lib/crop'
import { cssMs } from '../lib/motion'
import { AdjustFilter } from './AdjustFilter'
import { Icon } from './Icon'

export type EditTab = 'adjust' | 'crop'

const WHOLE: Rect = [0, 0, 1, 1]
const SHAPES: [string, number | 'picture' | null][] = [
  ['Freeform', null],
  ['Original', 'picture'],
  ['Square', 1],
  ['4:3', 4 / 3],
  ['3:2', 3 / 2],
  ['16:9', 16 / 9],
]
const HANDLES: Handle[] = ['nw', 'n', 'ne', 'e', 'se', 's', 'sw', 'w']
const SLIDERS: [string, string][] = [
  ['Light', 'Brighter or darker'],
  ['Contrast', 'Deeper shadows and brighter highlights, or softer'],
  ['Color', 'More or less colorful; all the way down is black and white'],
  ['Warmth', 'Warmer (more yellow) or cooler (more blue)'],
]
/** Room around the picture on the stage, so the crop handles are never clipped. */
const PAD = 28

/** A slider's value as it reads: "+12", "−8", "0". */
const signed = (v: number) => (v > 0 ? `+${v}` : v < 0 ? `−${-v}` : '0')
const whole = (r: Rect) => r.every((v, i) => Math.abs(v - WHOLE[i]) < 0.002)
/** A shape either way round: 4:3 and 3:4 are one shape. */
const long = (v: number) => Math.max(v, 1 / v)

type Box = { x: number; y: number; w: number; h: number }
function fitIn(w: number, h: number, f: { w: number; h: number }): Box {
  const s = Math.min((f.w - 2 * PAD) / w, (f.h - 2 * PAD) / h)
  return { x: (f.w - w * s) / 2, y: (f.h - h * s) / 2, w: w * s, h: h * s }
}

/**
 * Edit mode, as in Photos: the viewer's chrome gives way to Cancel · Adjust | Crop · Done over a dark stage,
 * with the tools docked on the right. One picture element serves both tabs: Crop shows it whole with the crop
 * lit, Adjust zooms it so the crop fills the stage, so switching tabs moves the picture instead of swapping it.
 * Enter or Done keeps both changes, Escape or Cancel leaves the photo as it was. E and C switch tabs; hold M
 * (or Compare) for the original.
 */
export function Editor({ card, tab: first, onDone, onCancel }: { card: Card; tab: EditTab; onDone: (crop: Rect | null, adjust: Adjust) => void; onCancel: () => void }) {
  const [tab, setTab] = useState<EditTab>(first)
  const [src, setSrc] = useState<string | null>(null)
  /** The whole (turned, uncropped) picture's size. */
  const [size, setSize] = useState<{ w: number; h: number } | null>(null)
  const [stage, setStage] = useState<{ w: number; h: number } | null>(null)
  const [rect, setRect] = useState<Rect>(card.crop ?? WHOLE)
  const [shape, setShape] = useState<number | null>(null)
  const [grab, setGrab] = useState<{ handle: Handle; x: number; y: number; rect: Rect } | null>(null)
  const [a, setA] = useState<Adjust>(card.adjust ?? NONE)
  const [original, setOriginal] = useState(false)
  const [auto, setAuto] = useState<Adjust | null>(null)
  const [autoFailed, setAutoFailed] = useState(false)
  const [leaving, setLeaving] = useState(false)
  const frame = useRef<HTMLDivElement>(null)
  const picture = size ? size.w / size.h : 1

  useEffect(() => {
    let live = true
    api.displayImage(card.id, true).then((p) => live && setSrc(api.src(p)), () => live && setSrc(api.src(card.thumb)))
    return () => {
      live = false
    }
  }, [card.id, card.thumb])

  useLayoutEffect(() => {
    const el = frame.current
    if (!el) return
    const ro = new ResizeObserver(([e]) => setStage({ w: e.contentRect.width, h: e.contentRect.height }))
    ro.observe(el)
    return () => ro.disconnect()
  }, [])

  // The editor leaves the way it came (faster), then hands back.
  const leave = (then: () => void) => {
    if (leaving) return
    setLeaving(true)
    setTimeout(then, cssMs('--t-exit', 160))
  }
  const done = () => leave(() => onDone(whole(rect) ? null : rect, a))
  const cancel = () => leave(onCancel)

  // While editing, keys are the editor's alone (captured before the viewer's).
  useEffect(() => {
    const down = (e: KeyboardEvent) => {
      if (e.metaKey || e.ctrlKey) return
      e.stopImmediatePropagation()
      if (e.key === 'Enter') done()
      else if (e.key === 'Escape') cancel()
      else if (e.key === 'm' || e.key === 'M') setOriginal(true)
      else if (e.key === 'e') setTab('adjust')
      else if (e.key === 'c') setTab('crop')
      else return
      e.preventDefault()
    }
    const up = (e: KeyboardEvent) => (e.key === 'm' || e.key === 'M') && setOriginal(false)
    window.addEventListener('keydown', down, true)
    window.addEventListener('keyup', up, true)
    return () => {
      window.removeEventListener('keydown', down, true)
      window.removeEventListener('keyup', up, true)
    }
  })

  const pick = (value: number | 'picture' | null) => {
    if (value === null) return setShape(null)
    const base = value === 'picture' ? picture : value
    // Turn the shape to match the crop: 4:3 on a tall crop is 3:4.
    const tall = rect[2] * picture < rect[3]
    const s = tall === base > 1 ? 1 / base : base
    setShape(s)
    setRect((r) => withAspect(r, s, picture))
  }
  const turnShape = () => {
    if (shape === null || shape === 1) return
    setShape(1 / shape)
    setRect((r) => withAspect(r, 1 / shape, picture))
  }
  const runAuto = () => {
    if (auto) return setA(auto)
    api.autoAdjust(card.id).then(
      (v) => (setAuto(v), setA(v)),
      () => setAutoFailed(true),
    )
  }
  const set = (i: number, v: number) => setA((cur) => cur.map((x, j) => (j === i ? v : x)) as Adjust)

  // Where the picture sits: whole in Crop; in Adjust, scaled and moved so the crop fills the stage.
  const box = size && stage ? fitIn(size.w, size.h, stage) : null
  const [x, y, w, h] = rect
  let zoom = 'none'
  if (box && stage && tab === 'adjust') {
    const cw = w * box.w
    const ch = h * box.h
    const k = Math.min((stage.w - 2 * PAD) / cw, (stage.h - 2 * PAD) / ch)
    const tx = (stage.w - k * cw) / 2 - k * x * box.w - box.x
    const ty = (stage.h - k * ch) / 2 - k * y * box.h - box.y
    zoom = `translate(${tx}px, ${ty}px) scale(${k})`
  }
  const clip = tab === 'adjust' ? `inset(${y * 100}% ${(1 - x - w) * 100}% ${(1 - y - h) * 100}% ${x * 100}%)` : 'inset(0%)'

  const start = (handle: Handle) => (e: React.PointerEvent) => {
    e.stopPropagation()
    e.currentTarget.setPointerCapture(e.pointerId)
    setGrab({ handle, x: e.clientX, y: e.clientY, rect })
  }
  const move = (e: React.PointerEvent) => {
    if (!grab || !box) return
    setRect(drag(grab.rect, grab.handle, (e.clientX - grab.x) / box.w, (e.clientY - grab.y) / box.h, shape, picture))
  }
  const edited = !whole(rect) || !isNone(a)
  const autoOn = auto !== null && sameAdjust(a, auto)

  return (
    <div className={leaving ? 'editor leaving' : 'editor'} role="dialog" aria-modal="true" aria-label="Edit photo">
      <AdjustFilter id="opal-edit-preview" adjust={a} />
      {LOOKS.map(([name, look]) => (
        <AdjustFilter key={name} id={`opal-look-${name}`} adjust={look} />
      ))}

      <header className="editor-bar" data-tauri-drag-region>
        <div className="editor-bar-side">
          <button className="editor-btn" onClick={cancel} title="Cancel (Esc)">
            Cancel
          </button>
        </div>
        <div className="editor-tabs" role="tablist" aria-label="Tools">
          <button role="tab" aria-selected={tab === 'adjust'} onClick={() => setTab('adjust')} title="Adjust (E)">
            <Icon name="sliders" />
            Adjust
          </button>
          <button role="tab" aria-selected={tab === 'crop'} onClick={() => setTab('crop')} title="Crop (C)">
            <Icon name="crop" />
            Crop
          </button>
        </div>
        <div className="editor-bar-side end">
          <button className="editor-btn" disabled={!edited} onClick={() => (setRect(WHOLE), setShape(null), setA(NONE))} title="Show the photo as it was taken">
            Revert to Original
          </button>
          <button className="editor-btn primary" onClick={done} title="Done (Return)">
            Done
          </button>
        </div>
      </header>

      <div className="editor-main">
        <div className={`editor-stage ${tab}`} ref={frame}>
          {src && (
            <img
              className="editor-pic"
              src={src}
              alt=""
              draggable={false}
              onLoad={(e) => setSize({ w: e.currentTarget.naturalWidth, h: e.currentTarget.naturalHeight })}
              // No picture to show: the crop can still be set by the photo's known shape.
              onError={() => setSize({ w: card.fullWidth / (card.crop?.[2] ?? 1), h: card.fullHeight / (card.crop?.[3] ?? 1) })}
              style={
                box
                  ? { left: box.x, top: box.y, width: box.w, height: box.h, transform: zoom, clipPath: clip, filter: original || isNone(a) ? undefined : 'url(#opal-edit-preview)' }
                  : { visibility: 'hidden' }
              }
            />
          )}
          {box && (
            <div
              className={grab ? 'crop-rect active' : 'crop-rect'}
              aria-hidden={tab !== 'crop'}
              style={{ left: box.x + x * box.w, top: box.y + y * box.h, width: w * box.w, height: h * box.h }}
              onPointerDown={start('move')}
              onPointerMove={move}
              onPointerUp={() => setGrab(null)}
              onPointerCancel={() => setGrab(null)}
            >
              {HANDLES.map((hd) => (
                <span key={hd} className={`crop-handle ${hd}`} onPointerDown={start(hd)} onPointerMove={move} onPointerUp={() => setGrab(null)} />
              ))}
            </div>
          )}
          {original && <span className="editor-original">Original</span>}
        </div>

        <aside className="editor-panel" aria-label={tab === 'adjust' ? 'Adjust' : 'Crop'}>
          <div className="editor-panel-scroll" key={tab}>
            {tab === 'adjust' ? (
              <>
                <button className="editor-auto" aria-pressed={autoOn} disabled={autoFailed} title={autoFailed ? 'Auto couldn’t read this photo' : 'Balance light and color for this photo'} onClick={runAuto}>
                  <Icon name="sparkle" />
                  Auto
                </button>
                <section className="editor-sec">
                  <h3>Looks</h3>
                  <div className="editor-looks" role="radiogroup" aria-label="Looks">
                    {LOOKS.map(([name, look]) => (
                      <button key={name} role="radio" aria-checked={sameAdjust(a, look)} className="editor-look" onClick={() => setA(look)}>
                        <span className="editor-look-pic">{src && <img src={src} alt="" draggable={false} style={{ filter: isNone(look) ? undefined : `url(#opal-look-${name})` }} />}</span>
                        <span className="editor-look-name">{name}</span>
                      </button>
                    ))}
                  </div>
                </section>
                <section className="editor-sec">
                  <h3>
                    Light & Color
                    <button className="editor-link" disabled={isNone(a)} onClick={() => setA(NONE)}>
                      Reset
                    </button>
                  </h3>
                  <div className="editor-sliders">
                    {SLIDERS.map(([label, hint], i) => {
                      const v = Math.round(a[i] * 100)
                      return (
                        <label key={label} className="adjust-row" title={`${hint}. Double-click to reset.`} onDoubleClick={() => set(i, 0)}>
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
                </section>
              </>
            ) : (
              <>
                <section className="editor-sec">
                  <h3>
                    Aspect
                    <button className="editor-link" disabled={whole(rect) && shape === null} onClick={() => (setRect(WHOLE), setShape(null))}>
                      Reset
                    </button>
                  </h3>
                  <div className="editor-shapes" role="radiogroup" aria-label="Aspect">
                    {SHAPES.map(([label, value]) => {
                      const ratio = value === 'picture' ? picture : value
                      const on = ratio === null ? shape === null : shape !== null && Math.abs(long(shape) - long(ratio)) < 0.001
                      // The glyph shows the shape the way round the crop is.
                      const glyph = ratio === null ? null : (on && shape !== null ? shape : rect[2] * picture < rect[3] ? Math.min(ratio, 1 / ratio) : Math.max(ratio, 1 / ratio))
                      return (
                        <button key={label} role="radio" aria-checked={on} onClick={() => pick(value)}>
                          <span className={glyph === null ? 'shape free' : 'shape'} style={glyph === null ? undefined : ({ '--r': glyph } as CSSProperties)} aria-hidden="true" />
                          {label}
                          {on && <Icon name="check" />}
                        </button>
                      )
                    })}
                  </div>
                  {shape !== null && Math.abs(shape - 1) > 0.001 && (
                    <div className="editor-turn" role="group" aria-label="Orientation">
                      <button aria-pressed={shape > 1} onClick={() => shape < 1 && turnShape()} title="Landscape">
                        <span className="shape" style={{ '--r': 1.5 } as CSSProperties} aria-hidden="true" />
                        Landscape
                      </button>
                      <button aria-pressed={shape < 1} onClick={() => shape > 1 && turnShape()} title="Portrait">
                        <span className="shape" style={{ '--r': 0.67 } as CSSProperties} aria-hidden="true" />
                        Portrait
                      </button>
                    </div>
                  )}
                </section>
                <p className="editor-hint">Drag a corner or an edge to size the crop, or inside it to move it. A shape keeps its proportions.</p>
              </>
            )}
          </div>
          <div className="editor-panel-foot">
            <button
              className="editor-compare"
              aria-pressed={original}
              onPointerDown={() => setOriginal(true)}
              onPointerUp={() => setOriginal(false)}
              onPointerLeave={() => setOriginal(false)}
              title="Hold to see the original (M)"
            >
              <Icon name="compare" />
              Hold to Compare
            </button>
          </div>
        </aside>
      </div>
    </div>
  )
}
