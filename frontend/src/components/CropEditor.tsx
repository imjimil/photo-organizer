import { useEffect, useLayoutEffect, useRef, useState } from 'react'
import { api, type Card } from '../api'
import { drag, withAspect, type Handle, type Rect } from '../lib/crop'
import { AdjustFilter } from './AdjustFilter'

const WHOLE: Rect = [0, 0, 1, 1]
const SHAPES: [string, number | 'picture' | null][] = [
  ['Free', null],
  ['Original', 'picture'],
  ['Square', 1],
  ['4:3', 4 / 3],
  ['3:2', 3 / 2],
  ['16:9', 16 / 9],
]
const HANDLES: Handle[] = ['nw', 'n', 'ne', 'e', 'se', 's', 'sw', 'w']

/**
 * Crops a photo over the viewer: the whole (turned) picture with the crop lit and the rest dimmed. Drag inside
 * to move it, an edge or corner to size it; a shape keeps its proportions (turned to match the crop). Enter
 * or Done keeps it, Escape or Cancel leaves the photo as it was.
 */
export function CropEditor({ card, onDone, onCancel }: { card: Card; onDone: (crop: Rect | null) => void; onCancel: () => void }) {
  const [src, setSrc] = useState<string | null>(null)
  const [size, setSize] = useState<{ w: number; h: number } | null>(null)
  const [rect, setRect] = useState<Rect>(card.crop ?? WHOLE)
  const [shape, setShape] = useState<number | null>(null)
  const [box, setBox] = useState<{ x: number; y: number; w: number; h: number } | null>(null)
  const [grab, setGrab] = useState<{ handle: Handle; x: number; y: number; rect: Rect } | null>(null)
  const frame = useRef<HTMLDivElement>(null)
  const picture = size ? size.w / size.h : 1
  const done = () => onDone(rect.every((v, i) => Math.abs(v - WHOLE[i]) < 0.002) ? null : rect)

  useEffect(() => {
    let live = true
    api.displayImage(card.id, true).then((p) => live && setSrc(api.src(p)), () => live && setSrc(api.src(card.thumb)))
    return () => {
      live = false
    }
  }, [card.id, card.thumb])

  // Where the picture sits in the frame: as large as fits, centred.
  useLayoutEffect(() => {
    const fit = () => {
      const f = frame.current?.getBoundingClientRect()
      if (!f || !size) return
      // Inset so the handles on the picture's edges are never clipped by the frame.
      const pad = 14
      const s = Math.min((f.width - 2 * pad) / size.w, (f.height - 2 * pad) / size.h)
      setBox({ x: (f.width - size.w * s) / 2, y: (f.height - size.h * s) / 2, w: size.w * s, h: size.h * s })
    }
    fit()
    window.addEventListener('resize', fit)
    return () => window.removeEventListener('resize', fit)
  }, [size])

  // While cropping, keys are the editor's alone (captured before the viewer's).
  useEffect(() => {
    const key = (e: KeyboardEvent) => {
      if (e.metaKey || e.ctrlKey) return
      e.stopImmediatePropagation()
      if (e.key === 'Enter') done()
      else if (e.key === 'Escape') onCancel()
      else return
      e.preventDefault()
    }
    window.addEventListener('keydown', key, true)
    return () => window.removeEventListener('keydown', key, true)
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
  const start = (handle: Handle) => (e: React.PointerEvent) => {
    e.stopPropagation()
    e.currentTarget.setPointerCapture(e.pointerId)
    setGrab({ handle, x: e.clientX, y: e.clientY, rect })
  }
  const move = (e: React.PointerEvent) => {
    if (!grab || !box) return
    setRect(drag(grab.rect, grab.handle, (e.clientX - grab.x) / box.w, (e.clientY - grab.y) / box.h, shape, picture))
  }
  const [x, y, w, h] = rect

  return (
    <div className="crop-editor" role="dialog" aria-label="Crop">
      {card.adjust && <AdjustFilter id="opal-crop-adjust" adjust={card.adjust} />}
      <div className="crop-frame" ref={frame}>
        {src && (
          <img
            src={src}
            alt=""
            draggable={false}
            onLoad={(e) => setSize({ w: e.currentTarget.naturalWidth, h: e.currentTarget.naturalHeight })}
            // No picture to show: the crop can still be set by the photo's known shape.
            onError={() => setSize({ w: card.fullWidth / (card.crop?.[2] ?? 1), h: card.fullHeight / (card.crop?.[3] ?? 1) })}
            style={box ? { left: box.x, top: box.y, width: box.w, height: box.h, filter: card.adjust ? 'url(#opal-crop-adjust)' : undefined } : { visibility: 'hidden' }}
          />
        )}
        {box && (
          <div
            className={grab ? 'crop-rect active' : 'crop-rect'}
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
      </div>
      <div className="crop-bar glass">
        <div className="crop-shapes" role="radiogroup" aria-label="Shape">
          {SHAPES.map(([label, value]) => {
            const long = (v: number) => Math.max(v, 1 / v) // a shape either way round
            const on = value === null ? shape === null : shape !== null && Math.abs(long(shape) - long(value === 'picture' ? picture : value)) < 0.001
            return (
              <button key={label} role="radio" aria-checked={on} className={on ? 'on' : undefined} onClick={() => pick(value)}>
                {label}
              </button>
            )
          })}
        </div>
        <button onClick={() => (setRect(WHOLE), setShape(null))}>Reset</button>
        <button onClick={onCancel}>Cancel</button>
        <button className="primary" onClick={done}>
          Done
        </button>
      </div>
    </div>
  )
}
