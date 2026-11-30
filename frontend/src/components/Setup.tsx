import type { DownloadEvent } from '../api'

const gb = (bytes: number) => `${(bytes / 1e9).toFixed(1)} GB`

interface Props {
  /** Bytes still missing when the screen opened. */
  missingBytes: number
  progress: DownloadEvent | null
  downloading: boolean
  error: string | null
  onDownload: () => void
  onCancel: () => void
}

/** First run before anything else: the one-time model download. */
export function Setup(p: Props) {
  const total = p.progress?.total || p.missingBytes
  const done = p.progress?.done ?? 0
  return (
    <div className="center">
      <div className="welcome setup">
        <img className="glyph" src="/favicon.svg" alt="" draggable={false} />
        <h2>Download the search models</h2>
        <p>
          Opal reads and understands your quotes on this computer. It needs about {gb(total)} of models, downloaded once from
          Hugging Face. Your images never leave this computer.
        </p>
        {p.downloading ? (
          <div className="setup-progress" aria-live="polite">
            <div className="status-bar" role="progressbar" aria-valuemin={0} aria-valuemax={total} aria-valuenow={done}>
              <div style={{ transform: `scaleX(${total ? Math.max(0.01, done / total) : 0.01})` }} />
            </div>
            <div className="setup-row">
              <span>
                {gb(done)} of {gb(total)}
              </span>
              <button className="btn" onClick={p.onCancel}>
                Cancel
              </button>
            </div>
          </div>
        ) : (
          <>
            {p.error && (
              <p className="error" role="alert">
                {p.error}
              </p>
            )}
            <button className="btn primary large" onClick={p.onDownload}>
              {p.error ? 'Try Again' : done > 0 ? 'Resume Download' : 'Download'}
            </button>
          </>
        )}
      </div>
    </div>
  )
}
