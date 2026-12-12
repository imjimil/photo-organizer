import { api, revealLabel, type Failure } from '../api'
import { Icon } from './Icon'
import { Sheet } from './Sheet'

const WHAT: Record<Failure['stage'], string> = {
  reading: 'Couldn’t read the words',
  understanding: 'Couldn’t learn the meaning',
  looking: 'Couldn’t analyze the image',
  people: 'Couldn’t look for faces',
  saving: 'Couldn’t save its sidecar file',
}

interface Props {
  failures: Failure[] | null
  onRetry: (ids?: number[]) => void
  onClose: () => void
  toast: (msg: string) => void
}

/** Images indexing could not finish, why, and a way to try again. */
export function AttentionSheet({ failures, onRetry, onClose, toast }: Props) {
  return (
    <Sheet
      title="Needs Attention"
      onClose={onClose}
      footer={
        <>
          {failures && failures.length > 0 && (
            <button className="btn" onClick={() => onRetry()}>
              Try All Again
            </button>
          )}
          <button className="btn primary" onClick={onClose}>
            Done
          </button>
        </>
      }
    >
      <section>
        {failures === null ? (
          <p className="muted">Loading…</p>
        ) : failures.length === 0 ? (
          <p className="muted">Every image in your library was indexed.</p>
        ) : (
          <>
            <p className="muted attention-intro">
              These images are still in your library and can be browsed, but some searches can’t find them. A damaged or unusual file is the usual cause.
            </p>
            <div className="list">
              {failures.map((f) => (
                <div className="list-row" key={`${f.id}-${f.stage}-${f.path}`}>
                  {f.thumb ? <img className="attention-thumb" src={api.src(f.thumb)} alt="" /> : <Icon name="image" className="attention-thumb" />}
                  <div className="main" title={f.reason}>
                    <div>{f.name}</div>
                    <div>
                      {WHAT[f.stage]}: {f.reason}
                    </div>
                  </div>
                  <button className="btn" onClick={() => onRetry([f.id])}>
                    Try Again
                  </button>
                  <button className="tb-btn" onClick={() => api.reveal(f.path).catch((e) => toast(String(e)))} aria-label={revealLabel} title={revealLabel}>
                    <Icon name="reveal" />
                  </button>
                </div>
              ))}
            </div>
          </>
        )}
      </section>
    </Sheet>
  )
}
