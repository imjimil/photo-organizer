import { useEffect, useRef } from 'react'
import { useFocusTrap } from '../lib/focusTrap'
import { isMac } from '../api'
import { Icon, type IconName } from './Icon'

const ROWS: [IconName, string, string][] = [
  ['search', 'Search by feeling', 'Describe a moment or a mood, like “quiet morning by the sea”, and Opal finds it.'],
  ['quote', 'Words inside every image', 'Quotes, notes and screenshots are read, so you can find them by what they say.'],
  ['themes', 'Your library, organized', 'Themes, Memories and People gather on their own as Opal looks through your photos.'],
  ['cpu', 'Private by design', `Everything runs on this ${isMac ? 'Mac' : 'PC'}. Your photos never leave it.`],
]

/** First run, Apple style: what Opal does in four rows, the one-time download said up front, one button. */
export function WelcomeSheet({ missingBytes, onContinue }: { missingBytes: number; onContinue: () => void }) {
  const box = useRef<HTMLDivElement>(null)
  useFocusTrap(box)
  useEffect(() => {
    // Return presses the default button, as in a native sheet; Escape closes it too.
    const key = (e: KeyboardEvent) => (e.key === 'Escape' || e.key === 'Enter') && onContinue()
    window.addEventListener('keydown', key)
    return () => window.removeEventListener('keydown', key)
  }, [onContinue])
  return (
    <div className="sheet-backdrop welcome-backdrop">
      <div ref={box} className="sheet welcome-sheet" role="dialog" aria-modal="true" aria-labelledby="welcome-title" tabIndex={-1}>
        <img className="welcome-glyph" src="/favicon.svg" alt="" draggable={false} />
        <h1 id="welcome-title">Welcome to Opal</h1>
        <ul>
          {ROWS.map(([icon, title, line], i) => (
            <li key={title} style={{ '--i': i } as React.CSSProperties}>
              <Icon name={icon} />
              <span>
                <strong>{title}</strong>
                {line}
              </span>
            </li>
          ))}
        </ul>
        <p className="welcome-fine">
          {missingBytes > 0
            ? `Smart search needs a one-time download of ${(missingBytes / 1e9).toFixed(1)} GB of models from Hugging Face. It starts when you continue, and you can add folders meanwhile.`
            : 'Everything Opal needs is already on this computer.'}
        </p>
        <button className="btn primary large" onClick={onContinue}>
          Continue
        </button>
      </div>
    </div>
  )
}
