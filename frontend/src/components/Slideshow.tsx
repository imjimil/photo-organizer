import { useCallback, useEffect, useMemo, useRef, useState } from 'react'
import { api, type Card } from '../api'
import { nextIndex, shuffle, slideMs } from '../lib/slideshow'
import { Icon } from './Icon'
import '../styles/slideshow.css'

const SPEEDS = [3, 4, 6] as const
const SPEED_KEY = 'opal.slideshow.speed'
/** Controls hide this long after the pointer stops. */
const IDLE_MS = 2000

/** Where a slide's picture comes from: photos as edited (RAW and HEIC made viewable), videos as they are. */
const source = (c: Card) => (c.video ? Promise.resolve(c.path) : api.displayImage(c.id))

/**
 * A full-screen slideshow of `cards` from `start`: crossfades with a slow push in, videos play through. Esc ends
 * it on the photo showing (`onEnd` gets its index in `cards`). See DESIGN.md, Slideshow.
 */
export function Slideshow({ cards, start, onEnd }: { cards: Card[]; start: number; onEnd: (index: number) => void }) {
  const n = cards.length
  const [shuffled, setShuffled] = useState(false)
  const [seed] = useState(() => Date.now() % 100_000)
  // Positions map to cards through `order`; shuffling keeps the photo showing first.
  const order = useMemo(() => {
    if (!shuffled) return [...Array(n).keys()]
    return shuffle(n, seed)
  }, [shuffled, n, seed])
  const [pos, setPos] = useState(start)
  const index = order[pos] ?? 0
  const card = cards[index]
  const [playing, setPlaying] = useState(true)
  const root = useRef<HTMLDivElement>(null)
  // Paused means still: the video showing stops too (the push stops in CSS).
  useEffect(() => {
    root.current?.querySelectorAll('video').forEach((v) => void (playing ? v.play().catch(() => {}) : v.pause()))
  }, [playing])
  const [speed, setSpeed] = useState<number>(() => {
    const v = Number(localStorage.getItem(SPEED_KEY))
    return (SPEEDS as readonly number[]).includes(v) ? v : 4
  })
  const [controls, setControls] = useState(true)
  const [srcs, setSrcs] = useState<Record<number, string>>({})
  // The slide shown and the one fading out under it.
  const [shown, setShown] = useState<{ index: number; key: number }[]>([])
  const keyRef = useRef(0)

  const want = useCallback(
    (i: number) => {
      const c = cards[i]
      if (!c || srcs[c.id] !== undefined) return
      source(c).then(
        (p) => setSrcs((m) => ({ ...m, [c.id]: api.src(p) })),
        () => setSrcs((m) => ({ ...m, [c.id]: api.src(c.thumb) })),
      )
    },
    [cards, srcs],
  )

  // This slide's picture, and the next one's ahead of time.
  useEffect(() => {
    want(index)
    const next = order[nextIndex(pos, n, 1)]
    want(next)
    const url = cards[next] && srcs[cards[next].id]
    if (url && !cards[next].video) new Image().src = url
  }, [index, pos, n, order, cards, srcs, want])

  // A slide appears once its picture is known; the previous one stays under it while it fades in.
  const ready = card ? srcs[card.id] : undefined
  useEffect(() => {
    if (!ready) return
    // With reduced motion it's a plain cut: no fade, so nothing stays underneath.
    const calm = window.matchMedia('(prefers-reduced-motion: reduce)').matches
    setShown((s) => (s.at(-1)?.index === index ? s : [...(calm ? [] : s.slice(-1)), { index, key: ++keyRef.current }]))
  }, [ready, index])

  const step = useCallback((d: 1 | -1) => setPos((p) => nextIndex(p, n, d)), [n])

  // Photos stay for the interval; a video plays through (its `ended` also moves on).
  useEffect(() => {
    if (!playing || !ready || !card) return
    const t = setTimeout(() => step(1), slideMs(card, speed))
    return () => clearTimeout(t)
  }, [playing, ready, card, speed, step])

  // Full screen while it runs, back to how the window was after.
  useEffect(() => {
    let was = false
    void api.window.isFullscreen().then((f) => {
      was = f
      if (!f) void api.window.setFullscreen(true).catch(() => {})
    }, () => {})
    return () => {
      if (!was) void api.window.setFullscreen(false).catch(() => {})
    }
  }, [])

  // Controls show on pointer movement and hide when it rests.
  const idle = useRef<ReturnType<typeof setTimeout> | undefined>(undefined)
  const wake = useCallback(() => {
    setControls(true)
    clearTimeout(idle.current)
    idle.current = setTimeout(() => setControls(false), IDLE_MS)
  }, [])
  useEffect(() => {
    idle.current = setTimeout(() => setControls(false), IDLE_MS)
    return () => clearTimeout(idle.current)
  }, [])

  const end = useCallback(() => onEnd(index), [onEnd, index])
  useEffect(() => {
    const key = (e: KeyboardEvent) => {
      if (e.key === 'Escape') end()
      else if (e.key === ' ') setPlaying((p) => !p)
      else if (e.key === 'ArrowRight') step(1)
      else if (e.key === 'ArrowLeft') step(-1)
      else return
      e.preventDefault()
      e.stopPropagation()
      wake()
    }
    window.addEventListener('keydown', key, true)
    return () => window.removeEventListener('keydown', key, true)
  }, [end, step, wake])

  const chooseSpeed = (s: number) => {
    setSpeed(s)
    localStorage.setItem(SPEED_KEY, String(s))
  }
  const toggleShuffle = () => {
    // The photo showing stays; the rest follow in the new order.
    const next = !shuffled
    const o = next ? shuffle(n, seed) : [...Array(n).keys()]
    setShuffled(next)
    setPos(Math.max(0, o.indexOf(index)))
  }

  return (
    <div ref={root} className={'slideshow' + (controls ? '' : ' idle') + (playing ? '' : ' paused')} role="dialog" aria-modal="true" aria-label="Slideshow" onPointerMove={wake} onClick={wake}>
      {shown.map(({ index: i, key }, k) => {
        const c = cards[i]
        const src = c && srcs[c.id]
        if (!src) return null
        const last = k === shown.length - 1
        const style = { '--slide-ms': `${slideMs(c, speed)}ms` } as React.CSSProperties
        return c.video ? (
          <video key={key} className="slide in" style={style} src={src} autoPlay muted playsInline onEnded={() => last && playing && step(1)} onAnimationEnd={(e) => e.animationName === 'slide-fade' && setShown((s) => s.slice(-1))} />
        ) : (
          <img key={key} className="slide in" style={style} src={src} alt="" onAnimationEnd={(e) => e.animationName === 'slide-fade' && setShown((s) => s.slice(-1))} />
        )
      })}
      <div className="slideshow-controls" aria-hidden={!controls}>
        <button onClick={() => step(-1)} aria-label="Previous" title="Previous (←)">
          <Icon name="left" />
        </button>
        <button onClick={() => setPlaying((p) => !p)} aria-label={playing ? 'Pause' : 'Play'} title={playing ? 'Pause (Space)' : 'Play (Space)'}>
          <Icon name={playing ? 'pause' : 'play'} />
        </button>
        <button onClick={() => step(1)} aria-label="Next" title="Next (→)">
          <Icon name="right" />
        </button>
        <span className="slideshow-sep" />
        <div className="segmented" role="group" aria-label="Seconds per photo">
          {SPEEDS.map((s) => (
            <button key={s} aria-pressed={speed === s} onClick={() => chooseSpeed(s)}>
              {s} s
            </button>
          ))}
        </div>
        <button onClick={toggleShuffle} aria-pressed={shuffled} aria-label="Shuffle" title="Shuffle">
          <Icon name="shuffle" />
        </button>
        <span className="slideshow-sep" />
        <button onClick={end} aria-label="End Slideshow" title="End Slideshow (Esc)">
          <Icon name="close" />
        </button>
      </div>
      <span className="slideshow-count" aria-live="off">
        {(pos + 1).toLocaleString()} of {n.toLocaleString()}
      </span>
    </div>
  )
}
